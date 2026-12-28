//! The app: what's open, commands and their keys, and the question before losing changes.

use std::path::PathBuf;
use std::time::Instant;

use egui::{Context, Key, KeyboardShortcut, Modifiers, Pos2, ViewportCommand};
use ophanim_core::board::{Ask, Board, PenMode, Tool, Way};
use ophanim_core::dial::Palette;
use ophanim_core::drawing::{Drawing, Motion, ObjectId, Order};
use ophanim_core::events::Event;
use ophanim_core::eye::{Eyed, Perspective};
use ophanim_core::file::Document;
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::hand::Hand;
use ophanim_core::minimap::Minimap;
use ophanim_core::session::{self, Session};
use ophanim_core::settings::{self, Settings};
use ophanim_core::solid::Shader;
use ophanim_core::start;
use ophanim_core::symbol::Symbol;
use ophanim_core::tipping::Tipping;
use ophanim_core::view::{UNCALIBRATED_MM_PER_PX, View};

use crate::aiming::Aiming;
use crate::calibrate::Calibrating;
use crate::data::{AT_START, LastRun, Running};
use crate::debug::Debug;
use crate::dialog::{self, Buttons};
use crate::exporting::Exporting;
use crate::files::{Done, Files, stem};
use crate::helper::Refused;
use crate::i18n::I18n;
use crate::keeper::Keeper;
use crate::laser::Laser;
use crate::link::Links;
use crate::pad::Pads;
use crate::panels::Panel;
use crate::pictures::Pictures;
use crate::playing::Playing;
use crate::remote::{Asked, Remote};
use crate::screen::{Screen, is_full_screen, is_spread};
use crate::sizes::Editing;
use crate::tray::Tray;
use crate::typing::{Typing, What as TypedWhat};
use crate::updater::{News, Updates};
use crate::wordbox::WordBox;
use crate::{
    aiming, beyond, calibrate, canvas, chrome, cutting, debug, exporting, happening, labels, laser,
    link, minimap, notes,
};
use crate::{
    menu, pad, panels, pictures, plans, playing, puck, real, remote, screen, sizes, theme, tray,
};
use crate::{typing, wordbox};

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
    /// Ask for pictures, plans and 3D files, and place them.
    Import,
    Save,
    SaveAs,
    Undo,
    Redo,
    Tool(Tool),
    /// The pen, making this of a stroke.
    Mode(PenMode),
    /// The tool used before this one, and back.
    SwapTool,
    /// Turns what's held about its upright axis, or else swaps the last two tools.
    Aside {
        left: bool,
    },
    /// Sends the lift of what's selected up or down.
    Lift,
    /// Another shape for a plant or a tree.
    Reroll,
    /// Stand what was read from a 3D file up another way.
    StandUp,
    Delete,
    Duplicate,
    SelectAll,
    Grid,
    /// Snap to nothing, or to everything again.
    Snap,
    SnapGrid,
    SnapObjects,
    /// Show or hide the sizes beside lines and rectangles.
    Sizes,
    /// Show or hide the numbered squares.
    Squares,
    /// Show or hide arrows for the forces.
    Forces,
    /// Show or hide the map of the room.
    Map,
    /// The next of what the pen makes of a stroke.
    NextMode,
    /// The next line style: solid, dashed, dotted, dash and dot.
    NextDash,
    /// Moves the selection to the front or back of the others.
    Order(Order),
    /// Locks the selection, or unlocks it.
    Lock,
    /// Shows the selection faintly, or as it is again.
    Fade,
    /// Stops moving pictures, or lets them move.
    Pause,
    /// What the selection does while the drawing plays.
    Motion(Motion),
    /// The next drag scales the selection, or turns it.
    Handle(Way),
    /// Makes a screen of a rectangle, and gives one its next proportions.
    Screen,
    /// Joins Seraphim with the selected screen or rectangle, or leaves.
    Link,
    /// Puts the selected picture behind everything.
    AsBackground,
    /// Changes what this text says.
    Reword(ObjectId),
    /// Makes one group of the selection, or takes it apart.
    Group,
    /// Removes everything in this version.
    Clear,
    AddVersion,
    NextVersion,
    PreviousVersion,
    /// Open the puck at the pointer, or close it.
    Puck,
    FullScreen,
    /// Fill all displays as if they were one.
    AllDisplays,
    /// Open this panel, or close it.
    Panel(Panel),
    /// Open the box of words, or close it.
    Words,
    /// Play the drawing, or stop and put everything back.
    Play,
    /// Stop playing and keep everything where it is.
    KeepPlay,
    /// Set the real size of the projection.
    Calibrate,
    /// Open or close the list of notes.
    Notes,
    /// Write this note.
    WriteNote(ObjectId),
    /// Show or hide the sheet of A4 and the square.
    Card,
    Units,
    /// Show or hide areas.
    Areas,
    /// Seen from above, as on a floor, or from the front.
    Plan,
    /// How the things in the room look, and the next way round.
    Shader(Shader),
    NextShader,
    /// Things in the room are seen in perspective, or not.
    Perspective,
    /// Turn the view a quarter.
    TurnView,
    /// How lines look drawn by hand, and the next way.
    Hand(Hand),
    NextHand,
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
    /// Make the background of the selected pictures clear.
    RemoveBackground,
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
    Escape,
}

/// What waits for an answer about unsaved changes, or for the save that answer started.
/// How far an arrow moves what's selected, mm: a small step on a wall.
const NUDGE: f64 = 10.0;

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
    /// How far up the view was from the other side: from the front, or from above.
    other_height: Option<f64>,
    /// The room tips over to be seen from there.
    pub tipping: Option<Tipping>,
    pub minimap: Minimap,
    /// Whether the icon that brings the map back is there.
    pub waking: minimap::Waking,
    /// Whether the texts of a drawing that was just opened are still to be measured.
    has_new_texts: bool,
    pub path: Option<PathBuf>,
    /// Whether the puck and labels show.
    pub controls: bool,
    pub puck: puck::Puck,
    /// Whether arrows show the forces.
    pub forces: bool,
    /// Where the menu of an object was opened, while it is.
    pub menu: Option<menu::Open>,
    pub palette: Palette,
    /// A size being typed.
    pub editing: Option<Editing>,
    /// Where the window's content is, as of the last frame.
    pub window: egui::Rect,
    pub message: Option<String>,
    /// Where the pointer last was, to pan by how far it moves.
    pub pointer: Option<egui::Pos2>,
    /// The view is being moved by hand, with Ctrl and the middle button.
    pub panning: bool,
    /// Where and when the middle button was pressed on the canvas.
    middle: Option<(Pos2, Instant)>,
    /// The middle button was clicked there, which opens a menu.
    clicked_middle: Option<Pos2>,
    files: Files,
    /// The question about unsaved changes is open.
    asking: Option<Leaving>,
    /// What to do once nothing is being written, and what was drawn when it was asked for.
    leaving_later: Option<(Leaving, Document)>,
    /// What to do once the save under way is done.
    after_save: Option<Leaving>,
    /// Closing was agreed to: don't ask again.
    quit: bool,
    title: String,
    pub pictures: Pictures,
    pub plans: plans::Plans,
    /// Where files were last dropped, and how many of them were placed since.
    dropped: (Option<Pos2>, usize),
    pub debug: Debug,
    pub updates: Updates,
    pub screen: Screen,
    pub remote: Remote,
    pub pads: Pads,
    /// What the remote and the gamepads asked for since the last frame.
    pub asked: Vec<Asked>,
    pub laser: Laser,
    /// What words made happen, while it does.
    pub events: Vec<Event>,
    pub heard: crate::happening::Heard,
    pub burning: Option<crate::burning::Burning>,
    pub sweeping: Option<crate::sweeping::Sweeping>,
    pub usage: crate::labels::Usage,
    /// While the drawing plays.
    pub playing: Option<Playing>,
    /// Who fades in again after playing, and since when.
    pub returning: Option<(ObjectId, f64)>,
    /// Since when the people yawn, once it's opened.
    pub yawn: canvas::Yawn,
    pub scene: canvas::Scene,
    pub sprays: canvas::Sprays,
    pub lit: crate::lit::Lit,
    /// What's drawn, in perspective.
    pub eyed: Eyed,
    /// Down to where the lines at the top in the middle go, points.
    pub top: f32,
    /// The size of the projection is being set.
    pub calibrating: Option<Calibrating>,
    /// Where the remote points is being set.
    pub aiming: Option<Aiming>,
    /// The sheet of A4 and the square show.
    pub card: bool,
    pub real: real::Real,
    pub notes: notes::Notes,
    pub cutting: cutting::Cutting,
    pub panel: Option<Panel>,
    /// What the settings were, while they're open.
    pub before: Option<panels::Before>,
    pub typing: Option<Typing>,
    pub words: Option<WordBox>,
    /// The words used last, the last one first.
    pub recent_words: Vec<String>,
    pub tray: Tray,
    pub links: Links,
    pub exporting: Exporting,
    pub settings: Settings,
    /// As they were when they were read or written last.
    settings_were: Settings,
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
    pub fn new(ctx: &Context, mut start: Start) -> Self {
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
            view: View::new(UNCALIBRATED_MM_PER_PX),
            other_height: None,
            tipping: None,
            minimap: Minimap::default(),
            waking: minimap::Waking::default(),
            has_new_texts: true,
            path: None,
            controls: true,
            forces: false,
            puck: puck::Puck::parked(settings.puck),
            menu: None,
            palette: settings.palette.clone(),
            editing: None,
            window: ctx.content_rect(),
            message: None,
            pointer: None,
            panning: false,
            middle: None,
            clicked_middle: None,
            files: Files::default(),
            asking: None,
            after_save: None,
            leaving_later: None,
            quit: false,
            title: String::new(),
            pictures: Pictures::default(),
            plans: plans::Plans::default(),
            dropped: (None, 0),
            debug: Debug::default(),
            updates: Updates::new(settings.check_updates),
            screen: Screen::default(),
            remote: Remote::new(ctx),
            pads: Pads::new(ctx),
            asked: Vec::new(),
            laser: Laser::default(),
            events: Vec::new(),
            heard: crate::happening::Heard::default(),
            burning: None,
            sweeping: None,
            usage: crate::labels::Usage::default(),
            playing: None,
            returning: None,
            yawn: canvas::Yawn::default(),
            scene: canvas::Scene::default(),
            sprays: canvas::Sprays::default(),
            lit: crate::lit::Lit::default(),
            eyed: Eyed::default(),
            top: 0.0,
            calibrating: None,
            aiming: None,
            card: false,
            real: real::Real::default(),
            notes: notes::Notes::default(),
            cutting: cutting::Cutting::default(),
            panel: None,
            before: None,
            typing: None,
            words: None,
            recent_words: Vec::new(),
            tray: Tray::default(),
            links: Links::new(start.folder.clone()),
            exporting: Exporting::default(),
            settings_were: settings.clone(),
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
        app.board.replace(start::scene());
        app.restore();
        app.board.unit = app.settings.unit;
        app.board.grid_mm = app.settings.grid;
        if let Some(style) = app.settings.style {
            app.board.style = style;
        }
        // Only where it can be noted that it was seen.
        if !app.settings.guide_seen && app.settings_file.is_some() {
            app.panel = Some(Panel::Settings);
        }
        if let Some(plan) = start.open.take_if(|f| pictures::is_plan(f)) {
            plans::start(&mut app, plan);
        } else if start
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

    /// Ophanim's data folder.
    pub fn folder(&self) -> Option<PathBuf> {
        self.folder.clone()
    }

    /// The drawing at its real size, from the floor's left end.
    pub fn fresh_view(&self) -> View {
        let mut view = View::new(self.screen.mm_per_px());
        view.raise(self.edges()[0]);
        view
    }

    /// How far the floor is above the window's bottom edge, and the ceiling below its top
    /// edge, millimetres on the wall. Seen from above there's neither.
    pub fn edges(&self) -> [f64; 2] {
        if self.board.is_plan() {
            return [0.0; 2];
        }
        // In a window that's too low for them, as far as it goes.
        let high = f64::from(self.screen.canvas()[1]) * self.screen.mm_per_px();
        let floor = self.settings.floor.min(high);
        [floor, self.settings.ceiling.min(high - floor)]
    }

    /// From the front to above and back, where the same things are in sight: up and down are
    /// other ways in the room then.
    fn look_from_elsewhere(&mut self, ctx: &Context) {
        /// How much is left before the first of them, of the window's height.
        const BEFORE: f64 = 0.1;
        self.board.set_plan(!self.board.is_plan());
        let now = self.view.origin.y;
        let kept = self.other_height.replace(now);
        self.view.origin.y = kept.unwrap_or(now);
        let sight = canvas::sight(self, ctx);
        let objects = self.board.drawing().objects().iter();
        let bounds: Vec<_> = objects.map(|o| o.shape.bounds()).collect();
        let is_first = kept.is_none() && self.board.is_plan();
        let is_in_sight = |b: &Bounds| b.meets(&sight, 0.0);
        if !is_first && bounds.iter().any(is_in_sight) {
            return;
        }
        let aside = |b: &Bounds| b.min.x <= sight.max.x && b.max.x >= sight.min.x;
        let near = bounds.into_iter().filter(aside).reduce(Bounds::union);
        let Some(near) = near else {
            return;
        };
        self.view.origin.y += if is_first && near.height() < sight.height() {
            // All of it, in the middle.
            near.center().y - sight.center().y
        } else {
            near.min.y - sight.height() * BEFORE - sight.min.y
        };
    }

    /// Has the room tip over until it's seen from the other side, or be there at once if
    /// nothing is to move.
    fn tip(&mut self, ctx: &Context) {
        self.end_tipping();
        menu::close(self);
        if self.before.is_some() {
            // What the settings go back to is the view from here.
            panels::close(self);
            panels::revert(self);
        }
        let (from, was_plan) = (self.view, self.board.is_plan());
        self.look_from_elsewhere(ctx);
        self.view.raise(self.edges()[0]);
        if !self.settings.calm {
            self.tipping = Some(Tipping::new(from, self.view, !was_plan));
            // Until it's halfway.
            self.board.set_plan(was_plan);
            self.view = from;
        }
    }

    /// Lets the room tip on. A click has it be there at once.
    fn go_on_tipping(&mut self, ctx: &Context) {
        let Some(tipping) = &mut self.tipping else {
            return;
        };
        let (dt, is_pressed) = ctx.input(|i| (i.stable_dt, i.pointer.any_pressed()));
        tipping.advance(dt.into());
        let tipping = *tipping;
        if tipping.is_over() || is_pressed {
            self.end_tipping();
            return;
        }
        if tipping.is_plan() != self.board.is_plan() {
            self.board.set_plan(tipping.is_plan());
        }
        self.view = tipping.view();
        ctx.request_repaint();
    }

    pub fn end_tipping(&mut self) {
        if let Some(tipping) = self.tipping.take() {
            if tipping.goes_to_plan() != self.board.is_plan() {
                self.board.set_plan(tipping.goes_to_plan());
            }
            self.view = tipping.to();
        }
    }

    /// Shows the drawing at one to `scale`, about the middle.
    pub fn set_scale(&mut self, ctx: &Context, scale: f64) {
        let middle = canvas::pixel(self, ctx, self.window.center());
        self.view.set_scale_at(middle, scale);
    }

    /// Where the pointer is in the drawing, or else the middle of what shows.
    pub fn drawing_pointer(&self, ctx: &Context) -> Pt {
        let at = self.pointer.filter(|p| self.window.contains(*p));
        let at = at.unwrap_or(self.window.center());
        self.view.to_world(canvas::pixel(self, ctx, at))
    }

    /// The drawing, as it's now while it plays.
    pub fn shown_drawing(&self) -> &Drawing {
        let playing = self.playing.as_ref().map(Playing::drawing);
        playing.unwrap_or(self.board.drawing())
    }

    /// Something has all of the window, or waits for an answer: no other command counts.
    pub fn is_busy(&self) -> bool {
        self.asking.is_some()
            || self.calibrating.is_some()
            || self.aiming.is_some()
            || self.links.is_asking()
            || self.plans.is_open()
            || self.typing.is_some()
    }

    /// Whether a question waits that nothing else may be over.
    pub fn is_asked(&self) -> bool {
        self.asking.is_some() || self.links.is_asking()
    }

    /// Whether what's on the canvas is there again after a restart.
    pub fn keeps_session(&self) -> bool {
        self.running.is_some() && self.keeper.is_on()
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
            Command::Delete | Command::Flip { .. } => (false, self.board.has_free_selected()),
            Command::Handle(way) => (
                self.board.handling() == Some(*way),
                self.board.can_handle(*way),
            ),
            Command::Motion(motion) => {
                let now = self.board.motions().map(|(now, _)| now);
                let same = std::mem::discriminant::<Motion>;
                (now.is_some_and(|now| same(&now) == same(motion)), true)
            }
            Command::Duplicate => (false, !self.board.selection().is_empty()),
            Command::Group => {
                let is_group = self.board.is_group_selected();
                (is_group, self.board.selection().len() > 1)
            }
            Command::Order(order) => (false, self.board.can_order(*order)),
            Command::Grid => (self.board.grid, true),
            Command::Snap => (self.board.snaps(), true),
            Command::SnapGrid => (self.board.snap_grid, self.board.grid),
            Command::SnapObjects => (self.board.snap_objects, true),
            Command::Sizes => (self.board.sizes, true),
            Command::Squares => (self.board.squares, true),
            Command::Forces => (self.forces, true),
            Command::Map => (self.settings.map, true),
            Command::NextMode => (self.board.tool() == Tool::Pen, true),
            Command::Mode(mode) => {
                let is_on = self.board.tool() == Tool::Pen && self.board.mode == *mode;
                (is_on, true)
            }
            Command::NextVersion | Command::PreviousVersion => (false, self.board.shown().1 > 1),
            Command::Card => (self.card, true),
            Command::Notes => (self.notes.is_open, true),
            Command::Hand(hand) => (self.board.hand() == *hand, true),
            Command::NextDash => (!self.board.dash().is_solid(), true),
            Command::NextHand => (!self.board.hand().is_clean(), true),
            Command::Areas => (self.board.areas, true),
            Command::Plan => (self.board.is_plan(), true),
            Command::Shader(shader) => (self.board.shader == *shader, self.lit.is_able()),
            Command::NextShader => (self.board.shader != Shader::Line, self.lit.is_able()),
            Command::Perspective => (
                self.settings.perspective != Perspective::Off,
                !self.board.is_plan(),
            ),
            Command::TurnView => (self.view.quarters() != 0, true),
            Command::Lock => (self.board.all_selected(|o| o.traits.locked), true),
            Command::Fade => (self.board.all_selected(|o| o.traits.faded), true),
            Command::Play => (self.playing.is_some(), true),
            Command::Panel(panel) => (self.panel == Some(*panel), true),
            _ => (false, true),
        }
    }

    pub fn run(&mut self, ctx: &Context, command: Command) {
        if self.playing.is_some() && !plays_on(&command) {
            // Anything else is about the drawing as it was.
            self.playing = None;
        }
        match command {
            Command::New => self.leave(ctx, Leaving::New),
            Command::Open(path) => self.leave(ctx, Leaving::Open(path)),
            Command::Import => {
                let kind = self.i18n.t("import-kind");
                self.files.import(ctx, kind);
            }
            Command::Save => self.save(ctx, self.path.clone()),
            Command::SaveAs => self.save(ctx, None),
            Command::Undo => self.board.undo(),
            Command::Redo => self.board.redo(),
            Command::Tool(tool) => self.board.set_tool(tool),
            Command::Mode(mode) => self.board.take_pen(mode),
            Command::SwapTool => self.board.swap_tool(),
            Command::Aside { left } => {
                let at = canvas::pointer(self, ctx).filter(|_| self.board.holds_model());
                if let Some(at) = at {
                    self.board
                        .turn_held(if left { -canvas::TURN } else { canvas::TURN }, at);
                } else if !self.board.is_dragging() {
                    self.board.swap_tool();
                }
            }
            Command::Lift => self.board.lift_selection(),
            Command::Reroll => self.board.reroll_selection(),
            Command::StandUp => self.board.stand_selection_up(),
            Command::Larger | Command::Smaller => {
                let at = canvas::pointer(self, ctx);
                self.board.scale_by_step(command == Command::Larger, at);
            }
            Command::Handle(way) => self.board.handle(way),
            Command::Flip { vertical } => self.board.flip_selection(vertical),
            Command::RemoveBackground => cutting::start(self),
            Command::Delete => self.board.delete_selection(),
            Command::Duplicate => {
                let by = self.view.to_mm(DUPLICATE_PX);
                self.board.duplicate_selection(pt(by, by));
            }
            Command::SelectAll => self.board.select_all(),
            Command::Grid => self.board.grid = !self.board.grid,
            Command::Snap => self.board.toggle_snap(),
            Command::SnapGrid => self.board.snap_grid = !self.board.snap_grid,
            Command::SnapObjects => self.board.snap_objects = !self.board.snap_objects,
            Command::Sizes => self.board.sizes = !self.board.sizes,
            Command::Squares => self.board.squares = !self.board.squares,
            Command::Forces => self.forces = !self.forces,
            Command::Map => self.settings.map = !self.settings.map,
            Command::NextMode => {
                let mode = self.board.mode;
                // With another tool in hand it only takes the pen.
                let is_pen = self.board.tool() == Tool::Pen;
                self.board.take_pen(if is_pen { mode.next() } else { mode });
            }
            Command::NextDash => self.board.next_dash(),
            Command::Order(order) => self.board.order(order),
            Command::Lock => self.board.lock_selection(),
            Command::Fade => self.board.fade_selection(),
            Command::Pause => self.board.pause_selection(),
            Command::Motion(motion) => {
                // Where the menu was opened, which is where it was held.
                let at = self.menu.map(|m| canvas::pixel(self, ctx, m.at));
                self.board
                    .set_motion(motion, at.map(|p| self.view.to_world(p)));
            }
            Command::Screen => self.board.screen_selection(),
            Command::Link => link::toggle(self, ctx),
            Command::AsBackground => {
                self.board.use_as_background();
                self.panel = Some(Panel::Background);
            }
            Command::Reword(id) => typing::start(self, TypedWhat::Reword(id)),
            Command::Group => self.board.group_selection(),
            Command::Clear => self.board.clear(),
            Command::AddVersion => self.board.add_version(),
            Command::NextVersion => self.board.cycle_version(true),
            Command::PreviousVersion => self.board.cycle_version(false),
            Command::Puck => puck::toggle(self, self.window),
            Command::FullScreen if is_spread(ctx) => screen::toggle_spread(&self.screen, ctx),
            Command::AllDisplays => screen::toggle_spread(&self.screen, ctx),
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
            Command::ResetView => {
                self.end_tipping();
                self.view = self.fresh_view();
                self.other_height = None;
            }
            Command::Panel(panel) => {
                let was = self.panel;
                panels::close(self);
                self.tray.is_top = None;
                self.panel = (was != Some(panel)).then_some(panel);
            }
            Command::Words => wordbox::toggle(self, ctx),
            Command::Play => playing::toggle(self, ctx),
            Command::KeepPlay => playing::keep(self),
            Command::Calibrate => calibrate::start(self, ctx),
            Command::Card => self.card = !self.card,
            Command::Notes => self.notes.is_open = !self.notes.is_open,
            Command::WriteNote(id) => notes::write(self, ctx, id),
            Command::Units => self.board.unit = self.board.unit.next(),
            Command::Areas => self.board.areas = !self.board.areas,
            Command::Plan => self.tip(ctx),
            Command::Shader(shader) => self.board.shader = shader,
            Command::Perspective => {
                self.settings.perspective = self.settings.perspective.toggled();
                self.save_settings();
            }
            Command::NextShader => self.board.shader = self.board.shader.next(),
            Command::TurnView => {
                self.end_tipping();
                let middle = canvas::pixel(self, ctx, self.window.center());
                self.view.turn_at(middle);
            }
            Command::Hand(hand) => self.board.set_hand(hand),
            Command::NextHand => self.board.next_hand(),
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
            // One thing at a time, the most recent first.
            Command::Escape => {
                if self.calibrating.is_some() {
                    calibrate::close(self, ctx);
                } else if self.aiming.is_some() {
                    aiming::close(self, ctx);
                } else if self.debug.open {
                    self.debug.open = false;
                } else if self.panel.is_some() {
                    panels::close(self);
                } else if self.card {
                    self.card = false;
                } else if self.playing.is_some() {
                    self.playing = None;
                } else if happening::put_out(self) {
                    // The pointer is an extinguisher no more.
                } else if self.menu.is_some() {
                    menu::close(self);
                } else if self.puck.is_open() {
                    puck::close(self);
                } else if self.board.is_dragging() || self.board.handling().is_some() {
                    self.board.cancel();
                } else if !self.board.selection().is_empty() {
                    self.board.deselect();
                } else if is_spread(ctx) {
                    screen::toggle_spread(&self.screen, ctx);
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
        self.playing = None;
        self.save_settings();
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

    /// Whether a file is being written that ending now would lose.
    fn is_writing(&self) -> bool {
        self.exporting.is_writing()
    }

    /// Something wasn't written: says so, and stays open if it was about to close.
    pub fn failed_writing(&mut self, id: &str) {
        self.leaving_later = None;
        self.message = Some(self.i18n.t(id));
    }

    fn go(&mut self, ctx: &Context, to: Leaving) {
        let ends = matches!(to, Leaving::Quit | Leaving::Update | Leaving::GoBack);
        if ends && self.is_writing() {
            self.message = Some(self.i18n.t("leaving-later"));
            self.leaving_later = Some((to, self.board.document()));
            return;
        }
        match to {
            Leaving::New => self.show(None, start::scene()),
            Leaving::Open(path) => {
                let kinds = ["file-kind", "plan-kind"].map(|id| self.i18n.t(id));
                self.files.open(ctx, path, kinds);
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

    /// Keeps the settings, with what's in hand now.
    pub fn save_settings(&mut self) {
        self.settings.unit = self.board.unit;
        self.settings.style = Some(self.board.style);
        self.settings.palette = self.palette.clone();
        self.settings.puck = self.puck.place();
        let Some(file) = &self.settings_file else {
            return;
        };
        if let Err(e) = self.settings.save_since(&mut self.settings_were, file) {
            tracing::warn!("saving the settings: {e}");
        }
    }

    /// Takes files dropped on the window.
    fn take_dropped(&mut self, ctx: &Context) {
        let files: Vec<PathBuf> = ctx.input(|i| {
            let files = i.raw.dropped_files.iter().take(MOST_DROPPED);
            files.map(|f| f.path().to_owned()).collect()
        });
        if files.is_empty() || self.asking.is_some() {
            return;
        }
        let at = ophanim_win::os::pointer().and_then(|(x, y)| {
            let window = ctx.input(|i| i.viewport().inner_rect)?;
            let at = egui::pos2(x as f32, y as f32) / ctx.pixels_per_point();
            Some(at - window.min.to_vec2())
        });
        self.take_files(ctx, files, at.or(self.pointer));
    }

    /// A drawing is opened; pictures, plans and 3D files are placed there, or in the middle.
    fn take_files(&mut self, ctx: &Context, files: Vec<PathBuf>, at: Option<egui::Pos2>) {
        if let Some(drawing) = files.iter().find(|f| pictures::is_drawing(f)) {
            self.run(ctx, Command::Open(Some(drawing.clone())));
            return;
        }
        self.dropped = (at, 0);
        let (plans, pictures): (Vec<_>, Vec<_>) =
            files.into_iter().partition(|f| pictures::is_plan(f));
        self.pictures.read(pictures);
        for plan in plans {
            plans::start(self, plan);
        }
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
                let Some(read) = tray::take_picture(self, ctx, &path, read) else {
                    return;
                };
                let (at, placed) = &mut self.dropped;
                let apart = egui::Vec2::splat(DROPPED_APART * *placed as f32);
                let at = at.map(|at| at + apart);
                *placed += 1;
                self.playing = None;
                canvas::place(self, read, at, ctx.pixels_per_point());
            }
            Err(why) => {
                tray::forget(self, &path);
                self.say_refused(&path, why);
            }
        }
    }

    /// Says why a picture or a plan isn't there.
    pub fn say_refused(&mut self, path: &std::path::Path, why: Refused) {
        let id = match why {
            Refused::Unreadable => "picture-unreadable",
            Refused::Unknown => "picture-unknown",
            Refused::TooLarge => "picture-too-large",
            Refused::TooSlow => "picture-too-slow",
            Refused::Elsewhere => "video-elsewhere",
            Refused::NoForm => "form-unreadable",
            Refused::Locked => "plan-locked",
            // Only said of what's placed already.
            Refused::Busy | Refused::NotStill => "background-failed",
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let args = [("name", name.into_owned().into())];
        self.message = Some(self.i18n.t_args(id, &args));
    }

    /// Whether the keys, the remote and the gamepad are the figure's: while the drawing plays,
    /// and nothing over it waits for an answer.
    pub fn is_walking(&self) -> bool {
        self.playing.is_some()
            && self.words.is_none()
            && self.asking.is_none()
            && !self.plans.is_open()
    }

    /// Whether something that floats is over the drawing where a button was just pressed.
    fn is_under_panel(&self, ctx: &Context) -> bool {
        let at = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::PointerButton {
                    pos, pressed: true, ..
                } => Some(*pos),
                _ => None,
            })
        });
        let layer = at.and_then(|at| ctx.layer_id_at(at));
        layer.is_some_and(|l| l.order > egui::Order::Background)
    }

    fn show(&mut self, path: Option<PathBuf>, document: Document) {
        self.editing = None;
        self.playing = None;
        self.typing = None;
        menu::close(self);
        // They were about the drawing before.
        panels::revert(self);
        self.tipping = None;
        self.board.replace(document);
        self.view = self.fresh_view();
        self.other_height = None;
        self.has_new_texts = true;
        self.events.clear();
        self.burning = None;
        self.sweeping = None;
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
            Done::Import(files) => self.take_files(ctx, files, None),
            // It goes behind what's drawn.
            Done::Plan(path) => plans::start(self, path),
            Done::Compared(path, document) => {
                if self.path.as_ref() == Some(&path) {
                    self.board.mark_saved(document);
                    // As the board's were.
                    self.has_new_texts = true;
                }
                if let Some(to) = after_save {
                    self.leave(ctx, to);
                }
            }
            Done::Saved(path, document) => {
                self.board.mark_saved(document);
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

    pub fn open_message(
        &self,
        path: &std::path::Path,
        e: &ophanim_core::file::OpenError,
    ) -> String {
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
        let t = |id| self.i18n.t(id);
        let name = [("name", self.name().into())];
        let title = self.i18n.t_args("unsaved-question", &name);
        let frame = dialog::frame(&ctx.global_style());
        let id = egui::Id::unique("unsaved");
        let area = egui::Modal::default_area(id);
        let area = area.anchor(egui::Align2::CENTER_CENTER, dialog::moved(ctx, id));
        let modal = egui::Modal::new(id).area(area).frame(frame);
        let modal = modal.show(ctx, |ui| {
            dialog::inside(ui, &title, dialog::SMALL, |_| {
                Buttons::new(t("close"), Answer::Cancel)
                    .main(t("save"), Answer::Save, true)
                    .then(t("dont-save"), Answer::Discard)
                    .then(t("cancel"), Answer::Cancel)
            })
        });
        dialog::follow(ctx, id, &modal.response);
        let leaves = modal.should_close().then_some(Answer::Cancel);
        let answer = modal.inner.or(leaves);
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

    /// What shows over everything, and what the remote and the gamepads asked for.
    fn after(&mut self, ctx: &Context) {
        labels::message(self, ctx);
        debug::show(self, ctx);
        self.ask(ctx);
        remote::act(self, ctx);
        laser::show(self, ctx);
        remote::pointer(self, ctx);
        pad::pointer(self, ctx);
        if !std::mem::replace(&mut self.is_up, true) {
            self.updates.confirm();
        }
    }

    /// Follows the middle button, to tell a click from a drag or a hold.
    pub fn middle_button(&mut self, at: Pos2, pressed: bool, is_on: bool) {
        if pressed {
            self.middle = is_on.then(|| (at, Instant::now()));
        } else if let Some((from, since)) = self.middle.take()
            && from.distance(at) <= puck::HOLD_STILL
            && since.elapsed() < puck::HOLD
        {
            self.clicked_middle = Some(at);
        }
    }

    /// Moves what's selected a step `way`, as seen; gives whether anything was.
    pub fn nudge(&mut self, way: Pt) -> bool {
        self.board.nudge(self.view.way(way) * NUDGE)
    }

    /// The arrow keys, while something's selected for them to move.
    fn nudge_keys(&mut self, ctx: &Context) {
        if self.playing.is_some() || self.is_busy() || ctx.input(|i| i.modifiers.any()) {
            return;
        }
        for (key, way) in [
            (Key::ArrowLeft, pt(-1.0, 0.0)),
            (Key::ArrowRight, pt(1.0, 0.0)),
            (Key::ArrowUp, pt(0.0, -1.0)),
            (Key::ArrowDown, pt(0.0, 1.0)),
        ] {
            let is_pressed = ctx.input(|i| i.key_pressed(key));
            if is_pressed && self.nudge(way) {
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            }
        }
    }

    fn keys(&mut self, ctx: &Context) {
        // A field gives its focus back on Esc, before that gets to the box it's in.
        let has_box = self.asking.is_some()
            || self.typing.is_some()
            || self.words.is_some()
            || self.links.is_asking()
            || self.plans.is_open();
        if has_box || ctx.egui_wants_keyboard_input() || self.notes.is_writing {
            return;
        }
        if self.board.typed().is_some() {
            type_size(&mut self.board, ctx);
            return;
        }
        self.nudge_keys(ctx);
        for (shortcut, command) in shortcuts() {
            // Those are the figure's while it's played.
            let is_free = self.playing.is_none() || plays_on(&command);
            // Only the way out.
            let is_free = is_free && (!self.is_busy() || command == Command::Escape);
            if !is_free {
                continue;
            }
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

/// Whether the drawing goes on playing after this.
fn plays_on(command: &Command) -> bool {
    matches!(
        command,
        Command::Play
            | Command::KeepPlay
            | Command::Escape
            | Command::Words
            | Command::FullScreen
            | Command::AllDisplays
            | Command::Controls
            | Command::Map
            | Command::Forces
            | Command::Debug
            | Command::Minimize
            | Command::Maximize
            // It asks first, and stops it then.
            | Command::Quit
    )
}

/// While a line or rectangle is drawn, keys type its size; Esc drops it.
fn type_size(board: &mut Board, ctx: &Context) {
    for e in ctx.input(|i| i.events.clone()) {
        match e {
            egui::Event::Text(text) => {
                let fits = |c: &char| c.is_ascii_digit() || " .,x*@cmintf'\"/-".contains(*c);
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
        ctrl_shift(Key::OpenBracket, Command::Order(Order::Back)),
        ctrl_shift(Key::OpenCurlyBracket, Command::Order(Order::Back)),
        ctrl_shift(Key::CloseBracket, Command::Order(Order::Front)),
        ctrl_shift(Key::CloseCurlyBracket, Command::Order(Order::Front)),
        ctrl_shift(Key::P, Command::Words),
        ctrl(Key::K, Command::Calibrate),
        ctrl(Key::E, Command::Panel(Panel::Export)),
        ctrl(Key::Comma, Command::Panel(Panel::Settings)),
        shift(Key::E, Command::Tool(Tool::EraseAll)),
        shift(Key::F5, Command::KeepPlay),
        shift(Key::F11, Command::AllDisplays),
        shift(Key::M, Command::Areas),
        shift(Key::Q, Command::Map),
        shift(Key::G, Command::Plan),
        shift(Key::R, Command::NextShader),
        shift(Key::P, Command::Perspective),
        shift(Key::N, Command::Forces),
        shift(Key::T, Command::TurnView),
        shift(Key::L, Command::Lock),
        shift(Key::F, Command::Fade),
        shift(Key::B, Command::NextHand),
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
        ctrl(Key::Enter, Command::FullScreen),
        ctrl(Key::D, Command::Duplicate),
        ctrl(Key::G, Command::Group),
        ctrl(Key::Num0, Command::ResetView),
        ctrl(Key::CloseBracket, Command::Order(Order::Forward)),
        ctrl(Key::OpenBracket, Command::Order(Order::Backward)),
        key(Key::CloseBracket, Command::Thicker),
        key(Key::OpenBracket, Command::Thinner),
        key(Key::V, Command::Tool(Tool::Select)),
        key(Key::J, Command::Tool(Tool::Lasso)),
        key(Key::P, Command::Tool(Tool::Pen)),
        key(Key::L, Command::Tool(Tool::Line)),
        key(Key::R, Command::Tool(Tool::Rect)),
        key(Key::F, Command::Tool(Tool::Symbol(Symbol::Person))),
        key(Key::T, Command::Tool(Tool::Symbol(Symbol::Sitting))),
        // As on the remote: - and + undo and redo, left and right swap the last two tools or
        // turn what's held, up and down change the line's width.
        key(Key::Minus, Command::Undo),
        key(Key::Equals, Command::Redo),
        key(Key::Plus, Command::Redo),
        key(Key::Home, Command::Puck),
        key(Key::A, Command::Aside { left: true }),
        key(Key::D, Command::Aside { left: false }),
        key(Key::W, Command::Thicker),
        key(Key::S, Command::Thinner),
        key(Key::ArrowLeft, Command::Aside { left: true }),
        key(Key::ArrowRight, Command::Aside { left: false }),
        key(Key::ArrowUp, Command::Thicker),
        key(Key::ArrowDown, Command::Thinner),
        key(Key::E, Command::Tool(Tool::Eraser)),
        key(Key::G, Command::Grid),
        key(Key::M, Command::Sizes),
        key(Key::Q, Command::Squares),
        key(Key::X, Command::NextMode),
        key(Key::B, Command::NextDash),
        key(Key::C, Command::AddVersion),
        key(Key::N, Command::Snap),
        key(Key::H, Command::Controls),
        key(Key::I, Command::Tool(Tool::Text)),
        key(Key::Y, Command::Tool(Tool::Measure)),
        key(Key::O, Command::Panel(Panel::Tray)),
        key(Key::K, Command::Card),
        key(Key::U, Command::Units),
        key(Key::F1, Command::Panel(Panel::Keys)),
        key(Key::F5, Command::Play),
        key(Key::F11, Command::FullScreen),
        key(Key::F12, Command::Debug),
        key(Key::Delete, Command::Delete),
        key(Key::Backspace, Command::Delete),
        key(Key::Escape, Command::Escape),
    ]
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        pad::feed(self, ctx, raw);
        remote::feed(self, ctx, raw);
    }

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
        if !self.is_writing()
            && let Some((to, was)) = self.leaving_later.take()
        {
            // Asked already, but not about what was drawn since.
            if was == self.board.document() {
                self.go(ctx, to);
            } else {
                self.leave(ctx, to);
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
        tray::poll(self, ctx);
        exporting::poll(self, ctx);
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
        ui.input(|i| self.waking.follow(&i.events, i.time));
        self.screen.follow(&ctx, window, &self.settings);
        self.view.set_mm_per_px(self.screen.mm_per_px());
        self.view.raise(self.edges()[0]);
        // A click that ends it does nothing else.
        let is_tipping = self.tipping.is_some();
        self.go_on_tipping(&ctx);
        self.board.ceiling = canvas::ceiling_at(self, &ctx);
        aiming::input(self, &ctx);
        if self.calibrating.is_some() || self.aiming.is_some() {
            calibrate::show(self, ui, window);
            aiming::show(self, ui, window);
            aiming::guide(self, &ctx);
            self.after(&ctx);
            return;
        }
        if std::mem::take(&mut self.has_new_texts) {
            self.board.fit_texts(|text| canvas::text_ratio(&ctx, text));
        }
        self.board.size_notes(self.view.scale());
        self.top = labels::TOP;
        happening::advance(self, &ctx);
        playing::advance(self, &ctx);
        // The puck and a menu are about a drawing that stands still.
        let has_controls = self.controls && self.playing.is_none();
        self.puck.below = minimap::bottom(self, &ctx, window);
        self.puck.grown = (self.settings.ui_scale / 100.0 - 1.0) as f32;
        self.puck.covered = notes::covers(self, &ctx, window);
        let taken = self.asking.is_some()
            || is_tipping
            || self.words.is_some()
            || self.typing.is_some()
            || self.links.is_asking()
            || self.plans.is_open()
            || chrome::input(self, ui, window)
            || self.puck.is_idle()
                && (self.is_under_panel(&ctx) || notes::has_pointer(self, &ctx, window))
            || has_controls && (menu::input(self, ui, window) || puck::input(self, ui, window))
            || minimap::input(self, ui, window)
            || real::input(self, ui, window);
        let map = canvas::show(self, ui, taken);
        match self.board.take_ask() {
            Some(Ask::Text { at, is_3d }) => {
                typing::start(self, TypedWhat::Text { at, is_3d });
            }
            Some(Ask::Note(id)) => notes::write(self, &ctx, id),
            Some(Ask::Menu) => {
                self.controls = true;
                menu::open(self);
            }
            Some(Ask::Known { picture, drawn }) => {
                typing::start(self, TypedWhat::Known { picture, drawn });
            }
            None => {}
        }
        puck::hold(self, &ctx, window);
        if let Some(at) = self.clicked_middle.take() {
            puck::middle_click(self, &ctx, window, at);
        }
        happening::show(self, ui, window, &map);
        real::show(self, ui, window);
        real::exit(self, &ctx);
        minimap::show(self, ui, window);
        if has_controls {
            beyond::show(self, &ctx, window);
            labels::show(self, &ctx);
            // In full screen there's only the drawing, for the wall.
            if !is_full_screen(&ctx) {
                chrome::show(self, &ctx);
            }
            puck::show(self, ui, window);
            menu::show(self, ui, window);
        }
        sizes::field(self, &ctx, &map, ui.painter());
        labels::playing(self, &ctx);
        notes::show(self, &ctx, window);
        panels::show(self, &ctx);
        typing::show(self, &ctx);
        plans::show(self, &ctx);
        cutting::poll(self, &ctx);
        link::show(self, &ctx);
        wordbox::show(self, &ctx);
        self.after(&ctx);
    }

    fn on_exit(&mut self) {
        panels::revert(self);
        self.end_tipping();
        self.save_settings();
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
