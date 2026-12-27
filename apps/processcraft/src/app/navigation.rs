//! Drill-down between models and process maps: opens what an element leads to, keeps the trail
//! back, and edits or lists the links. What an element opens is decided by
//! `queries::drill_target`; the trail is view state and never saved.
use super::*;
use processcraft_core::{
    bpmn_model::{NodeDetails, QNameRef},
    ids::{DocumentId, ElementKey},
    model::Node,
    queries::{self, DrillRow, DrillTarget, InboundKind},
    reference_resolution::target_namespace,
};
use std::sync::Arc;

/// A model diagram or a process map, with what was selected there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    id: DocumentId,
    diagram: Option<ElementSelector>,
    process: Option<ElementSelector>,
    selected: Option<ElementSelector>,
}
#[derive(Default)]
pub(super) struct State {
    trail: Vec<Place>,
    /// Where the last drill or return landed. Going anywhere else by other means ends the trail.
    here: Option<(DocumentId, Option<ElementSelector>)>,
    /// Model or map whose delete confirmation is open.
    deleting: Option<DocumentId>,
    rows: Option<(String, u64, DocumentId, Arc<Vec<DrillRow>>)>,
}

impl ProcessCraft {
    fn place(&self) -> Option<Place> {
        if self.view == View::Map {
            return Some(Place {
                id: self.map.open?,
                diagram: None,
                process: None,
                selected: self.map.selected.clone().map(Into::into),
            });
        }
        let snap = self.ctl.session.snapshot();
        let document = self.current_document(&snap)?;
        Some(Place {
            id: document.id,
            diagram: self.current_diagram(document).map(|d| d.id.selector()),
            process: self.process_id.clone(),
            selected: self.selected.clone(),
        })
    }
    /// The places passed through on the way here, oldest first.
    fn trail(&self) -> &[Place] {
        let here = self.place().map(|place| (place.id, place.diagram));
        if here.is_some() && here == self.navigation.here {
            &self.navigation.trail
        } else {
            &[]
        }
    }
    fn go(&mut self, place: &Place) -> bool {
        let snap = self.ctl.session.snapshot();
        if snap.project.maps.iter().any(|m| m.id == place.id) {
            self.open_map(place.id);
            self.map.selected = place
                .selected
                .as_ref()
                .and_then(item_id)
                .or(self.map.selected.take());
        } else if let Some(index) = snap.project.documents.iter().position(|d| d.id == place.id) {
            self.doc = index;
            self.process_id = place.process.clone();
            self.diagram_id = place.diagram.clone();
            self.select(place.selected.clone());
            self.view = View::Model;
        } else {
            self.ctl.error = "That model is no longer in the project.".into();
            return false;
        }
        self.navigation.here = self.place().map(|place| (place.id, place.diagram));
        true
    }
    /// Open what `key` leads to, after committing drafts. Says why when it leads nowhere.
    pub(super) fn drill(&mut self, key: &ElementKey) {
        let snap = self.ctl.session.snapshot();
        let mut target = Place {
            id: key.document_id,
            diagram: None,
            process: None,
            selected: None,
        };
        match queries::drill_target(&snap.project, key) {
            None => {
                self.ctl.notify("This element does not open another model.");
                return;
            }
            Some(DrillTarget::Broken { reason }) => {
                self.ctl.error = reason;
                return;
            }
            Some(DrillTarget::Document { document_id }) => target.id = document_id,
            Some(DrillTarget::Map { map_id }) => target.id = map_id,
            Some(DrillTarget::Diagram { diagram_id }) => {
                target.diagram = Some(diagram_id);
                target.process = Some(key.xml_id.clone());
            }
            Some(DrillTarget::Process {
                document_id,
                process_id,
            }) => {
                target.id = document_id;
                target.diagram = snap
                    .project
                    .documents
                    .iter()
                    .find(|d| d.id == document_id)
                    .and_then(|d| process_diagram(d, &process_id));
                target.process = Some(process_id);
            }
        }
        if !self.prepare_navigation() {
            return;
        }
        let mut trail = self.trail().to_vec();
        trail.extend(self.place());
        if !self.go(&target) {
            return;
        }
        // Reaching a place already on the trail returns to it, so a loop of links cannot grow it.
        if let Some(seen) = trail
            .iter()
            .position(|p| Some((p.id, p.diagram.clone())) == self.navigation.here)
        {
            trail.truncate(seen);
        }
        self.navigation.trail = trail;
    }
    /// The element or map item that Enter and the commands act on.
    pub(super) fn drill_source(&self) -> Option<ElementKey> {
        if self.multi.len() > 1 && self.view == View::Model {
            return None;
        }
        let place = self.place()?;
        Some(ElementKey {
            document_id: place.id,
            xml_id: place.selected?,
        })
    }
    pub(super) fn can_go_back(&self) -> bool {
        !self.trail().is_empty()
    }
    /// Return to the place at `index` of the trail; the last one is the place before this.
    fn back_to(&mut self, index: usize) {
        let mut trail = self.trail().to_vec();
        if index >= trail.len() || !self.prepare_navigation() {
            return;
        }
        let place = trail[index].clone();
        trail.truncate(index);
        if self.go(&place) {
            self.navigation.trail = trail;
        }
    }
    pub(super) fn go_back(&mut self) {
        let last = self.trail().len().saturating_sub(1);
        self.back_to(last);
    }
    /// Enter opens what the selection leads to; Alt+Left returns. Runs before the canvas
    /// shortcuts, which would read Alt+Left as a nudge.
    pub(super) fn navigation_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        if !matches!(self.view, View::Model | View::Map | View::Table)
            || self.canvas.takes_keys()
            || self.navigation.deleting.is_some()
            || self.confirm.is_some()
            || ctx.text_edit_focused()
        {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft)) {
            if self.can_go_back() {
                self.go_back();
            }
            return;
        }
        if ctx.egui_wants_keyboard_input() || self.view == View::Table {
            return;
        }
        if self.drag.is_none()
            && let Some(key) = self.drill_source()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
        {
            self.drill(&key);
        }
        if self.view == View::Map {
            self.map_shortcuts(ctx);
        }
    }
    /// The trail as links, shown above the title; nothing when there is no way back.
    pub(super) fn breadcrumb_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let trail = self.trail().to_vec();
        if trail.is_empty() {
            return false;
        }
        let snap = self.ctl.session.snapshot();
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui
                .small_button("‹ Back")
                .on_hover_text("Return to where you came from (Alt+Left)")
                .clicked()
            {
                chosen = Some(trail.len() - 1);
            }
            for (index, place) in trail.iter().enumerate() {
                if ui
                    .push_id(index, |ui| ui.link(place_name(&snap.project, place)))
                    .inner
                    .clicked()
                {
                    chosen = Some(index);
                }
                ui.weak("›");
            }
        });
        if let Some(index) = chosen {
            self.back_to(index);
        }
        true
    }
    /// What the elements of the current model open, computed once per change of the project.
    pub(super) fn drill_rows(
        &mut self,
        snap: &processcraft_core::commands::Snapshot,
        id: DocumentId,
    ) -> Arc<Vec<DrillRow>> {
        let session = self.ctl.session.id();
        match &self.navigation.rows {
            Some((s, g, d, rows)) if *s == session && *g == snap.generation && *d == id => {
                rows.clone()
            }
            _ => {
                let rows = Arc::new(queries::drill_targets(&snap.project, id).unwrap_or_default());
                self.navigation.rows = Some((session, snap.generation, id, rows.clone()));
                rows
            }
        }
    }

    /// Inspector section of an element that opens, or may open, another model.
    pub(super) fn link_ui(
        &mut self,
        ui: &mut egui::Ui,
        node: &Node,
        document: &BpmnDocument,
        editable: bool,
    ) {
        let snap = self.ctl.session.snapshot();
        let project = &snap.project;
        let key = ElementKey {
            document_id: document.id,
            xml_id: node.id.selector(),
        };
        let target = queries::drill_target(project, &key);
        let linkable = queries::can_link(document, node);
        if target.is_none() && !linkable {
            return;
        }
        ui.separator();
        if let Some(DrillTarget::Broken { reason }) = &target {
            ui.label(egui::RichText::new(reason).color(self.theme.palette().warning));
        } else if target.is_some()
            && ui
                .button("Open linked model")
                .on_hover_text("Enter, or Ctrl+double-click on the canvas; Alt+Left returns")
                .clicked()
        {
            self.drill(&key);
            return;
        }
        if !linkable {
            return;
        }
        let linked = project
            .links
            .iter()
            .find(|l| l.source == key)
            .map(|l| l.target);
        let current = linked
            .and_then(|id| project.documents.iter().find(|d| d.id == id))
            .map_or(
                // It opens all the same when the process it calls is in this project.
                if matches!(target, Some(DrillTarget::Process { .. })) {
                    "The process it calls"
                } else {
                    "Not linked"
                },
                |d| d.name.as_str(),
            );
        let mut choice = linked;
        ui.add_enabled_ui(editable, |ui| {
            egui::ComboBox::from_label("Link to process…")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut choice, None, "Not linked");
                    for other in project.documents.iter().filter(|d| d.id != document.id) {
                        ui.push_id(other.id, |ui| {
                            ui.selectable_value(&mut choice, Some(other.id), &other.name)
                        });
                    }
                });
        });
        if choice != linked && self.commit_draft() {
            self.link_to(&key, choice);
        }
    }
    /// Set or remove the link of `source`. A call activity also calls the process of the linked
    /// model when that process has a name BPMN can refer to, and stops calling it when unlinked.
    pub(super) fn link_to(&mut self, source: &ElementKey, target: Option<DocumentId>) {
        let snap = self.ctl.session.snapshot();
        let project = &snap.project;
        let find = |id: DocumentId| project.documents.iter().find(|d| d.id == id);
        let callable = |id: DocumentId| {
            let document = find(id)?;
            Some(QNameRef {
                namespace: target_namespace(document)?.into(),
                local: document
                    .processes
                    .iter()
                    .find_map(|p| p.id.xml_id())?
                    .clone(),
            })
        };
        let mut batch = vec![Mutation::SetNavigationLink {
            source: source.clone(),
            target,
            label: target
                .and_then(find)
                .map(|d| d.name.clone())
                .unwrap_or_default(),
        }];
        let node = find(source.document_id)
            .and_then(|document| queries::find_node(document, &source.xml_id));
        if let Some(Some(NodeDetails::CallActivity { called_element })) = node.map(|n| &n.details) {
            let previous = project
                .links
                .iter()
                .find(|l| l.source == *source)
                .and_then(|l| callable(l.target));
            let called = match target.and_then(callable) {
                Some(name) => Some(name),
                None if previous.is_some() && *called_element == previous => None,
                None => called_element.clone(),
            };
            if called != *called_element {
                batch.push(Mutation::SetNodeDetails {
                    document_id: source.document_id,
                    element_id: source.xml_id.clone(),
                    details: Some(NodeDetails::CallActivity {
                        called_element: called,
                    }),
                });
            }
        }
        if self.ctl.mutate(batch) {
            self.restore_selection();
        }
    }

    pub(super) fn ask_delete(&mut self, id: DocumentId) {
        if self.prepare_navigation() {
            self.navigation.deleting = Some(id);
        }
    }
    /// Confirmation for deleting a model or a map; lists everything that leads to it.
    pub(super) fn delete_model_ui(&mut self, ctx: &egui::Context) {
        let Some(id) = self.navigation.deleting else {
            return;
        };
        let snap = self.ctl.session.snapshot();
        let map = snap.project.maps.iter().find(|m| m.id == id);
        let document = snap.project.documents.iter().find(|d| d.id == id);
        let Some(name) = map.map(|m| &m.name).or_else(|| document.map(|d| &d.name)) else {
            self.navigation.deleting = None;
            return;
        };
        let inbound = queries::inbound_links(&snap.project, id);
        let title = if map.is_some() {
            "Delete process map?"
        } else {
            "Delete model?"
        };
        let ((delete, cancel), close) = modal(ctx, "delete_model", title, |ui| {
            ui.label(format!(
                "“{name}” will be removed from the project. You can undo this."
            ));
            if !inbound.is_empty() {
                ui.add_space(6.0);
                ui.strong(format!(
                    "{} {} here:",
                    inbound.len(),
                    if inbound.len() == 1 {
                        "element leads"
                    } else {
                        "elements lead"
                    }
                ));
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for link in &inbound {
                            ui.label(format!(
                                "{} · {} — {}",
                                link.owner,
                                link.name,
                                match link.kind {
                                    InboundKind::NavigationLink => "the link will be removed",
                                    InboundKind::CalledElement =>
                                        "it will call a process that is missing",
                                    InboundKind::MapItem => "the item will open nothing",
                                }
                            ));
                        }
                    });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| (ui.button("Delete").clicked(), ui.button("Cancel").clicked()))
                .inner
        });
        if delete {
            self.delete_model(id);
        }
        if delete || cancel || close {
            self.navigation.deleting = None;
        }
    }
    fn delete_model(&mut self, id: DocumentId) {
        let snap = self.ctl.session.snapshot();
        if snap.project.maps.iter().any(|m| m.id == id) {
            if self
                .ctl
                .mutate(vec![Mutation::DeleteProcessMap { map_id: id }])
                && self.map.open == Some(id)
            {
                self.view = View::Library;
            }
            return;
        }
        let current = self.current_document(&snap).map(|d| d.id);
        // Drop the selection first: it may belong to the model that goes.
        self.select(None);
        if !self
            .ctl
            .mutate(vec![Mutation::DeleteDocument { document_id: id }])
        {
            return;
        }
        let documents = &self.ctl.session.snapshot().project.documents;
        let kept = documents.iter().position(|d| Some(d.id) == current);
        self.doc = kept.unwrap_or_else(|| self.doc.min(documents.len().saturating_sub(1)));
        if kept.is_none() {
            self.process_id = None;
            self.diagram_id = None;
        }
        self.select(None);
    }
}

/// The process map item an element key names; map items always have an XML ID.
pub(super) fn item_id(id: &ElementSelector) -> Option<XmlId> {
    match id {
        ElementSelector::Xml(id) => Some(id.clone()),
        _ => None,
    }
}
/// The diagram that shows `process`: its own plane, or one with a node of it.
fn process_diagram(document: &BpmnDocument, process: &ElementSelector) -> Option<ElementSelector> {
    let nodes = document.processes.iter().find(|p| p.id == *process);
    document
        .diagrams
        .iter()
        .find(|d| d.plane == *process)
        .or_else(|| {
            document.diagrams.iter().find(|d| {
                d.shapes
                    .iter()
                    .any(|s| nodes.is_some_and(|p| p.nodes.iter().any(|n| n.id == s.element)))
            })
        })
        .map(|d| d.id.selector())
}
fn place_name(project: &ProjectData, place: &Place) -> String {
    if let Some(map) = project.maps.iter().find(|m| m.id == place.id) {
        return map.name.clone();
    }
    let Some(document) = project.documents.iter().find(|d| d.id == place.id) else {
        return "Deleted model".into();
    };
    // The diagram of a subprocess is named after the subprocess.
    let inner = document
        .diagrams
        .iter()
        .find(|d| place.diagram.as_ref().is_some_and(|id| d.id == *id))
        .and_then(|d| queries::find_node(document, &d.plane))
        .and_then(|n| n.name.as_deref())
        .filter(|name| !name.trim().is_empty());
    inner.map_or_else(
        || document.name.clone(),
        |name| format!("{} · {name}", document.name),
    )
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use egui::{Key, Modifiers};

    pub(in crate::app) fn landscape() -> ProcessCraft {
        let mut app = ProcessCraft::default();
        let batch = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/commands/landscape.json"
        ))
        .unwrap();
        assert!(app.ctl.apply(batch), "{}", app.ctl.error);
        app
    }
    /// Whole frames of the workbench, with its shortcuts and dialogs.
    pub(in crate::app) fn runner() -> impl FnMut(&mut ProcessCraft, Vec<egui::Event>) {
        let context = egui::Context::default();
        move |app: &mut ProcessCraft, events: Vec<egui::Event>| {
            let mut output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 800.))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    app.navigation_shortcuts(ui.ctx());
                    app.canvas_shortcuts(ui.ctx());
                    app.workbench_ui(ui);
                    app.dialogs_ui(ui.ctx());
                },
            );
            output.textures_delta.clear();
        }
    }
    pub(in crate::app) fn key(key: Key, modifiers: Modifiers) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]
    }
    fn here(app: &ProcessCraft) -> String {
        let snap = app.ctl.session.snapshot();
        place_name(&snap.project, &app.place().unwrap())
    }
    fn open_document(app: &mut ProcessCraft, name: &str) {
        let snap = app.ctl.session.snapshot();
        app.doc = (snap.project.documents.iter())
            .position(|d| d.name == name)
            .unwrap();
        app.process_id = None;
        app.diagram_id = None;
        app.view = View::Model;
        app.select(None);
    }

    /// A new task turned into a call activity, as "Change type" does, and selected.
    fn add_call(app: &mut ProcessCraft) {
        app.add(NodeKind::Task);
        let element = app.selected.clone().unwrap();
        let document = app.ctl.session.snapshot().project.documents[app.doc].id;
        assert!(
            app.ctl.mutate(vec![Mutation::ReplaceElement {
                document_id: document,
                element_id: element.clone(),
                target: processcraft_core::replace::ReplaceTarget::Node {
                    kind: NodeKind::CallActivity,
                    trigger: None,
                    non_interrupting: false,
                    event_sub_process: false,
                    collapsed: false,
                },
            }]),
            "{}",
            app.ctl.error
        );
        app.select(Some(element));
    }

    #[test]
    fn a_landscape_is_walked_down_and_back_with_the_keyboard() {
        let mut app = landscape();
        let mut frame = runner();
        let map = app.ctl.session.snapshot().project.maps[0].id;
        app.open_map(map);
        frame(&mut app, vec![]);
        // Down to "Order to cash": two management items, "Win customers", then the item.
        for _ in 0..4 {
            frame(&mut app, key(Key::ArrowDown, Modifiers::NONE));
        }
        frame(&mut app, key(Key::Enter, Modifiers::NONE));
        assert_eq!(here(&app), "Order to cash", "{}", app.ctl.error);
        // Level three, once through the call activity and once into the collapsed subprocess.
        for (element, place) in [("credit", "Credit"), ("pack", "Order to cash ·")] {
            app.select(Some(element.parse().unwrap()));
            frame(&mut app, key(Key::Enter, Modifiers::NONE));
            assert!(
                here(&app).starts_with(place),
                "{} {}",
                here(&app),
                app.ctl.error
            );
            assert_eq!(app.trail().len(), 2);
            frame(&mut app, key(Key::ArrowLeft, Modifiers::ALT));
            assert_eq!(here(&app), "Order to cash");
            assert_eq!(app.selected, Some(element.parse().unwrap()));
        }
        frame(&mut app, key(Key::ArrowLeft, Modifiers::ALT));
        assert_eq!(app.view, View::Map);
        assert_eq!(app.map.selected, Some("fulfil".parse().unwrap()));
        assert!(!app.can_go_back());
        // Nothing here changed the project, and Alt+Left was never read as a nudge.
        assert_eq!(app.ctl.session.snapshot().undo_count, 1);
    }

    #[test]
    fn drilling_commits_the_name_draft_and_leaving_by_other_means_ends_the_trail() {
        let mut app = landscape();
        open_document(&mut app, "Order to cash");
        app.select(Some("credit".parse().unwrap()));
        app.draft = "Check the credit".into();
        app.draft_dirty = true;
        app.drill(&app.drill_source().unwrap());
        assert!(here(&app).starts_with("Credit"), "{}", app.ctl.error);
        let snap = app.ctl.session.snapshot();
        let order = snap
            .project
            .documents
            .iter()
            .find(|d| d.name == "Order to cash");
        let node = queries::find_node(order.unwrap(), &"credit".parse().unwrap()).unwrap();
        assert_eq!(node.name.as_deref(), Some("Check the credit"));
        // A draft that cannot be committed keeps the user where they are.
        app.go_back();
        app.dictionary_name = "Draft entry".into();
        app.select(Some("credit".parse().unwrap()));
        app.drill(&app.drill_source().unwrap());
        assert_eq!(here(&app), "Order to cash");
        app.dictionary_name.clear();
        app.drill(&app.drill_source().unwrap());
        assert!(app.can_go_back());
        open_document(&mut app, "Invoicing");
        assert!(!app.can_go_back());
    }

    #[test]
    fn a_loop_of_links_does_not_grow_the_trail() {
        let mut app = landscape();
        let snap = app.ctl.session.snapshot();
        let id = |name: &str| {
            let documents = &snap.project.documents;
            documents.iter().find(|d| d.name == name).unwrap().id
        };
        let (order, invoice) = (id("Order to cash"), id("Invoicing"));
        open_document(&mut app, "Invoicing");
        add_call(&mut app);
        let back = ElementKey {
            document_id: invoice,
            xml_id: app.selected.clone().unwrap(),
        };
        app.link_to(&back, Some(order));
        assert!(app.ctl.error.is_empty(), "{}", app.ctl.error);
        let there = ElementKey {
            document_id: order,
            xml_id: "invoice".parse().unwrap(),
        };
        for _ in 0..3 {
            app.drill(&back);
            app.drill(&there);
        }
        assert_eq!(here(&app), "Invoicing");
        assert!(app.trail().len() <= 1, "{:?}", app.trail());
    }

    #[test]
    fn linking_a_call_activity_also_calls_the_process_and_unlinking_stops_it() {
        let mut app = landscape();
        open_document(&mut app, "Order to cash");
        add_call(&mut app);
        let snap = app.ctl.session.snapshot();
        let order = &snap.project.documents[app.doc];
        let invoice = (snap.project.documents.iter())
            .find(|d| d.name == "Invoicing")
            .unwrap();
        let key = ElementKey {
            document_id: order.id,
            xml_id: app.selected.clone().unwrap(),
        };
        let called = |app: &ProcessCraft| {
            let snap = app.ctl.session.snapshot();
            let node = queries::find_node(&snap.project.documents[app.doc], &key.xml_id);
            match &node.unwrap().details {
                Some(NodeDetails::CallActivity { called_element }) => called_element.clone(),
                _ => None,
            }
        };
        app.link_to(&key, Some(invoice.id));
        assert!(app.ctl.error.is_empty(), "{}", app.ctl.error);
        assert_eq!(
            called(&app).map(|name| name.local),
            invoice.processes[0].id.xml_id().cloned()
        );
        assert_eq!(app.ctl.session.snapshot().undo_count, snap.undo_count + 1);
        app.link_to(&key, None);
        assert_eq!(called(&app), None);
        let snap = app.ctl.session.snapshot();
        assert_eq!(queries::drill_target(&snap.project, &key), None);
    }

    #[test]
    fn deleting_a_called_model_asks_first_and_its_problems_lead_to_the_elements() {
        let mut app = landscape();
        let snap = app.ctl.session.snapshot();
        let credit = (snap.project.documents.iter())
            .find(|d| d.name.starts_with("Credit"))
            .unwrap()
            .id;
        open_document(&mut app, "Order to cash");
        let mut frame = runner();
        app.ask_delete(credit);
        frame(&mut app, vec![]);
        assert_eq!(app.navigation.deleting, Some(credit));
        assert_eq!(app.ctl.session.snapshot().generation, snap.generation);
        app.delete_model(credit);
        assert_eq!(here(&app), "Order to cash", "{}", app.ctl.error);
        let problems = app.ctl.session.snapshot().project.diagnostics();
        for (code, element) in [
            ("unresolvedCalledElement", "credit"),
            ("brokenMapTarget", "credit_item"),
        ] {
            let found: Vec<_> = problems.iter().filter(|p| p.code == code).collect();
            assert_eq!(found.len(), 1, "{code}");
            app.open_problem(found[0]);
            assert_eq!(
                app.drill_source().map(|key| key.xml_id),
                Some(element.parse().unwrap())
            );
            // It leads nowhere now, and says so.
            app.ctl.error.clear();
            app.drill(&app.drill_source().unwrap());
            assert!(!app.ctl.error.is_empty());
        }
        assert_eq!(app.view, View::Map);
        app.history(Request::Undo);
        assert_eq!(
            app.ctl.session.snapshot().project.documents.len(),
            snap.project.documents.len()
        );
    }
}
