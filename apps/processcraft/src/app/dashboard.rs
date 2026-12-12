//! Project-wide activity documentation review and model navigation.
use super::{
    analyst_views::{TableItem, capability_label, data_table},
    *,
};
use crate::theme;
use processcraft_core::queries::dashboard::{Summary, summary};
use std::sync::Arc;

#[derive(Clone)]
struct CachedSummary {
    session: String,
    generation: u64,
    summary: Arc<Summary>,
}

impl ProcessCraft {
    pub(super) fn dashboard_ui(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.ctl.session.snapshot();
        let project = &snapshot.project;
        let session = self.ctl.session.id();
        let cache_id = egui::Id::unique("dashboard_summary");
        let summary = ui
            .ctx()
            .data(|data| data.get_temp::<CachedSummary>(cache_id))
            .filter(|cached| cached.session == session && cached.generation == snapshot.generation)
            .map(|cached| cached.summary)
            .unwrap_or_else(|| {
                let summary = Arc::new(summary(project));
                ui.ctx().data_mut(|data| {
                    data.insert_temp(
                        cache_id,
                        CachedSummary {
                            session: session.clone(),
                            generation: snapshot.generation,
                            summary: summary.clone(),
                        },
                    )
                });
                summary
            });
        let p = self.theme.palette();
        ui.horizontal_wrapped(|ui| {
            ui.heading("Project dashboard");
            if ui.button("Library").clicked() && self.prepare_navigation() {
                self.view = View::Library;
            }
        });
        ui.label(egui::RichText::new(&project.name).color(p.muted));
        ui.add_space(4.0);
        let metrics = [
            ("Models", project.documents.len()),
            ("Activities", summary.total.activities),
            ("Comments", project.comments.len()),
            ("Checkpoints", project.checkpoints.len()),
        ];
        let count = if ui.available_width() >= 560.0 { 4 } else { 2 };
        for group in metrics.chunks(count) {
            ui.columns(count, |columns| {
                for (column, &(title, value)) in columns.iter_mut().zip(group) {
                    egui::Frame::new()
                        .fill(p.base)
                        .stroke(egui::Stroke::new(1.0, p.border))
                        .corner_radius(theme::RADIUS_CARD)
                        .inner_margin(12)
                        .show(column, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(egui::RichText::new(title).color(p.muted));
                            ui.label(
                                egui::RichText::new(value.to_string()).font(theme::semibold(22.0)),
                            );
                        });
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!(
                    "Dictionary entries · {}",
                    project.dictionary_entries.len()
                ))
                .clicked()
                && self.prepare_navigation()
            {
                self.view = View::Dictionary;
            }
            ui.label(format!(
                "Attribute definitions · {}",
                project.attribute_definitions.len()
            ));
        });
        ui.add_space(6.0);
        ui.strong("Activity documentation");
        let total = &summary.total;
        if total.activities > 0 {
            let ratio = total.documented as f32 / total.activities as f32;
            ui.label(format!(
                "{} of {} activities documented  ·  {} missing",
                total.documented,
                total.activities,
                total.activities - total.documented
            ));
            ui.add(
                egui::ProgressBar::new(ratio)
                    .desired_height(8.0)
                    .fill(p.accent),
            );
        } else {
            ui.label("No modeled activities yet. Add a task to start tracking documentation.");
        }
        if summary.models.iter().any(Option::is_none) {
            ui.weak("Preserved source models are excluded from activity counts.");
        }
        ui.add_space(6.0);
        let filter_id = egui::Id::unique(("dashboard_gaps", session));
        let mut gaps = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(filter_id))
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.strong("Open a model");
            if ui
                .checkbox(&mut gaps, "Missing documentation only")
                .changed()
            {
                ui.ctx().data_mut(|data| data.insert_temp(filter_id, gaps));
            }
        });
        let mut rows = Vec::new();
        let mut indices = Vec::new();
        for (index, (doc, coverage)) in project.documents.iter().zip(&summary.models).enumerate() {
            if gaps
                && coverage
                    .as_ref()
                    .is_none_or(|c| c.documented == c.activities)
            {
                continue;
            }
            let (documented, missing) = match coverage {
                Some(c) => (
                    format!("{} / {}", c.documented, c.activities),
                    (c.activities - c.documented).to_string(),
                ),
                None => ("—".into(), "—".into()),
            };
            indices.push(index);
            rows.push(TableItem {
                key: doc.id.to_string(),
                cells: vec![
                    doc.name.clone(),
                    documented,
                    missing,
                    capability_label(&doc.capability).into(),
                ],
                tooltip: format!("Open {}", doc.name),
                selected: self.doc == index,
            });
        }
        if rows.is_empty() {
            if gaps {
                ui.label("No modeled activities are missing documentation.");
            } else if crate::widgets::primary_button(ui, "New model").clicked() {
                self.new_model();
            }
            return;
        }
        let height = ui.available_height().clamp(150.0, 600.0);
        if let Some((row, _)) = data_table(
            ui,
            "dashboard_models",
            &["MODEL", "DOCUMENTED", "MISSING", "CAPABILITY"],
            &[220.0, 140.0, 100.0, 160.0],
            &rows,
            height,
        ) && self.prepare_navigation()
        {
            self.doc = indices[row];
            self.process_id = None;
            self.diagram_id = None;
            self.select(None);
            self.view = View::Model;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use processcraft_core::{bpmn_model::NodeDetails, queries::dashboard::Coverage};

    #[test]
    fn coverage_counts_nested_activities_once_and_skips_preserved_source() {
        let mut project = controller::blank_project();
        let model = Arc::make_mut(&mut project.documents[0]);
        let node = |id, kind, text: &str| Node {
            flow_metadata: None,
            item_aware: None,
            id: controller::id(id).into(),
            name: None,
            documentation: text.into(),
            base_extras: None,
            kind,
            details: None,
            loop_characteristics: None,
            io_specification: None,
            activity: None,
            owner: String::new(),
            contact: String::new(),
        };
        let mut subprocess = node("Sub", NodeKind::SubProcess, "Approve order");
        subprocess.details = Some(NodeDetails::SubProcess {
            content: Box::new(FlowContainer {
                nodes: vec![node("Task", NodeKind::UserTask, " ")],
                ..Default::default()
            }),
        });
        model.processes[0].nodes = vec![node("Start", NodeKind::StartEvent, "Begin"), subprocess];
        model.diagrams.clear();
        let mut preserved = controller::blank_document();
        preserved.capability = Capability::PreservedSource {
            source_resource_id: controller::id("Source"),
        };
        project.documents.push(Arc::new(preserved));
        project
            .documents
            .push(Arc::new(controller::blank_document()));
        let report = summary(&project);
        assert_eq!(
            report.total,
            Coverage {
                activities: 2,
                documented: 1
            }
        );
        assert_eq!(
            report.models,
            vec![Some(report.total), None, Some(Coverage::default())]
        );
    }

    #[test]
    fn keyboard_opens_a_dashboard_model_without_changing_content() {
        let mut app = ProcessCraft {
            view: View::Dashboard,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        app.apply_theme(&ctx);
        let snapshot = app.ctl.session.snapshot();
        let id = egui::Id::unique((
            "dashboard_models",
            &snapshot.project.documents[0].id.to_string(),
        ));
        let render = |app: &mut ProcessCraft, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(920.0, 720.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    app.analyst_views_panel(ui);
                },
            );
            output.textures_delta.clear();
        };
        render(&mut app, vec![]);
        ctx.memory_mut(|m| m.request_focus(id));
        render(&mut app, vec![]);
        assert!(ctx.memory(|m| m.has_focus(id)));
        render(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(app.view, View::Model);
        assert_eq!(app.ctl.session.snapshot().generation, snapshot.generation);
    }
}
