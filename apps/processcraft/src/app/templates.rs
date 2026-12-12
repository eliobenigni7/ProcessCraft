//! Built-in, editable starting points. Only the graph and its initial layout are
//! specific to a template. The normal modeling builders supply BPMN details and routing.
use super::{Mutation, NodeKind, ProcessCraft, View, controller};
use NodeKind::*;
use processcraft_core::{
    model::{Bounds, ProjectData},
    modeling,
};

pub(super) struct Template {
    pub(super) title: &'static str,
    pub(super) summary: &'static str,
    // Coordinates are centres in diagram units. Connections use zero-based node indices.
    nodes: &'static [(NodeKind, &'static str, u16, u16)],
    flows: &'static [(usize, usize, &'static str)],
}

pub(super) const TEMPLATES: &[Template] = &[
    Template {
        title: "Purchase approval",
        summary: "Review a request and place or decline the order.",
        nodes: &[
            (StartEvent, "Request received", 70, 230),
            (UserTask, "Review request", 210, 230),
            (ExclusiveGateway, "Approved?", 365, 230),
            (UserTask, "Place order", 545, 230),
            (SendTask, "Send rejection", 545, 80),
            (ExclusiveGateway, "", 705, 230),
            (EndEvent, "Request closed", 825, 230),
        ],
        flows: &[
            (0, 1, ""),
            (1, 2, ""),
            (2, 3, "Yes"),
            (2, 4, "No"),
            (3, 5, ""),
            (4, 5, ""),
            (5, 6, ""),
        ],
    },
    Template {
        title: "Employee onboarding",
        summary: "Prepare equipment and accounts in parallel.",
        nodes: &[
            (StartEvent, "Offer signed", 70, 230),
            (ParallelGateway, "", 200, 230),
            (ServiceTask, "Create accounts", 370, 230),
            (ManualTask, "Prepare laptop", 370, 80),
            (ParallelGateway, "", 540, 230),
            (UserTask, "Run orientation", 700, 230),
            (EndEvent, "Ready to work", 840, 230),
        ],
        flows: &[
            (0, 1, ""),
            (1, 2, ""),
            (1, 3, ""),
            (2, 4, ""),
            (3, 4, ""),
            (4, 5, ""),
            (5, 6, ""),
        ],
    },
    Template {
        title: "Support ticket",
        summary: "Test a fix and repeat until the issue is resolved.",
        nodes: &[
            (StartEvent, "Ticket opened", 70, 230),
            (ExclusiveGateway, "", 195, 230),
            (UserTask, "Apply fix", 345, 230),
            (UserTask, "Test fix", 505, 230),
            (ExclusiveGateway, "Resolved?", 660, 230),
            (UserTask, "Investigate failure", 195, 80),
            (EndEvent, "Ticket closed", 810, 230),
        ],
        flows: &[
            (0, 1, ""),
            (1, 2, ""),
            (2, 3, ""),
            (3, 4, ""),
            (4, 5, "No"),
            (5, 1, ""),
            (4, 6, "Yes"),
        ],
    },
    Template {
        title: "Invoice processing",
        summary: "Capture, verify and pay a supplier invoice.",
        nodes: &[
            (StartEvent, "Invoice received", 70, 100),
            (ServiceTask, "Extract details", 215, 100),
            (UserTask, "Verify invoice", 375, 100),
            (UserTask, "Approve payment", 535, 100),
            (ServiceTask, "Pay supplier", 695, 100),
            (EndEvent, "Invoice paid", 840, 100),
        ],
        flows: &[(0, 1, ""), (1, 2, ""), (2, 3, ""), (3, 4, ""), (4, 5, "")],
    },
];

impl Template {
    fn build(&self, project: &ProjectData) -> Result<Vec<Mutation>, String> {
        let mut document = controller::blank_document();
        let mut name = self.title.to_owned();
        let mut copy = 2;
        while project.documents.iter().any(|d| d.name == name) {
            name = format!("{} ({copy})", self.title);
            copy += 1;
        }
        document.name = name.clone();
        let process = &mut document.processes[0];
        let diagram = &mut document.diagrams[0];
        process.name = Some(name);
        process.documentation = self.summary.to_owned().into();
        for &(kind, label, x, y) in self.nodes {
            let (width, height) = modeling::default_size(kind);
            let bounds = Bounds {
                x: f64::from(x) - width / 2.0,
                y: f64::from(y) - height / 2.0,
                width,
                height,
            };
            let node = modeling::new_node(
                kind,
                controller::id("Node").into(),
                (!label.is_empty()).then(|| label.to_owned()),
                None,
            );
            diagram.shapes.push(modeling::new_shape(
                kind,
                controller::id("Shape").into(),
                node.id.selector(),
                bounds,
            ));
            process.nodes.push(node);
        }
        let mut connections = Vec::new();
        for &(from, to, label) in self.flows {
            let nodes = &document.processes[0].nodes;
            let mut connection = modeling::connect(
                &document,
                &document.diagrams[0].id.selector(),
                &nodes[from].id.selector(),
                &nodes[to].id.selector(),
                controller::id("Flow").into(),
                controller::id("Edge").into(),
            )?;
            if !label.is_empty() {
                for change in &mut connection {
                    match change {
                        Mutation::CreateFlow { flow, .. } => flow.name = Some(label.to_owned()),
                        Mutation::CreateEdge { edge, .. } => {
                            // Keep decision labels clear of the gateway question below the diamond.
                            let (x, y) = (self.nodes[from].2, self.nodes[from].3);
                            let offset = if self.nodes[to].3 < y {
                                (-55., -94.)
                            } else {
                                (40., -28.)
                            };
                            edge.label.get_or_insert_default().bounds = Some(Bounds {
                                x: f64::from(x) + offset.0,
                                y: f64::from(y) + offset.1,
                                width: 48.,
                                height: 24.,
                            });
                        }
                        _ => {}
                    }
                }
            }
            connections.extend(connection);
        }
        let mut changes = vec![Mutation::CreateDocument { document }];
        changes.extend(connections);
        Ok(changes)
    }
}

impl ProcessCraft {
    pub(super) fn templates_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Templates", |ui| {
            ui.set_max_width(315.);
            crate::widgets::section_label(ui, "Add a model to this project");
            let palette = crate::theme::current(ui);
            for (index, template) in TEMPLATES.iter().enumerate() {
                let mut text = egui::text::LayoutJob::default();
                text.append(
                    template.title,
                    0.,
                    egui::TextFormat::simple(crate::theme::semibold(14.), palette.text),
                );
                text.append(
                    &format!("\n{}", template.summary),
                    0.,
                    egui::TextFormat::simple(crate::theme::regular(12.), palette.muted),
                );
                if ui.add(egui::Button::new(text).wrap()).clicked() {
                    self.template_model(index);
                    ui.close();
                }
            }
        });
    }

    pub(super) fn template_model(&mut self, index: usize) {
        let Some(template) = TEMPLATES.get(index) else {
            return;
        };
        if !self.prepare_navigation() {
            return;
        }
        match template.build(&self.ctl.session.snapshot().project) {
            Err(error) => self.ctl.error = format!("Could not create {}: {error}", template.title),
            Ok(changes) => {
                if self.ctl.mutate(changes) {
                    self.doc = self.ctl.session.snapshot().project.documents.len() - 1;
                    self.process_id = None;
                    self.diagram_id = None;
                    self.select(None);
                    self.view = View::Model;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use processcraft_core::commands::Request;
    use processcraft_io::interchange::{export_bpmn, prepare_import};

    #[test]
    fn templates_validate_against_the_omg_schema() {
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/check_bpmn20_xsd.py");
        let mut files = Vec::new();
        let mut app = ProcessCraft::default();
        for index in 0..TEMPLATES.len() {
            app.template_model(index);
            let snapshot = app.ctl.session.snapshot();
            let document = &snapshot.project.documents[index + 1];
            let exported = export_bpmn(&snapshot.project, document.id, false).unwrap();
            let file = std::env::temp_dir().join(format!("template-{}.bpmn", uuid::Uuid::new_v4()));
            std::fs::write(&file, exported.bytes).unwrap();
            files.push(file);
        }
        let result = std::process::Command::new("python")
            .arg(script)
            .args(&files)
            .output();
        for file in files {
            std::fs::remove_file(file).unwrap();
        }
        let output = result.expect("Python with lxml is required for the XSD check");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn templates_export_as_editable_bpmn_and_undo_as_one_step() {
        for (index, template) in TEMPLATES.iter().enumerate() {
            let mut app = ProcessCraft::default();
            let original = app.ctl.session.snapshot().content_id;
            app.template_model(index);
            let snapshot = app.ctl.session.snapshot();
            assert_eq!(snapshot.project.documents.len(), 2, "{}", app.ctl.error);
            let doc = app.current_document(&snapshot).unwrap();
            assert_eq!(doc.name, template.title);
            assert_eq!(doc.processes[0].nodes.len(), template.nodes.len());
            assert_eq!(doc.processes[0].flows.len(), template.flows.len());
            assert_eq!(doc.diagrams[0].shapes.len(), template.nodes.len());
            assert_eq!(doc.diagrams[0].edges.len(), template.flows.len());
            for (flow, (_, _, name)) in doc.processes[0].flows.iter().zip(template.flows) {
                assert_eq!(flow.name.as_deref().unwrap_or_default(), *name);
            }
            for edge in &doc.diagrams[0].edges {
                assert!(edge.waypoints.len() >= 2);
                for segment in edge.waypoints.windows(2) {
                    assert!(segment[0].x == segment[1].x || segment[0].y == segment[1].y);
                }
            }
            let exported = export_bpmn(&snapshot.project, doc.id, false).unwrap();
            let imported = prepare_import(&exported.bytes, "template.bpmn").unwrap();
            assert!(
                imported.report.editable,
                "{:?}",
                imported.report.limitations
            );
            app.history(Request::Undo);
            assert_eq!(app.ctl.session.snapshot().content_id, original);
            app.history(Request::Redo);
            assert_eq!(app.ctl.session.snapshot().content_id, snapshot.content_id);
        }
    }

    #[test]
    fn repeated_template_preserves_first_model_and_uses_fresh_ids() {
        let mut app = ProcessCraft::default();
        app.template_model(0);
        let first = app.ctl.session.snapshot().project.documents[1].clone();
        app.template_model(0);
        let snapshot = app.ctl.session.snapshot();
        assert_eq!(snapshot.project.documents[1].id, first.id);
        let second = app.current_document(&snapshot).unwrap();
        assert_eq!(second.name, "Purchase approval (2)");
        assert_ne!(second.id, first.id);
        assert_ne!(
            second.processes[0].nodes[0].id,
            first.processes[0].nodes[0].id
        );
    }
}
