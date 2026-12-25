//! The app: what's open, commands and their keys, and the question before losing changes.

use std::path::PathBuf;

use egui::{Context, Key, KeyboardShortcut, Modifiers, ViewportCommand};
use ophanim_core::board::{Board, Tool};
use ophanim_core::dial::Palette;
use ophanim_core::drawing::Drawing;
use ophanim_core::geom::pt;
use ophanim_core::symbol::Symbol;
use ophanim_core::view::View;

use crate::files::{Done, Files, stem};
use crate::i18n::I18n;
use crate::{canvas, labels, puck, theme};

/// How far a duplicate lands from its original, pixels.
const DUPLICATE_PX: f64 = 24.0;

/// Something the user asked for, by key or on the dial.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    New,
    /// Open this file, or ask which.
    Open(Option<PathBuf>),
    Save,
    SaveAs,
    Undo,
    Redo,
    Tool(Tool),
    Delete,
    Duplicate,
    SelectAll,
    Grid,
    Snap,
    FullScreen,
    /// Show or hide the puck and labels.
    Controls,
    Thicker,
    Thinner,
    ResetView,
    Escape,
}

/// What waits for an answer about unsaved changes, or for the save that answer started.
#[derive(Debug, Clone, PartialEq)]
enum Leaving {
    New,
    Open(Option<PathBuf>),
    Quit,
}

pub struct App {
    pub i18n: I18n,
    pub board: Board,
    pub view: View,
    pub path: Option<PathBuf>,
    /// Whether the puck and labels show.
    pub controls: bool,
    pub puck: puck::Puck,
    pub palette: Palette,
    pub message: Option<String>,
    /// Where the pointer last was, to pan by how far it moves.
    pub pointer: Option<egui::Pos2>,
    files: Files,
    /// The question about unsaved changes is open.
    asking: Option<Leaving>,
    /// What to do once the save under way is done.
    after_save: Option<Leaving>,
    /// Closing was agreed to: don't ask again.
    quit: bool,
    title: String,
}

impl App {
    pub fn new(ctx: &Context, open: Option<PathBuf>) -> Self {
        theme::apply(ctx);
        let mut app = Self {
            i18n: I18n::english(),
            board: Board::default(),
            view: View::default(),
            path: None,
            controls: true,
            puck: puck::Puck::default(),
            palette: Palette::default(),
            message: None,
            pointer: None,
            files: Files::default(),
            asking: None,
            after_save: None,
            quit: false,
            title: String::new(),
        };
        if open.is_some() {
            app.run(ctx, Command::Open(open));
        }
        app
    }

    /// The drawing's name, for the title and the save dialog.
    pub fn name(&self) -> String {
        self.path
            .as_deref()
            .map_or_else(|| self.i18n.t("untitled"), stem)
    }

    /// Whether what `command` switches is on, and whether it would do anything now.
    pub fn state(&self, command: &Command) -> (bool, bool) {
        match command {
            Command::Tool(tool) => (self.board.tool() == *tool, true),
            Command::Undo => (false, self.board.can_undo()),
            Command::Redo => (false, self.board.can_redo()),
            Command::Delete | Command::Duplicate => (false, !self.board.selection().is_empty()),
            Command::Grid => (self.board.grid, true),
            Command::Snap => (self.board.snap, true),
            _ => (false, true),
        }
    }

    pub fn run(&mut self, ctx: &Context, command: Command) {
        match command {
            Command::New => self.leave(ctx, Leaving::New),
            Command::Open(path) => self.leave(ctx, Leaving::Open(path)),
            Command::Save => self.save(ctx, self.path.clone()),
            Command::SaveAs => self.save(ctx, None),
            Command::Undo => self.board.undo(),
            Command::Redo => self.board.redo(),
            Command::Tool(tool) => self.board.set_tool(tool),
            Command::Delete => self.board.delete_selection(),
            Command::Duplicate => {
                let by = self.view.to_mm(DUPLICATE_PX);
                self.board.duplicate_selection(pt(by, by));
            }
            Command::SelectAll => self.board.select_all(),
            Command::Grid => self.board.grid = !self.board.grid,
            Command::Snap => self.board.snap = !self.board.snap,
            Command::FullScreen => {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_full_screen(ctx)));
            }
            Command::Controls => {
                puck::close(self);
                self.controls = !self.controls;
            }
            Command::Thicker | Command::Thinner => {
                puck::widen(self, command == Command::Thicker);
                self.board.end_restyle();
            }
            Command::ResetView => self.view = View::default(),
            // One thing at a time, the most recent first.
            Command::Escape => {
                if self.puck.is_open() {
                    puck::close(self);
                } else if self.board.is_dragging() {
                    self.board.cancel();
                } else if !self.board.selection().is_empty() {
                    self.board.deselect();
                } else if is_full_screen(ctx) {
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                }
            }
        }
    }

    fn save(&mut self, ctx: &Context, path: Option<PathBuf>) {
        let kind = self.i18n.t("file-kind");
        let drawing = self.board.drawing().clone();
        self.files.save(ctx, drawing, path, kind, self.name());
    }

    /// Leaves this drawing, asking first if it has unsaved changes.
    fn leave(&mut self, ctx: &Context, to: Leaving) {
        puck::close(self);
        self.board.cancel();
        if self.board.is_unsaved() {
            self.asking = Some(to);
        } else {
            self.go(ctx, to);
        }
    }

    fn go(&mut self, ctx: &Context, to: Leaving) {
        match to {
            Leaving::New => self.show(None, Drawing::default()),
            Leaving::Open(path) => {
                let kind = self.i18n.t("file-kind");
                self.files.open(ctx, path, kind);
            }
            Leaving::Quit => {
                self.quit = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    fn show(&mut self, path: Option<PathBuf>, drawing: Drawing) {
        self.board.replace(drawing);
        self.view = View::default();
        self.path = path;
        self.message = None;
    }

    fn finish_file_job(&mut self, ctx: &Context) {
        let Some(done) = self.files.poll() else {
            return;
        };
        let after_save = self.after_save.take();
        match done {
            Done::Cancelled => {}
            Done::Opened(path, drawing) => self.show(Some(path), drawing),
            Done::Saved(path, drawing) => {
                self.board.mark_saved(drawing);
                self.path = Some(path);
                self.message = None;
                if let Some(to) = after_save {
                    self.leave(ctx, to);
                }
            }
            Done::OpenFailed(path, e) => {
                tracing::warn!("opening a drawing: {e}");
                self.message = Some(self.open_message(&path, &e));
            }
            Done::SaveFailed(path, e) => {
                tracing::warn!("saving a drawing: {e}");
                let name = stem(&path);
                self.message = Some(self.i18n.t_args("save-failed", &[("name", name.into())]));
            }
        }
    }

    fn open_message(&self, path: &std::path::Path, e: &ophanim_core::file::OpenError) -> String {
        use ophanim_core::file::OpenError;
        let id = match e {
            OpenError::Read(_) => "open-failed-read",
            OpenError::Newer(_) => "open-failed-newer",
            OpenError::Format(_) | OpenError::Invalid => "open-failed-format",
        };
        self.i18n.t_args(id, &[("name", stem(path).into())])
    }

    fn ask(&mut self, ctx: &Context) {
        let Some(to) = self.asking.clone() else {
            return;
        };
        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
            ui.heading(
                self.i18n
                    .t_args("unsaved-question", &[("name", self.name().into())]),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                for (id, choice) in [
                    ("save", Answer::Save),
                    ("dont-save", Answer::Discard),
                    ("cancel", Answer::Cancel),
                ] {
                    if ui.button(self.i18n.t(id)).clicked() {
                        answer = Some(choice);
                    }
                }
            });
        });
        if modal.should_close() {
            answer = answer.or(Some(Answer::Cancel));
        }
        let Some(answer) = answer else {
            return;
        };
        self.asking = None;
        match answer {
            Answer::Save if !self.files.is_busy() => {
                self.save(ctx, self.path.clone());
                self.after_save = Some(to);
            }
            Answer::Discard => self.go(ctx, to),
            Answer::Save | Answer::Cancel => {}
        }
    }

    fn keys(&mut self, ctx: &Context) {
        if self.asking.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }
        for (shortcut, command) in shortcuts() {
            if ctx.input_mut(|i| i.consume_shortcut(&shortcut)) {
                self.run(ctx, command);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Answer {
    Save,
    Discard,
    Cancel,
}

pub fn is_full_screen(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
}

/// The keys. A shortcut also matches with Shift held if none with Shift comes before it.
fn shortcuts() -> Vec<(KeyboardShortcut, Command)> {
    let key = |k, c| (KeyboardShortcut::new(Modifiers::NONE, k), c);
    let ctrl = |k, c| (KeyboardShortcut::new(Modifiers::COMMAND, k), c);
    let ctrl_shift = |k, c| {
        (
            KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k),
            c,
        )
    };
    vec![
        ctrl_shift(Key::S, Command::SaveAs),
        ctrl_shift(Key::Z, Command::Redo),
        ctrl(Key::S, Command::Save),
        ctrl(Key::Z, Command::Undo),
        ctrl(Key::Y, Command::Redo),
        ctrl(Key::N, Command::New),
        ctrl(Key::O, Command::Open(None)),
        ctrl(Key::A, Command::SelectAll),
        ctrl(Key::D, Command::Duplicate),
        ctrl(Key::Num0, Command::ResetView),
        key(Key::V, Command::Tool(Tool::Select)),
        key(Key::P, Command::Tool(Tool::Pen)),
        key(Key::L, Command::Tool(Tool::Line)),
        key(Key::R, Command::Tool(Tool::Rect)),
        key(Key::F, Command::Tool(Tool::Symbol(Symbol::Person))),
        key(Key::T, Command::Tool(Tool::Symbol(Symbol::Desk))),
        // As on the remote: left and right undo and redo, up and down change the width.
        key(Key::A, Command::Undo),
        key(Key::D, Command::Redo),
        key(Key::W, Command::Thicker),
        key(Key::S, Command::Thinner),
        key(Key::ArrowLeft, Command::Undo),
        key(Key::ArrowRight, Command::Redo),
        key(Key::ArrowUp, Command::Thicker),
        key(Key::ArrowDown, Command::Thinner),
        key(Key::E, Command::Tool(Tool::Eraser)),
        key(Key::G, Command::Grid),
        key(Key::N, Command::Snap),
        key(Key::H, Command::Controls),
        key(Key::F11, Command::FullScreen),
        key(Key::Delete, Command::Delete),
        key(Key::Backspace, Command::Delete),
        key(Key::Escape, Command::Escape),
    ]
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.finish_file_job(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit {
            if self.files.is_busy() {
                // Closing now could cut a save short.
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.after_save = Some(Leaving::Quit);
            } else if self.board.is_unsaved() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.leave(ctx, Leaving::Quit);
            }
        }
        self.keys(ctx);
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned()));
        if let Some(path) = dropped
            && self.asking.is_none()
        {
            self.run(ctx, Command::Open(Some(path)));
        }
        let unsaved = if self.board.is_unsaved() { "• " } else { "" };
        let title = format!("{unsaved}{} - Ophanim", self.name());
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let window = ui.max_rect();
        let taken = self.asking.is_none() && self.controls && puck::input(self, ui, window);
        canvas::show(self, ui, taken);
        if self.controls {
            labels::show(self, &ctx);
            puck::show(self, ui, window);
        }
        labels::message(self, &ctx);
        self.ask(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::CANVAS.to_normalized_gamma_f32()
    }
}
