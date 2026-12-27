//! Keyboard-first launcher for the same actions offered in the shell.
use super::*;
use egui::{Key, Modifiers};
use processcraft_render::ExportFormat;

#[derive(Default)]
pub(super) struct Palette {
    query: String,
    selected: usize,
}

#[derive(Clone, Copy)]
enum Action {
    Dashboard,
    Navigate(View),
    Table(bool),
    Open,
    Back,
    NewMap,
    Template(usize),
    Panel(BottomTab),
    BottomPanel,
    Conventions,
    Focus,
    Canvas(CanvasAction),
    Settings,
    Theme(Theme),
    NewModel,
    Project(PendingAction),
    Save(bool),
    Undo,
    Redo,
    Export(ExportKind),
}

#[derive(Clone, Copy)]
enum CanvasAction {
    Layout,
    Fit,
    Minimap,
    Grid,
}

struct Command {
    name: String,
    shortcut: &'static str,
    action: Action,
}

fn commands(app: &ProcessCraft) -> Vec<Command> {
    use Action::*;
    let snap = app.ctl.session.snapshot();
    let mut list = Vec::new();
    let mut add = |name: &str, shortcut, action| {
        list.push(Command {
            name: name.into(),
            shortcut,
            action,
        });
    };
    add("Project dashboard", "", Dashboard);
    add("Model library", "", Navigate(View::Library));
    add("Diagram canvas", "", Navigate(View::Model));
    add("Project dictionary", "", Navigate(View::Dictionary));
    add("Activity table", "", Table(false));
    add("RACI matrix", "", Table(true));
    add("Validate model · Problems", "", Panel(BottomTab::Problems));
    add("Toggle bottom panel", "Ctrl+J", BottomPanel);
    add("Modeling conventions", "", Conventions);
    add("Element comments", "", Panel(BottomTab::Comments));
    add("Checkpoints and reference", "", Panel(BottomTab::Revisions));
    add("Auto layout preview", "", Canvas(CanvasAction::Layout));
    add("Fit diagram", "Shift+1", Canvas(CanvasAction::Fit));
    add("Toggle minimap", "", Canvas(CanvasAction::Minimap));
    add("Toggle focus mode", "Ctrl+.", Focus);
    add("Toggle snap to grid", "", Canvas(CanvasAction::Grid));
    add("Light theme", "", Theme(crate::theme::Theme::Light));
    add("Dark theme", "", Theme(crate::theme::Theme::Dark));
    add("Settings", "", Settings);
    if snap.undo_count > 0 || app.has_drafts() {
        add("Undo", "Ctrl+Z", Undo);
    }
    if snap.redo_count > 0 {
        add("Redo", "Ctrl+Y", Redo);
    }
    if app.drill_source().is_some() {
        add("Open linked model", "Enter", Open);
    }
    if app.can_go_back() {
        add("Back to the previous model", "Alt+Left", Back);
    }
    add("New model", "", NewModel);
    add("New process map", "", NewMap);
    for (index, template) in templates::TEMPLATES.iter().enumerate() {
        add(
            &format!("New from template · {}", template.title),
            "",
            Template(index),
        );
    }
    add("New project", "Ctrl+N", Project(PendingAction::New));
    add("Open project…", "Ctrl+O", Project(PendingAction::Open));
    add("Save project", "Ctrl+S", Save(false));
    add("Save project as…", "", Save(true));
    add(
        "Export project handbook (HTML documentation)…",
        "",
        Export(ExportKind::Handbook),
    );
    add("Export BPMN…", "", Export(ExportKind::Bpmn));
    add("Export draw.io…", "", Export(ExportKind::Drawio));
    for (label, format) in [
        ("Export PDF…", ExportFormat::Pdf),
        ("Export SVG…", ExportFormat::Svg),
        ("Export PNG…", ExportFormat::Png),
    ] {
        add(label, "", Export(ExportKind::Image(format)));
    }
    list
}

impl Command {
    fn matches(&self, query: &str) -> bool {
        let terms = format!("{} {}", self.name, self.shortcut).to_lowercase();
        query
            .split_whitespace()
            .all(|word| terms.contains(&word.to_lowercase()))
    }
}

impl ProcessCraft {
    pub(in crate::app) fn open_command_palette(&mut self) {
        self.shell.commands = Some(Palette::default());
    }

    /// Run before canvas and file shortcuts. The closing keystroke also belongs to the modal.
    pub(in crate::app) fn command_palette_ui(&mut self, ctx: &egui::Context) -> bool {
        let toggle = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K));
        let mut current = self.shell.commands.take();
        if !toggle && current.is_none() {
            return false;
        }
        if self.transition_blocked()
            || self.confirm.is_some()
            || self.after_save.is_some()
            || (self.recovery_visible && !self.recovery_records.is_empty())
        {
            return false;
        }
        if toggle {
            if current.is_some() {
                return true;
            }
            current = Some(Palette::default());
        }
        let Some(mut palette) = current else {
            return false;
        };
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            return true;
        }

        let list = commands(self);
        let (choice, close) = modal(ctx, "command_palette", "Command palette", |ui| {
            palette.show(ui, &list)
        });
        if !close {
            if let Some(action) = choice {
                self.run_command(ctx, action);
            } else {
                self.shell.commands = Some(palette);
            }
        }
        true
    }

    fn run_command(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Dashboard => self.open_dashboard(),
            Action::Navigate(view) => {
                if self.prepare_navigation() {
                    self.view = view;
                }
            }
            Action::Table(raci) => {
                if self.prepare_navigation() {
                    self.view = View::Table;
                    ctx.data_mut(|data| {
                        data.insert_temp(egui::Id::unique("activity_table_raci"), raci)
                    });
                }
            }
            Action::Open => {
                if let Some(key) = self.drill_source() {
                    self.drill(&key);
                }
            }
            Action::Back => self.go_back(),
            Action::NewMap => self.new_map(),
            Action::Panel(tab) => self.reveal_panel(tab),
            Action::BottomPanel => self.toggle_bottom_panel(),
            Action::Focus => self.toggle_focus_mode(),
            Action::Conventions => self.open_conventions(),
            Action::Canvas(action) => {
                if !self.show_canvas() {
                    return;
                }
                match action {
                    CanvasAction::Layout => {
                        self.shell.focus = false;
                        self.start_layout(ctx);
                    }
                    CanvasAction::Fit => ctx.data_mut(|data| {
                        data.insert_temp(egui::Id::unique("processcraft-fit-clicked"), true);
                    }),
                    CanvasAction::Minimap => self.canvas.minimap = !self.canvas.minimap,
                    CanvasAction::Grid => self.canvas.grid_snap = !self.canvas.grid_snap,
                }
            }
            Action::Settings => self.shell.automation = true,
            Action::Theme(theme) => {
                self.theme = theme;
                self.apply_theme(ctx);
            }
            Action::NewModel => self.new_model(),
            Action::Template(index) => self.template_model(index),
            Action::Project(action) => self.new_or_open(action),
            Action::Save(force_as) => {
                self.save(force_as);
            }
            Action::Undo => self.history(Request::Undo),
            Action::Redo => self.history(Request::Redo),
            Action::Export(format) => self.export_document(ctx, format),
        }
    }
}

impl Palette {
    fn show(&mut self, ui: &mut egui::Ui, list: &[Command]) -> Option<Action> {
        let window = ui.ctx().content_rect().size();
        ui.set_width((window.x - 48.0).clamp(160.0, 480.0));
        let (up, down, enter) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
        let label = ui.label("Search commands");
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut self.query)
                    .char_limit(128)
                    .desired_width(f32::INFINITY)
                    .hint_text("Try template, RACI or PDF"),
            )
            .labelled_by(label.id);
        field.request_focus();
        let results: Vec<_> = list.iter().filter(|cmd| cmd.matches(&self.query)).collect();
        if field.changed() || self.selected >= results.len() {
            self.selected = 0;
        }
        if !results.is_empty() && up {
            self.selected = (self.selected + results.len() - 1) % results.len();
        } else if !results.is_empty() && down {
            self.selected = (self.selected + 1) % results.len();
        }
        // Keep keyboard focus in the search field and announce the highlighted action.
        let current = results.get(self.selected);
        let status = ui.small(current.map_or_else(
            || "No commands found. Try fewer words.".to_owned(),
            |cmd| format!("{} of {} · {}", self.selected + 1, results.len(), cmd.name),
        ));
        ui.ctx().accesskit_node_builder(status.id, |node| {
            node.set_live(egui::accesskit::Live::Polite);
        });
        let mut chosen = current.filter(|_| enter).map(|cmd| cmd.action);
        egui::ScrollArea::vertical()
            .max_height((window.y - 180.0).clamp(40.0, 300.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, command) in results.iter().enumerate() {
                    let active = index == self.selected;
                    let response = ui.add_sized(
                        [ui.available_width(), 28.0],
                        egui::Button::selectable(active, &command.name)
                            .shortcut_text(command.shortcut),
                    );
                    if active && (up || down || field.changed() || field.gained_focus()) {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        chosen = Some(command.action);
                    }
                }
            });
        ui.small("Up/Down to select   ·   Enter to run   ·   Esc to close");
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, RawInput};

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: if matches!(key, Key::K | Key::J | Key::Period) {
                Modifiers::COMMAND
            } else {
                Modifiers::NONE
            },
        }
    }

    fn frame(app: &mut ProcessCraft, ctx: &Context, events: Vec<Event>) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(720., 480.))),
                events,
                ..Default::default()
            },
            |ui| {
                if !app.command_palette_ui(ui.ctx()) {
                    app.canvas_shortcuts(ui.ctx());
                }
                app.shell_shortcuts(ui.ctx());
            },
        );
        output.textures_delta.clear();
        output
    }

    #[test]
    fn search_matches_all_words_and_shortcuts_and_includes_every_template() {
        let list = commands(&ProcessCraft::default());
        let count = |q| list.iter().filter(|cmd| cmd.matches(q)).count();
        assert_eq!(count("  html   ExP "), 1);
        assert_eq!(count("Ctrl+S"), 1);
        assert_eq!(count("template"), templates::TEMPLATES.len());
        assert_eq!(count("template PDF"), 0);
        assert_eq!(count("  "), list.len());
    }

    #[test]
    fn keyboard_opens_filters_navigates_and_runs_without_editing_canvas() {
        let mut app = ProcessCraft {
            theme: Theme::Dark,
            recovery_visible: false,
            ..Default::default()
        };
        let ctx = Context::default();
        ctx.enable_accesskit();
        let generation = app.ctl.session.snapshot().generation;
        frame(&mut app, &ctx, vec![key(Key::K)]);
        frame(
            &mut app,
            &ctx,
            vec![key(Key::S), Event::Text("theme".into())],
        );
        assert_eq!(app.shell.commands.as_ref().unwrap().query, "theme");
        assert!(!app.canvas.space_tool);
        let output = frame(&mut app, &ctx, vec![key(Key::ArrowUp)]);
        let tree = output.platform_output.accesskit_update.unwrap();
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.live() == Some(egui::accesskit::Live::Polite)
                && node.value() == Some("2 of 2 · Dark theme")
        }));
        assert_eq!(app.shell.commands.as_ref().unwrap().selected, 1);
        frame(&mut app, &ctx, vec![key(Key::ArrowDown)]);
        assert_eq!(app.shell.commands.as_ref().unwrap().selected, 0);
        frame(&mut app, &ctx, vec![key(Key::Enter)]);
        assert!(app.shell.commands.is_none());
        assert!(app.theme == Theme::Light);
        assert_eq!(app.ctl.session.snapshot().generation, generation);
    }

    #[test]
    fn panel_commands_reveal_the_canvas_and_shortcuts_respect_the_modal() {
        let mut app = ProcessCraft {
            view: View::Library,
            recovery_visible: false,
            ..Default::default()
        };
        let ctx = Context::default();
        frame(&mut app, &ctx, vec![key(Key::Period)]);
        assert_eq!(app.view, View::Model);
        assert!(app.shell.focus);
        frame(&mut app, &ctx, vec![key(Key::K)]);
        let previous = app.shell.bottom;
        frame(&mut app, &ctx, vec![key(Key::J), key(Key::Period)]);
        assert!(app.shell.focus);
        assert_eq!(app.shell.bottom, previous);
        frame(&mut app, &ctx, vec![key(Key::Escape)]);
        frame(&mut app, &ctx, vec![key(Key::J)]);
        assert!(!app.shell.focus);
        assert!(app.shell.bottom.is_some());
        app.view = View::Dashboard;
        app.run_command(&ctx, Action::Panel(BottomTab::Revisions));
        assert_eq!(app.view, View::Model);
        assert_eq!(app.shell.bottom, Some(BottomTab::Revisions));
    }

    #[test]
    fn no_match_and_cancel_never_run_a_command_or_bypass_confirmation() {
        let mut app = ProcessCraft {
            recovery_visible: false,
            ..Default::default()
        };
        let ctx = Context::default();
        app.open_command_palette();
        frame(&mut app, &ctx, vec![]);
        frame(
            &mut app,
            &ctx,
            vec![Event::Text("zzz".into()), key(Key::Enter)],
        );
        assert!(app.shell.commands.is_some());
        frame(&mut app, &ctx, vec![key(Key::Escape)]);
        assert!(app.shell.commands.is_none());
        assert_eq!(app.view, View::Model);
        app.confirm = Some(PendingAction::Close);
        frame(&mut app, &ctx, vec![key(Key::K)]);
        assert!(app.shell.commands.is_none());
        assert_eq!(app.confirm, Some(PendingAction::Close));
    }
}
