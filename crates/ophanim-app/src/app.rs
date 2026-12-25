//! The app: what's open, commands and their keys, and the question before losing changes.

use std::path::PathBuf;
use std::time::Instant;

use egui::{Context, Key, KeyboardShortcut, Modifiers, Pos2, ViewportCommand};
use ophanim_core::board::{Board, Tool};
use ophanim_core::dial::Palette;
use ophanim_core::drawing::Order;
use ophanim_core::file::Document;
use ophanim_core::geom::pt;
use ophanim_core::session::{self, Session};
use ophanim_core::settings::{self, Settings};
use ophanim_core::symbol::Symbol;
use ophanim_core::view::View;

use crate::data::{AT_START, LastRun, Running};
use crate::debug::Debug;
use crate::files::{Done, Files, stem};
use crate::helper::Refused;
use crate::i18n::I18n;
use crate::keeper::Keeper;
use crate::pictures::Pictures;
use crate::sizes::{Editing, What};
use crate::updater::{News, Updates};
use crate::{canvas, chrome, debug, labels, menu, pictures, puck, sizes, theme};

/// How far a duplicate lands from its original, pixels.
const DUPLICATE_PX: f64 = 24.0;
/// The most pictures taken from one drop.
const MOST_DROPPED: usize = 20;
/// Between pictures dropped together, points.
const DROPPED_APART: f32 = 24.0;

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
    /// The tool used before this one, and back.
    SwapTool,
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
    Larger,
    Smaller,
    /// Swaps left and right, or top and bottom.
    Flip {
        vertical: bool,
    },
    /// Shows a picture's dark parts light and the light ones dark.
    Invert,
    ResetView,
    /// Show or hide the Debug panel.
    Debug,
    Minimize,
    /// Fill the display, or go back to the size before.
    Maximize,
    Quit,
    /// The next step to a newer release: download it, or restart into it.
    Update,
    CheckUpdates,
    CheckAtStart(bool),
    /// Back to the version before the last update.
    GoBack,
    ReleasePage,
    Escape,
}

/// What waits for an answer about unsaved changes, or for the save that answer started.
#[derive(Debug, Clone, PartialEq)]
enum Leaving {
    New,
    Open(Option<PathBuf>),
    Quit,
    /// Restart into the update, or into the version before the last one.
    Update,
    GoBack,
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
    pub pictures: Pictures,
    /// Where files were last dropped, and how many of them were placed since.
    dropped: (Option<Pos2>, usize),
    pub debug: Debug,
    pub updates: Updates,
    pub settings: Settings,
    settings_file: Option<PathBuf>,
    keeper: Keeper,
    /// Held while this copy keeps the session.
    running: Option<Running>,
    pub last_run: LastRun,
    folder: Option<PathBuf>,
    /// The graphics card and its driver, for Debug.
    pub graphics: String,
    /// The first frame was shown.
    is_up: bool,
    /// When this run counts as past its start.
    steady_at: Option<Instant>,
}

/// What the app starts with.
#[derive(Debug)]
pub struct Start {
    /// A drawing to open.
    pub open: Option<PathBuf>,
    /// The data folder.
    pub folder: Option<PathBuf>,
    pub running: Option<Running>,
    pub last_run: LastRun,
    pub graphics: String,
}

impl App {
    pub fn new(ctx: &Context, start: Start) -> Self {
        theme::apply(ctx);
        let mut settings_file = start.folder.as_ref().map(|f| f.join(settings::FILE));
        let loaded = settings_file.as_deref().map(Settings::load);
        let settings = loaded.unwrap_or(Ok(Settings::default()));
        let settings = settings.unwrap_or_else(|e| {
            tracing::warn!("the settings can't be read, and stay as they are: {e}");
            settings_file = None;
            Settings::default()
        });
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
            pictures: Pictures::default(),
            dropped: (None, 0),
            debug: Debug::default(),
            updates: Updates::new(settings.check_updates),
            settings,
            settings_file,
            keeper: Keeper::new(None, None),
            running: start.running,
            last_run: start.last_run,
            folder: start.folder,
            graphics: start.graphics,
            is_up: false,
            steady_at: Some(Instant::now() + AT_START),
        };
        app.restore();
        if start
            .open
            .as_deref()
            .is_some_and(|f| !pictures::is_drawing(f))
        {
            app.pictures.read(start.open);
        } else if start.open.is_some() {
            app.run(ctx, Command::Open(start.open));
        } else if let Some(path) = app.path.clone() {
            // It may have changed since, or be gone.
            app.files.compare(ctx, path);
        }
        app
    }

    /// Puts back what was on the canvas, and keeps it from here on.
    fn restore(&mut self) {
        let (Some(folder), true) = (&self.folder, self.running.is_some()) else {
            return;
        };
        let file = folder.join(session::FILE);
        let found = if self.last_run.at_start {
            // It may be what made it crash: not again.
            Err(None)
        } else {
            Session::load(&file).map_err(Some)
        };
        let kept = match found {
            Ok(kept) => kept,
            Err(why) => {
                if let Some(why) = &why {
                    tracing::warn!("the last session can't be read: {why}");
                }
                match session::put_aside(&file) {
                    Ok(Some(aside)) => {
                        let name = aside.file_name().unwrap_or_default().to_string_lossy();
                        let args = [("name", name.into_owned().into())];
                        self.message = Some(self.i18n.t_args("session-put-aside", &args));
                    }
                    Ok(None) => {}
                    Err(e) => {
                        tracing::warn!("putting the last session aside: {e}");
                        // Never written over.
                        return;
                    }
                }
                None
            }
        };
        if let Some(kept) = kept.clone() {
            self.board = Board::restored(kept.document, kept.shown, kept.is_unsaved);
            self.path = kept.path;
        }
        self.keeper = Keeper::new(Some(file), kept);
    }

    fn session(&self) -> Session {
        Session {
            path: self.path.clone(),
            is_unsaved: self.board.is_unsaved(),
            shown: self.board.shown().0,
            document: self.board.document(),
        }
    }

    /// Whether what's on the canvas is there again after a restart.
    pub fn keeps_session(&self) -> bool {
        self.running.is_some() && self.keeper.is_on()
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
            Command::SwapTool => self.board.swap_tool(),
            Command::Larger | Command::Smaller => {
                let at = canvas::pointer(self, ctx);
                self.board.scale_by_step(command == Command::Larger, at);
            }
            Command::Flip { vertical } => self.board.flip_selection(vertical),
            Command::Invert => self.board.invert_selection(),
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
            Command::Debug => self.debug.open = !self.debug.open,
            Command::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Command::Maximize => {
                let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
            }
            Command::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            Command::Update if self.updates.is_ready() => self.leave(ctx, Leaving::Update),
            Command::Update => {
                let news = self.updates.download(ctx);
                self.hear(ctx, news);
            }
            Command::CheckUpdates => {
                let news = self.updates.check(ctx);
                self.hear(ctx, news);
            }
            Command::CheckAtStart(on) => {
                self.settings.check_updates = on;
                self.updates.look_by_itself(on);
                self.save_settings();
            }
            Command::GoBack => self.leave(ctx, Leaving::GoBack),
            Command::ReleasePage => {
                ctx.open_url(egui::OpenUrl::new_tab(ophanim_core::update::release_page()));
            }
            // One thing at a time, the most recent first.
            Command::Escape => {
                if self.debug.open {
                    self.debug.open = false;
                } else if self.menu.is_some() {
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
        let document = self.board.document();
        self.files.save(ctx, document, path, kind, self.name());
    }

    /// Leaves this drawing, asking first if it has unsaved changes.
    fn leave(&mut self, ctx: &Context, to: Leaving) {
        puck::close(self);
        menu::close(self);
        self.board.cancel();
        // What's on the canvas is there again after a restart: nothing to ask.
        let restarts = matches!(to, Leaving::Quit | Leaving::Update | Leaving::GoBack);
        let is_kept = restarts && self.running.is_some() && {
            let session = self.session();
            self.keeper.finish(session)
        };
        if self.board.is_unsaved() && !is_kept {
            self.asking = Some(to);
        } else {
            self.go(ctx, to);
        }
    }

    fn go(&mut self, ctx: &Context, to: Leaving) {
        match to {
            Leaving::New => self.show(None, Document::default()),
            Leaving::Open(path) => {
                let kind = self.i18n.t("file-kind");
                self.files.open(ctx, path, kind);
            }
            Leaving::Quit => {
                self.quit = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Leaving::Update | Leaving::GoBack => {
                // The new copy opens it itself where the session is kept.
                let open = self.path.clone().filter(|_| !self.keeps_session());
                // It takes the place of this one, which gives it up first.
                self.end_run();
                let started = if to == Leaving::Update {
                    self.updates.install(ctx, open.as_deref())
                } else {
                    self.updates.go_back(open.as_deref())
                };
                match started {
                    Ok(()) if to == Leaving::Update => {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    }
                    Ok(()) => self.hear(ctx, Some(News::HandedOver)),
                    Err(id) => self.hear(ctx, Some(News::TakenBack(id))),
                }
            }
        }
    }

    fn end_run(&mut self) {
        if let Some(running) = self.running.take() {
            running.end();
        }
    }

    /// Does or says what the updater asks for.
    fn hear(&mut self, ctx: &Context, news: Option<News>) {
        match news {
            None => {}
            Some(News::Say(id)) => self.message = Some(self.i18n.t(id)),
            Some(News::HandedOver) => {
                self.quit = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Some(News::TakenBack(id)) => {
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                self.running = self.folder.as_deref().and_then(Running::again);
                self.message = Some(self.i18n.t(id));
            }
        }
    }

    fn save_settings(&self) {
        let Some(file) = &self.settings_file else {
            return;
        };
        if let Err(e) = self.settings.save(file) {
            tracing::warn!("saving the settings: {e}");
        }
    }

    /// Takes files dropped on the window: a drawing is opened, pictures are placed.
    fn take_dropped(&mut self, ctx: &Context) {
        let files: Vec<PathBuf> = ctx.input(|i| {
            let files = i.raw.dropped_files.iter().take(MOST_DROPPED);
            files.map(|f| f.path().to_owned()).collect()
        });
        if files.is_empty() || self.asking.is_some() {
            return;
        }
        if let Some(drawing) = files.iter().find(|f| pictures::is_drawing(f)) {
            self.run(ctx, Command::Open(Some(drawing.clone())));
            return;
        }
        let at = ophanim_win::os::pointer().and_then(|(x, y)| {
            let window = ctx.input(|i| i.viewport().inner_rect)?;
            let at = egui::pos2(x as f32, y as f32) / ctx.pixels_per_point();
            Some(at - window.min.to_vec2())
        });
        self.dropped = (at.or(self.pointer), 0);
        self.pictures.read(files);
    }

    /// Places the pictures that are read, but not in the middle of a stroke.
    fn place_pictures(&mut self, ctx: &Context) {
        if self.board.is_dragging() || self.asking.is_some() {
            return;
        }
        let Some((path, read)) = self.pictures.poll(ctx) else {
            return;
        };
        match read {
            Ok(read) => {
                let (at, placed) = &mut self.dropped;
                let apart = egui::Vec2::splat(DROPPED_APART * *placed as f32);
                let at = at.map(|at| at + apart);
                *placed += 1;
                canvas::place(self, read, at, ctx.pixels_per_point());
            }
            Err(why) => {
                let id = match why {
                    Refused::Unreadable => "picture-unreadable",
                    Refused::Unknown => "picture-unknown",
                    Refused::TooLarge => "picture-too-large",
                    Refused::TooSlow => "picture-too-slow",
                };
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let args = [("name", name.into_owned().into())];
                self.message = Some(self.i18n.t_args(id, &args));
            }
        }
    }

    fn show(&mut self, path: Option<PathBuf>, document: Document) {
        self.editing = None;
        self.board.replace(document);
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
            Done::Opened(path, document) => self.show(Some(path), document),
            Done::Compared(path, versions) => {
                if self.path.as_ref() == Some(&path) {
                    self.board.mark_saved(versions);
                }
                if let Some(to) = after_save {
                    self.leave(ctx, to);
                }
            }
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
    let shift = |k, c| (KeyboardShortcut::new(Modifiers::SHIFT, k), c);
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
        // As with B held on the remote.
        shift(Key::ArrowLeft, Command::PreviousVersion),
        shift(Key::ArrowRight, Command::NextVersion),
        shift(Key::ArrowUp, Command::Larger),
        shift(Key::ArrowDown, Command::Smaller),
        shift(Key::A, Command::PreviousVersion),
        shift(Key::D, Command::NextVersion),
        shift(Key::W, Command::Larger),
        shift(Key::S, Command::Smaller),
        shift(Key::H, Command::Flip { vertical: false }),
        shift(Key::V, Command::Flip { vertical: true }),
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
        // As on the remote: - and + undo and redo, left and right swap the last two tools, up
        // and down change the line's width.
        key(Key::Minus, Command::Undo),
        key(Key::Equals, Command::Redo),
        key(Key::Plus, Command::Redo),
        key(Key::Home, Command::Puck),
        key(Key::A, Command::SwapTool),
        key(Key::D, Command::SwapTool),
        key(Key::W, Command::Thicker),
        key(Key::S, Command::Thinner),
        key(Key::ArrowLeft, Command::SwapTool),
        key(Key::ArrowRight, Command::SwapTool),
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
        key(Key::F12, Command::Debug),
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
            } else {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.leave(ctx, Leaving::Quit);
            }
        }
        if let Some(at) = self.steady_at {
            let left = at.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.steady_at = None;
                if let Some(running) = &mut self.running {
                    running.steady();
                }
            } else {
                ctx.request_repaint_after(left);
            }
        }
        self.keys(ctx);
        self.take_dropped(ctx);
        self.place_pictures(ctx);
        let news = self.updates.poll(ctx);
        self.hear(ctx, news);
        if self.running.is_some() && !self.board.is_dragging() {
            let session = self.session();
            self.keeper.poll(ctx, session);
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
            && (chrome::input(self, ui, window)
                || self.controls
                    && (menu::input(self, ui, window) || puck::input(self, ui, window)));
        let map = canvas::show(self, ui, taken);
        puck::hold(self, &ctx, window);
        if self.controls {
            labels::show(self, &ctx);
            // In full screen there's only the drawing, for the wall.
            if !is_full_screen(&ctx) {
                chrome::show(self, &ctx);
            }
            puck::show(self, ui, window);
            menu::show(self, ui, window);
        }
        sizes::field(self, &ctx, &map, ui.painter());
        labels::message(self, &ctx);
        debug::show(self, &ctx);
        self.ask(&ctx);
        if !std::mem::replace(&mut self.is_up, true) {
            self.updates.confirm();
        }
    }

    fn on_exit(&mut self) {
        if self.running.is_some() {
            // Already kept, unless the window went without being asked to.
            let session = self.session();
            self.keeper.finish(session);
            self.end_run();
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::CANVAS.to_normalized_gamma_f32()
    }
}
