//! Process map view: the rendered map, read-only, beside an outline that edits it. Every edit
//! submits the whole map with `SetProcessMap`.
use super::*;
use crate::jobs::{RenderJob, RenderTarget};
use processcraft_core::{
    ids::{DocumentId, ElementKey},
    process_map::{BandKind, MapBand, MapItem, MapTarget, ProcessMap},
    queries,
};
use processcraft_render::HitRegion;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct State {
    pub(super) open: Option<DocumentId>,
    /// The map selected in the library, where the details show it in place of a model.
    pub(super) listed: Option<DocumentId>,
    /// The selected item; `None` selects the map itself.
    pub(super) selected: Option<XmlId>,
    draft: Option<Draft>,
    /// Key of the last submitted raster.
    submitted: String,
    /// The last finished raster and its hit regions, in pixels.
    shown: Option<(DocumentId, egui::TextureHandle, Vec<HitRegion>)>,
}
/// Texts of the selected item, or of the map, while they are edited.
#[derive(Clone, PartialEq, Eq)]
struct Draft {
    map: DocumentId,
    item: Option<XmlId>,
    name: String,
    description: String,
    /// Name and description when the draft was taken.
    original: (String, String),
}
impl Draft {
    fn changed(&self) -> bool {
        (&self.name, &self.description) != (&self.original.0, &self.original.1)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Edit {
    AddTo(BandKind),
    AddInside,
    Up,
    Down,
    MoveTo(BandKind),
    Remove,
    Target(Option<MapTarget>),
}

fn new_item() -> MapItem {
    MapItem {
        id: controller::id("Item"),
        name: "New process".into(),
        description: String::new(),
        target: None,
        children: vec![],
    }
}
/// The list that holds `id`, and its place there.
fn locate<'a>(items: &'a mut Vec<MapItem>, id: &XmlId) -> Option<(&'a mut Vec<MapItem>, usize)> {
    if let Some(index) = items.iter().position(|item| item.id == *id) {
        return Some((items, index));
    }
    items
        .iter_mut()
        .find_map(|item| locate(&mut item.children, id))
}
fn locate_in<'a>(map: &'a mut ProcessMap, id: &XmlId) -> Option<(&'a mut Vec<MapItem>, usize)> {
    map.bands
        .iter_mut()
        .find_map(|band| locate(&mut band.items, id))
}
fn band(map: &mut ProcessMap, kind: BandKind) -> &mut MapBand {
    let index = match map.bands.iter().position(|band| band.kind == kind) {
        Some(index) => index,
        None => {
            map.bands.push(MapBand {
                kind,
                items: vec![],
            });
            map.bands.len() - 1
        }
    };
    &mut map.bands[index]
}
/// Apply `edit` to the selected item and return the item to select next.
fn apply_edit(map: &mut ProcessMap, selected: Option<&XmlId>, edit: Edit) -> Option<XmlId> {
    if let Edit::AddTo(kind) = edit {
        let item = new_item();
        let id = item.id.clone();
        band(map, kind).items.push(item);
        return Some(id);
    }
    let id = selected?;
    let (list, index) = locate_in(map, id)?;
    match edit {
        Edit::AddTo(_) => {}
        Edit::AddInside => {
            let item = new_item();
            let id = item.id.clone();
            list[index].children.push(item);
            return Some(id);
        }
        Edit::Up if index > 0 => list.swap(index, index - 1),
        Edit::Down if index + 1 < list.len() => list.swap(index, index + 1),
        Edit::Up | Edit::Down => {}
        Edit::MoveTo(kind) => {
            let item = list.remove(index);
            band(map, kind).items.push(item);
        }
        Edit::Remove => {
            list.remove(index);
            return list
                .get(index.min(list.len().saturating_sub(1)))
                .map(|item| item.id.clone());
        }
        Edit::Target(target) => list[index].target = target,
    }
    Some(id.clone())
}

impl ProcessCraft {
    fn open_process_map(&self) -> Option<Arc<ProcessMap>> {
        let snap = self.ctl.session.snapshot();
        snap.project
            .maps
            .iter()
            .find(|m| Some(m.id) == self.map.open)
            .cloned()
    }
    /// Show a map. Callers run `prepare_navigation` first.
    pub(super) fn open_map(&mut self, id: DocumentId) {
        if self.map.open != Some(id) {
            self.map.selected = None;
        }
        self.map.draft = None;
        self.map.open = Some(id);
        self.view = View::Map;
    }
    pub(super) fn new_map(&mut self) {
        let mut map = ProcessMap::new("New process map".into());
        map.folder = self.folder_selected.clone();
        let id = map.id;
        if self.prepare_navigation() && self.ctl.mutate(vec![Mutation::CreateProcessMap { map }]) {
            self.open_map(id);
        }
    }
    /// Library details of a map: what it holds, and open, move and delete.
    pub(super) fn map_details_ui(&mut self, ui: &mut egui::Ui, map: &Arc<ProcessMap>) {
        let snap = self.ctl.session.snapshot();
        ui.heading("Process map details");
        ui.add_space(8.0);
        ui.label(egui::RichText::new(&map.name).font(crate::theme::semibold(15.0)));
        let items = map.items();
        let linked = items.iter().filter(|i| i.target.is_some()).count();
        ui.label(format!(
            "{} items · {linked} open a model or map",
            items.len()
        ));
        if crate::widgets::primary_button(ui, "Open process map").clicked()
            && self.prepare_navigation()
        {
            self.open_map(map.id);
        }
        ui.menu_button("Move map to…", |ui| {
            let folders = snap.project.folders.iter();
            for (label, folder) in std::iter::once(("Root", None))
                .chain(folders.map(|f| (f.name.as_str(), Some(f.id.clone()))))
            {
                if ui.button(label).clicked() {
                    self.ctl.mutate(vec![Mutation::SetProcessMap {
                        map: ProcessMap {
                            folder,
                            ..(**map).clone()
                        },
                    }]);
                    ui.close();
                }
            }
        });
        if ui.button("Delete process map…").clicked() {
            self.ask_delete(map.id);
        }
    }
    pub(super) fn has_map_draft(&self) -> bool {
        self.map.draft.as_ref().is_some_and(Draft::changed)
    }
    pub(super) fn discard_map_state(&mut self) {
        self.map = State::default();
        if self.view == View::Map {
            self.view = View::Model;
        }
    }
    /// The raster worker is shared with the canvas, which may have taken this view's result.
    pub(super) fn map_hidden(&mut self) {
        self.map.submitted.clear();
    }
    pub(super) fn commit_map_draft(&mut self) -> bool {
        let Some(draft) = self.map.draft.take_if(|draft| draft.changed()) else {
            return true;
        };
        let snap = self.ctl.session.snapshot();
        let Some(map) = snap.project.maps.iter().find(|m| m.id == draft.map) else {
            return true;
        };
        let mut map = (**map).clone();
        match &draft.item {
            None => map.name = draft.name.clone(),
            Some(id) => {
                let Some((list, index)) = locate_in(&mut map, id) else {
                    return true;
                };
                list[index].name = draft.name.clone();
                list[index].description = draft.description.clone();
            }
        }
        let saved = self.ctl.mutate(vec![Mutation::SetProcessMap { map }]);
        if !saved {
            self.map.draft = Some(draft);
        }
        saved
    }
    fn edit_map(&mut self, edit: Edit) {
        if !self.commit_map_draft() {
            return;
        }
        let Some(map) = self.open_process_map() else {
            return;
        };
        let mut map = (*map).clone();
        let next = apply_edit(&mut map, self.map.selected.as_ref(), edit);
        if self.ctl.mutate(vec![Mutation::SetProcessMap { map }]) {
            self.map.selected = next;
            self.map.draft = None;
        }
    }
    fn select_item(&mut self, id: Option<XmlId>) {
        if self.map.selected != id && self.commit_map_draft() {
            self.map.selected = id;
            self.map.draft = None;
        }
    }
    /// Arrow keys walk the items, Delete removes the selected one, Ctrl+Z and Ctrl+Y as on the
    /// canvas. Enter and Alt+Left are handled with the other navigation keys.
    pub(super) fn map_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        if ctx.input_mut(|i| {
            i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Z)
                || i.consume_key(Modifiers::CTRL, Key::Y)
        }) {
            self.history(Request::Redo);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Z)) {
            self.history(Request::Undo);
        }
        let step = ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                1
            } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                -1
            } else {
                0
            }
        });
        if step != 0
            && let Some(map) = self.open_process_map()
        {
            let ids: Vec<_> = in_bands(&map).into_iter().map(|i| i.id.clone()).collect();
            let current = ids
                .iter()
                .position(|id| Some(id) == self.map.selected.as_ref());
            let next = match current {
                Some(index) => index.saturating_add_signed(step).min(ids.len() - 1),
                None => 0,
            };
            if let Some(id) = ids.get(next) {
                self.select_item(Some(id.clone()));
            }
        }
        if self.map.selected.is_some()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete))
        {
            self.edit_map(Edit::Remove);
        }
    }

    pub(super) fn map_header(&mut self, ui: &mut egui::Ui) {
        let Some(map) = self.open_process_map() else {
            return;
        };
        if !self.breadcrumb_ui(ui) {
            let snap = self.ctl.session.snapshot();
            ui.label(
                egui::RichText::new(format!("{}  ›  Process maps", snap.project.name))
                    .size(11.0)
                    .color(self.theme.palette().faint),
            );
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(&map.name).font(crate::theme::semibold(18.0)))
                    .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.document_actions(ui, ui.available_width() > 360.0)
            });
        });
    }
    pub(super) fn process_map_ui(&mut self, ui: &mut egui::Ui) {
        let Some(map) = self.open_process_map() else {
            // Undone or deleted elsewhere.
            self.view = View::Library;
            return;
        };
        if self
            .map
            .selected
            .as_ref()
            .is_some_and(|id| !map.items().iter().any(|item| item.id == *id))
        {
            self.map.selected = None;
            self.map.draft = None;
        }
        let frame = egui::Frame::new()
            .fill(self.theme.palette().base)
            .inner_margin(12);
        let outline = if ui.available_width() >= 640.0 {
            egui::Panel::right("map_outline")
                .default_size(320.0)
                .size_range(260.0..=460.0)
        } else {
            egui::Panel::bottom("map_outline_below")
                .default_size(ui.available_height() * 0.5)
                .size_range(120.0..=(ui.available_height() * 0.8).max(121.0))
        };
        outline.resizable(true).frame(frame).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("map_outline")
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    self.map_outline_ui(ui, &map);
                });
        });
        self.map_scene_ui(ui, &map);
    }

    fn map_scene_ui(&mut self, ui: &mut egui::Ui, map: &Arc<ProcessMap>) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let width = (ui.available_width() - 16.0).max(200.0).floor();
        let dark = self.theme == Theme::Dark;
        let generation = self.ctl.session.snapshot().generation;
        let key = format!(
            "map:{}:{generation}:{}:{width}:{ppp}:{dark}",
            self.ctl.session.id(),
            map.id
        );
        if self.map.submitted != key {
            self.renderer.submit(RenderJob {
                key: key.clone(),
                target: RenderTarget::Map {
                    map: map.clone(),
                    width: width * ppp,
                    max_scale: 1.25 * ppp,
                },
                appearance: if dark {
                    Appearance::CanvasDark
                } else {
                    Appearance::CanvasLight
                },
                context: ctx.clone(),
            });
            self.map.submitted = key;
            // The canvas has to ask for its own raster again when it is shown next.
            self.render_key.clear();
        }
        while let Some(result) = self.renderer.poll() {
            if result.key != self.map.submitted {
                continue;
            }
            match result.result {
                Ok((image, hits)) => {
                    let texture = ctx.load_texture("process map", image, Default::default());
                    self.map.shown = Some((map.id, texture, hits));
                }
                Err(e) => self.ctl.error = e,
            }
        }
        let Some((_, texture, hits)) = self.map.shown.as_ref().filter(|(id, ..)| *id == map.id)
        else {
            ui.centered_and_justified(|ui| ui.weak("Rendering process map…"));
            return;
        };
        let (texture, hits) = (texture.id(), hits.clone());
        let size = self
            .map
            .shown
            .as_ref()
            .map_or(Vec2::ZERO, |s| s.1.size_vec2())
            / ppp;
        let palette = self.theme.palette();
        ui.painter()
            .rect_filled(ui.available_rect_before_wrap(), 0.0, palette.canvas);
        egui::ScrollArea::both()
            .id_salt("map_scene")
            .auto_shrink(false)
            .show(ui, |ui| {
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                let label = format!(
                    "{} · process map, {} items{}",
                    map.name,
                    map.items().len(),
                    self.map
                        .selected
                        .as_ref()
                        .and_then(|id| map.items().into_iter().find(|i| i.id == *id))
                        .map_or(String::new(), |i| format!(", selected {}", i.name))
                );
                response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, &label));
                ui.painter().image(
                    texture,
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                let screen = |hit: &HitRegion| match &hit.geometry {
                    processcraft_render::HitGeometry::Shape(b) => Rect::from_min_size(
                        rect.min + Vec2::new(b.x as f32, b.y as f32) / ppp,
                        Vec2::new(b.width as f32, b.height as f32) / ppp,
                    ),
                    _ => Rect::NOTHING,
                };
                let at = |pos: Pos2| hits.iter().find(|hit| screen(hit).contains(pos));
                for hit in &hits {
                    let selected = self
                        .map
                        .selected
                        .as_ref()
                        .is_some_and(|id| hit.key.xml_id == *id);
                    let hovered = response
                        .hover_pos()
                        .is_some_and(|p| screen(hit).contains(p));
                    if selected || hovered {
                        ui.painter().rect_stroke(
                            screen(hit).expand(2.0),
                            crate::theme::RADIUS,
                            egui::Stroke::new(if selected { 2.0 } else { 1.0 }, palette.selection),
                            egui::StrokeKind::Outside,
                        );
                    }
                }
                let hit = response.interact_pointer_pos().and_then(at);
                if response.double_clicked()
                    && let Some(hit) = hit
                {
                    self.drill(&hit.key);
                } else if response.clicked() {
                    self.select_item(hit.and_then(|h| navigation::item_id(&h.key.xml_id)));
                }
            });
    }

    fn map_outline_ui(&mut self, ui: &mut egui::Ui, map: &Arc<ProcessMap>) {
        let (mut edit, mut open) = (None, None);
        if ui
            .selectable_label(
                self.map.selected.is_none(),
                egui::RichText::new(&map.name).strong(),
            )
            .on_hover_text("Name of the map")
            .clicked()
        {
            self.select_item(None);
        }
        for kind in BandKind::ALL {
            ui.horizontal(|ui| {
                ui.strong(kind.label());
                if ui
                    .small_button("Add")
                    .on_hover_text(format!("Add an item to {}", kind.label().to_lowercase()))
                    .clicked()
                {
                    edit = Some(Edit::AddTo(kind));
                }
            });
            let mut rows = Vec::new();
            let items = map.bands.iter().find(|b| b.kind == kind);
            outline_rows(items.map_or(&[][..], |b| &b.items), 1, &mut rows);
            for (depth, item) in rows {
                ui.push_id(&item.id, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0 * depth as f32);
                        let name = if item.name.trim().is_empty() {
                            "Unnamed"
                        } else {
                            &item.name
                        };
                        let text = if item.target.is_some() {
                            format!("{name}  ›")
                        } else {
                            name.to_owned()
                        };
                        let selected = self.map.selected.as_ref() == Some(&item.id);
                        let row = ui.add(egui::Button::selectable(selected, text).truncate());
                        // Enter on a focused row opens it, like Enter on a selected element.
                        let enter =
                            row.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if item.target.is_some() && (row.double_clicked() || enter) {
                            open = Some(item.id.clone());
                        } else if row.clicked() {
                            self.select_item(Some(item.id.clone()));
                        }
                    });
                });
            }
        }
        ui.separator();
        self.map_form_ui(ui, map, &mut edit, &mut open);
        if let Some(edit) = edit {
            self.edit_map(edit);
        } else if let Some(id) = open {
            self.select_item(Some(id.clone()));
            self.drill(&ElementKey {
                document_id: map.id,
                xml_id: id.into(),
            });
        }
    }
    /// Texts, target and place of the selected item, or the name of the map.
    fn map_form_ui(
        &mut self,
        ui: &mut egui::Ui,
        map: &Arc<ProcessMap>,
        edit: &mut Option<Edit>,
        open: &mut Option<XmlId>,
    ) {
        let item = self
            .map
            .selected
            .as_ref()
            .and_then(|id| map.items().into_iter().find(|i| i.id == *id));
        let stored = item.map_or_else(
            || (map.name.clone(), String::new()),
            |item| (item.name.clone(), item.description.clone()),
        );
        let item_id = item.map(|i| i.id.clone());
        let fresh = self.map.draft.as_ref().is_none_or(|draft| {
            draft.map != map.id
                || draft.item != item_id
                || (!draft.changed() && draft.original != stored)
        });
        if fresh {
            self.map.draft = Some(Draft {
                map: map.id,
                item: item_id,
                name: stored.0.clone(),
                description: stored.1.clone(),
                original: stored,
            });
        }
        let mut commit = false;
        if let Some(draft) = &mut self.map.draft {
            let label = ui.label(if item.is_some() { "Name" } else { "Map name" });
            commit |= ui
                .add(egui::TextEdit::singleline(&mut draft.name).desired_width(f32::INFINITY))
                .labelled_by(label.id)
                .lost_focus();
            if item.is_some() {
                let label = ui.label("Description");
                commit |= ui
                    .add(
                        egui::TextEdit::multiline(&mut draft.description)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label.id)
                    .lost_focus();
            }
        }
        if commit {
            self.commit_map_draft();
        }
        let Some(item) = item else {
            ui.weak("Select an item to describe it and choose what it opens.");
            return;
        };
        let snap = self.ctl.session.snapshot();
        let key = ElementKey {
            document_id: map.id,
            xml_id: item.id.clone().into(),
        };
        let mut target = item.target;
        let name = |target: MapTarget| match target {
            MapTarget::Document(id) => snap
                .project
                .documents
                .iter()
                .find(|d| d.id == id)
                .map(|d| d.name.clone()),
            MapTarget::Map(id) => snap
                .project
                .maps
                .iter()
                .find(|m| m.id == id)
                .map(|m| format!("{} (process map)", m.name)),
        };
        egui::ComboBox::from_label("Opens")
            .selected_text(target.map_or("Nothing".into(), |t| {
                name(t).unwrap_or_else(|| "Missing model".into())
            }))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut target, None, "Nothing");
                let documents = snap.project.documents.iter();
                let maps = snap.project.maps.iter().filter(|m| m.id != map.id);
                for choice in documents
                    .map(|d| MapTarget::Document(d.id))
                    .chain(maps.map(|m| MapTarget::Map(m.id)))
                {
                    let text = name(choice).unwrap_or_default();
                    ui.push_id(choice, |ui| {
                        ui.selectable_value(&mut target, Some(choice), text)
                    });
                }
            });
        if target != item.target {
            *edit = Some(Edit::Target(target));
        }
        if let Some(queries::DrillTarget::Broken { reason }) =
            queries::drill_target(&snap.project, &key)
        {
            ui.label(egui::RichText::new(reason).color(self.theme.palette().warning));
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(item.target.is_some(), egui::Button::new("Open"))
                .on_hover_text("Enter; Alt+Left returns")
                .clicked()
            {
                *open = Some(item.id.clone());
            }
            for (label, action) in [
                ("Add inside", Edit::AddInside),
                ("Move up", Edit::Up),
                ("Move down", Edit::Down),
                ("Remove", Edit::Remove),
            ] {
                if ui.button(label).clicked() {
                    *edit = Some(action);
                }
            }
            ui.menu_button("Move to…", |ui| {
                for kind in BandKind::ALL {
                    if ui.button(kind.label()).clicked() {
                        *edit = Some(Edit::MoveTo(kind));
                        ui.close();
                    }
                }
            });
        });
    }
}
fn outline_rows<'a>(items: &'a [MapItem], depth: usize, out: &mut Vec<(usize, &'a MapItem)>) {
    for item in items {
        out.push((depth, item));
        outline_rows(&item.children, depth + 1, out);
    }
}
/// Items in the order the outline and the drawing show them.
fn in_bands(map: &ProcessMap) -> Vec<&MapItem> {
    let mut rows = Vec::new();
    for kind in BandKind::ALL {
        for band in map.bands.iter().filter(|b| b.kind == kind) {
            outline_rows(&band.items, 1, &mut rows);
        }
    }
    rows.into_iter().map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::super::navigation::tests::{key, landscape, runner};
    use super::*;

    fn names(map: &ProcessMap) -> Vec<String> {
        in_bands(map).into_iter().map(|i| i.name.clone()).collect()
    }

    #[test]
    fn items_are_added_nested_moved_and_removed() {
        let mut map = ProcessMap::new("Map".into());
        map.bands.clear();
        let first = apply_edit(&mut map, None, Edit::AddTo(BandKind::Core)).unwrap();
        locate_in(&mut map, &first).unwrap().0[0].name = "A".into();
        let second = apply_edit(&mut map, Some(&first), Edit::AddTo(BandKind::Core)).unwrap();
        locate_in(&mut map, &second).unwrap().0[1].name = "B".into();
        let inner = apply_edit(&mut map, Some(&second), Edit::AddInside).unwrap();
        locate_in(&mut map, &inner).unwrap().0[0].name = "B1".into();
        assert_eq!(names(&map), ["A", "B", "B1"]);
        assert_eq!(
            apply_edit(&mut map, Some(&second), Edit::Up),
            Some(second.clone())
        );
        assert_eq!(names(&map), ["B", "B1", "A"]);
        // At the end of its list an item stays where it is.
        apply_edit(&mut map, Some(&first), Edit::Down);
        apply_edit(&mut map, Some(&inner), Edit::MoveTo(BandKind::Management));
        assert_eq!(names(&map), ["B1", "B", "A"]);
        assert_eq!(
            apply_edit(&mut map, Some(&second), Edit::Remove),
            Some(first)
        );
        assert_eq!(apply_edit(&mut map, Some(&inner), Edit::Remove), None);
        assert_eq!(names(&map), ["A"]);
    }

    #[test]
    fn a_map_is_created_named_and_undone_and_its_picture_follows() {
        let mut app = ProcessCraft::default();
        let mut frame = runner();
        app.new_map();
        app.edit_map(Edit::AddTo(BandKind::Core));
        assert_eq!(app.view, View::Map);
        frame(&mut app, vec![]);
        let draft = app.map.draft.as_mut().unwrap();
        assert_eq!(draft.name, "New process");
        draft.name = "Order to cash".into();
        assert!(app.has_drafts());
        // Undo first applies the open draft, then undoes exactly that.
        app.history(Request::Undo);
        let name = |app: &ProcessCraft| names(&app.open_process_map().unwrap());
        assert_eq!(name(&app), ["New process"]);
        app.history(Request::Redo);
        assert_eq!(name(&app), ["Order to cash"]);
        for _ in 0..200 {
            frame(&mut app, vec![]);
            if app.map.shown.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(
            app.map.shown.as_ref().unwrap().2.len(),
            1,
            "{}",
            app.ctl.error
        );
        // Undoing the map itself leaves its view.
        while app.ctl.session.snapshot().undo_count > 0 {
            app.history(Request::Undo);
        }
        frame(&mut app, vec![]);
        assert_eq!(app.view, View::Library);
    }

    #[test]
    fn the_target_of_an_item_is_chosen_and_a_cycle_of_maps_is_refused() {
        let mut app = landscape();
        let first = app.ctl.session.snapshot().project.maps[0].id;
        app.new_map();
        let second = app.map.open.unwrap();
        app.edit_map(Edit::AddTo(BandKind::Support));
        app.edit_map(Edit::Target(Some(MapTarget::Map(first))));
        let key_of = app.drill_source().unwrap();
        app.drill(&key_of);
        assert_eq!(app.map.open, Some(first));
        app.map.selected = Some("hr".parse().unwrap());
        app.edit_map(Edit::Target(Some(MapTarget::Map(second))));
        assert!(app.ctl.error.contains("cycle"), "{}", app.ctl.error);
        // Delete removes the selected item; the arrows then start from the first one.
        let mut frame = runner();
        frame(&mut app, key(egui::Key::Delete, egui::Modifiers::NONE));
        assert!(!names(&app.open_process_map().unwrap()).contains(&"People".into()));
    }
}
