//! The app: what's open, commands and their keys, and the question before losing changes.

use std::path::PathBuf;

use egui::{Context, Key, KeyboardShortcut, Modifiers, Pos2, ViewportCommand};
use ophanim_core::board::{Board, Tool};
use ophanim_core::dial::Palette;
use ophanim_core::drawing::{Drawing, Order};
use ophanim_core::geom::pt;
use ophanim_core::symbol::Symbol;
use ophanim_core::view::View;

use crate::files::{Done, Files, stem};
use crate::i18n::I18n;
use crate::sizes::{Editing, What};
use crate::{canvas, labels, menu, puck, sizes, theme};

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
    /// Show or hide the sizes beside lines and rectangles.
    Sizes,
    /// Show or hide the numbered squares.
    Squares,
    /// Whether pen strokes become the regular shapes they nearly are.
    Shapes,
    /// The next line style: solid, dashed, dotted, dash and dot.
    NextDash,
    /// Moves the selection to the front or back of the others.
    Order(Order),
    AddVersion,
    NextVersion,
    PreviousVersion,
    /// Open the puck at the pointer, or close it.
    Puck,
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
    /// Where the menu of an object was opened, while it is.
    pub menu: Option<Pos2>,
    pub palette: Palette,
    /// A size being typed.
    pub editing: Option<Editing>,
    /// Where the window's content is, as of the last frame.
    pub window: egui::Rect,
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
            menu: None,
            palette: Palette::default(),
            editing: None,
            window: ctx.content_rect(),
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

    pub fn is_editing_size(&self) -> bool {
        let what = self.editing.as_ref().map(Editing::what);
        matches!(what, Some(What::Size(_)))
    }

    pub fn is_editing_width(&self) -> bool {
        self.editing
            .as_ref()
            .is_some_and(|e| e.what() == What::Width)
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
            Command::Order(order) => (false, self.board.can_order(*order)),
            Command::Grid => (self.board.grid, true),
            Command::Snap => (self.board.snap, true),
            Command::Sizes => (self.board.sizes, true),
            Command::Squares => (self.board.squares, true),
            Command::Shapes => (self.board.shapes, true),
            Command::NextDash => (!self.board.dash().is_solid(), true),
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
            Command::Sizes => self.board.sizes = !self.board.sizes,
            Command::Squares => self.board.squares = !self.board.squares,
            Command::Shapes => self.board.shapes = !self.board.shapes,
            Command::NextDash => self.board.next_dash(),
            Command::Order(order) => self.board.order(order),
            Command::AddVersion => self.board.add_version(),
            Command::NextVersion => self.board.cycle_version(true),
            Command::PreviousVersion => self.board.cycle_version(false),
            Command::Puck => puck::toggle(self, self.window),
            Command::FullScreen => {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_full_screen(ctx)));
            }
            Command::Controls => {
                puck::close(self);
                menu::close(self);
                self.controls = !self.controls;
            }
            Command::Thicker | Command::Thinner => {
                puck::widen(self, command == Command::Thicker);
                self.board.end_restyle();
            }
            Command::ResetView => self.view = View::default(),
            // One thing at a time, the most recent first.
            Command::Escape => {
                if self.menu.is_some() {
                    menu::close(self);
                } else if self.puck.is_open() {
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
        let versions = self.board.all_versions();
        self.files.save(ctx, versions, path, kind, self.name());
    }

    /// Leaves this drawing, asking first if it has unsaved changes.
    fn leave(&mut self, ctx: &Context, to: Leaving) {
        puck::close(self);
        menu::close(self);
        self.board.cancel();
        if self.board.is_unsaved() {
            self.asking = Some(to);
        } else {
            self.go(ctx, to);
        }
    }

    fn go(&mut self, ctx: &Context, to: Leaving) {
        match to {
            Leaving::New => self.show(None, Vec::new()),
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

    fn show(&mut self, path: Option<PathBuf>, versions: Vec<Drawing>) {
        self.editing = None;
        self.board.replace(versions);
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
            Done::Opened(path, versions) => self.show(Some(path), versions),
            Done::Saved(path, versions) => {
                self.board.mark_saved(versions);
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
        if self.board.typed().is_some() {
            type_size(&mut self.board, ctx);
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

/// While a line or rectangle is drawn, keys type its size; Esc drops it.
fn type_size(board: &mut Board, ctx: &Context) {
    for e in ctx.input(|i| i.events.clone()) {
        match e {
            egui::Event::Text(text) => {
                let fits = |c: &char| c.is_ascii_digit() || " .,x*@cm".contains(*c);
                board.type_size(|t| t.extend(text.to_lowercase().chars().filter(fits)));
            }
            egui::Event::Key {
                key: Key::Backspace,
                pressed: true,
                ..
            } => board.type_size(|t| {
                t.pop();
            }),
            egui::Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } => board.cancel(),
            _ => {}
        }
    }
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
        ctrl(Key::CloseBracket, Command::Order(Order::Forward)),
        ctrl(Key::OpenBracket, Command::Order(Order::Backward)),
        key(Key::CloseBracket, Command::Order(Order::Front)),
        key(Key::OpenBracket, Command::Order(Order::Back)),
        key(Key::V, Command::Tool(Tool::Select)),
        key(Key::P, Command::Tool(Tool::Pen)),
        key(Key::L, Command::Tool(Tool::Line)),
        key(Key::R, Command::Tool(Tool::Rect)),
        key(Key::F, Command::Tool(Tool::Symbol(Symbol::Person))),
        key(Key::T, Command::Tool(Tool::Symbol(Symbol::Desk))),
        // As on the remote: - and + undo and redo, left and right change the version, up and
        // down the line's width.
        key(Key::Minus, Command::Undo),
        key(Key::Equals, Command::Redo),
        key(Key::Plus, Command::Redo),
        key(Key::Home, Command::Puck),
        key(Key::A, Command::PreviousVersion),
        key(Key::D, Command::NextVersion),
        key(Key::W, Command::Thicker),
        key(Key::S, Command::Thinner),
        key(Key::ArrowLeft, Command::PreviousVersion),
        key(Key::ArrowRight, Command::NextVersion),
        key(Key::ArrowUp, Command::Thicker),
        key(Key::ArrowDown, Command::Thinner),
        key(Key::E, Command::Tool(Tool::Eraser)),
        key(Key::G, Command::Grid),
        key(Key::M, Command::Sizes),
        key(Key::Q, Command::Squares),
        key(Key::X, Command::Shapes),
        key(Key::B, Command::NextDash),
        key(Key::C, Command::AddVersion),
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
        let title = format!(
            "{unsaved}{} - Ophanim v{}",
            self.name(),
            env!("CARGO_PKG_VERSION")
        );
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let window = ui.max_rect();
        self.window = window;
        let taken = self.asking.is_none()
            && self.controls
            && (menu::input(self, ui, window) || puck::input(self, ui, window));
        let map = canvas::show(self, ui, taken);
        puck::hold(self, &ctx, window);
        if self.controls {
            labels::show(self, &ctx);
            puck::show(self, ui, window);
            menu::show(self, ui, window);
        }
        sizes::field(self, &ctx, &map, ui.painter());
        labels::message(self, &ctx);
        self.ask(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::CANVAS.to_normalized_gamma_f32()
    }
}
