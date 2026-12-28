//! The Wii Remote: a thread finds, connects and reads it, and here what it says becomes
//! pointer events like the mouse's, and commands.
//!
//! The remote doesn't move Windows' pointer: Ophanim draws its own.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::time::{Duration, Instant};

use egui::{
    Context, CursorIcon, Event, Id, Key, LayerId, Modifiers, PointerButton, Pos2, RawInput,
};
use egui::{Stroke, vec2};
use ophanim_core::aim::{self, Bar, Smooth, Steadiness};
use ophanim_core::eye::Held;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::play::Controls;
use ophanim_core::remote::{
    self as wire, Act, Button, Buttons, Gestures, Input, Report, recording,
};
use ophanim_win::pairing::{self, Failed};
use ophanim_win::remote::Remote as Device;

use crate::app::{App, Command};
use crate::keyboard::Ask;
use crate::playing::Playing;
use crate::{canvas, menu, puck, theme};

/// How often a remote is looked for while there's none.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How long one that may be there has to answer.
const ANSWERS: Duration = Duration::from_millis(300);
/// Between the messages it's greeted with: it drops those that come too soon.
const APART: Duration = Duration::from_millis(20);
/// One that says nothing for so long is gone.
const SILENT: Duration = Duration::from_secs(3);
/// How often its battery is asked for.
const ASK_EVERY: Duration = Duration::from_secs(30);
/// How often one that lies still is heard.
const STILL_EVERY: Duration = Duration::from_millis(250);
/// Messages waiting for the app. More are dropped, as they're about the past.
const WAITING: usize = 512;
/// The bar may be out of sight this long: a hand in front of it doesn't end a line.
const LOST: Duration = Duration::from_millis(300);
/// How long its pointer shows after it last moved.
const SHOWS: Duration = Duration::from_secs(2);
/// How fast the Nunchuk moves the pointer, canvas heights a second.
const STEER: f64 = 0.9;
/// Turning the hand this far turns what's held a step, degrees.
const TURN: f64 = 15.0;
/// The folder recordings go to, in the data folder.
const RECORDINGS: &str = "recordings";
/// The stick this far out runs.
const RUNS: f64 = 0.95;
const POINTER: f32 = 9.0;
/// The camera's height for its width.
const CAMERA_SHAPE: f32 = (wire::CAMERA[1] / wire::CAMERA[0]) as f32;
/// After the mouse was used, the remote takes the pointer back once it has moved this far,
/// points: one that lies on the table in sight of the bar only trembles. So it is after its
/// arrows were used on the keys on the screen, as pressing them moves the hand.
const TAKES_OVER: f32 = 30.0;
/// Reports older than this only count if there's none newer.
const STALE: Duration = Duration::from_millis(500);

/// What the thread is asked for.
enum Order {
    Pair,
    /// Into this file, or no more.
    Record(Option<PathBuf>),
}

enum Heard {
    Connected,
    Report(Instant, Report),
    Lost,
    Paired(Result<(), Failed>),
    NotRecorded,
}

/// What the panel says of the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Looking,
    Pairing,
    Connected,
    /// Why pairing didn't work.
    Failed(Failed),
}

/// Something it or a gamepad asks for that isn't a pointer event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Asked {
    Act(Act),
    /// Turns what's held, degrees.
    Turn(f64),
}

pub struct Remote {
    heard: Option<Receiver<Heard>>,
    orders: Option<Sender<Order>>,
    /// The panel is open: every message counts.
    watched: Arc<AtomicBool>,
    pub state: State,
    pub battery: Option<f64>,
    pub is_recording: bool,
    pub input: Input,
    last: Option<Instant>,
    bar: Bar,
    smooth: Smooth,
    pub steadiness: Steadiness,
    /// The bar's middle in the camera's view, when it's seen.
    pub seen: Option<Pt>,
    /// Where it is, as far as that shows how the bar looks from there.
    place: Held,
    /// The same for whoever sees from there, which stays while the hand only trembles.
    pub eye: Held,
    /// When it last saw the bar.
    pointed: Option<Instant>,
    at: Option<Pos2>,
    /// Where it pointed when the mouse was used last, until it takes over again.
    yielded: Option<Pos2>,
    /// Its arrows are on the keys on the screen, and A presses the key they're on.
    is_on_keys: bool,
    /// Where it pointed at the last of those presses, if it did.
    left_at: Option<Pos2>,
    moved: Option<Instant>,
    gestures: Gestures,
    /// A and B, as the app was told.
    held: [bool; 2],
    /// The hand's roll at the last step of turning.
    roll: Option<f64>,
    /// A was pressed, for the screen that aims it.
    pub pressed: bool,
}

impl Remote {
    /// Starts looking for one.
    pub fn new(ctx: &Context) -> Self {
        let (orders, taken) = channel();
        let (tell, heard) = sync_channel(WAITING);
        let watched = Arc::new(AtomicBool::new(false));
        let thread = Thread {
            orders: taken,
            tell,
            ctx: ctx.clone(),
            watched: Arc::clone(&watched),
            recording: None,
        };
        let started = std::thread::Builder::new()
            .name("remote".to_owned())
            .spawn(move || thread.run());
        if let Err(e) = &started {
            tracing::warn!("no thread for the remote: {e}");
        }
        Self {
            heard: started.is_ok().then_some(heard),
            orders: started.is_ok().then_some(orders),
            watched,
            state: State::Looking,
            battery: None,
            is_recording: false,
            input: Input::default(),
            last: None,
            bar: Bar::default(),
            place: Held::default(),
            eye: Held::default(),
            smooth: Smooth::default(),
            steadiness: Steadiness::default(),
            seen: None,
            pointed: None,
            at: None,
            yielded: None,
            is_on_keys: false,
            left_at: None,
            moved: None,
            gestures: Gestures::default(),
            held: [false; 2],
            roll: None,
            pressed: false,
        }
    }

    pub fn is_connected(&self) -> bool {
        self.state == State::Connected
    }

    fn order(&self, order: Order) {
        if let Some(orders) = &self.orders {
            // Fails if the thread is gone, which its panic told.
            let _ = orders.send(order);
        }
    }

    pub fn pair(&mut self) {
        if self.state != State::Pairing {
            self.state = State::Pairing;
            self.order(Order::Pair);
        }
    }

    /// Starts or stops keeping its messages in a file of the data folder.
    pub fn toggle_recording(&mut self, data: Option<&Path>) {
        self.is_recording = !self.is_recording && data.is_some();
        let file = data.filter(|_| self.is_recording).map(|folder| {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            let name = format!("remote-{}.txt", now.unwrap_or_default().as_secs());
            folder.join(RECORDINGS).join(name)
        });
        self.order(Order::Record(file));
    }

    /// Hears every message, not only those that change something.
    pub fn watch(&self, on: bool) {
        self.watched.store(on, Ordering::Relaxed);
    }

    /// What a figure that's played is told. With a Nunchuk its stick walks, and the remote is
    /// held as for pointing; without one it's held sideways in both hands.
    pub fn controls(&self) -> Controls {
        if self.is_connected() {
            controls(&self.input)
        } else {
            Controls::default()
        }
    }

    /// What it says now.
    pub fn held_now(&self) -> Input {
        if self.is_connected() {
            self.input
        } else {
            Input::default()
        }
    }

    /// Whether 1 and 2 are held, which call the players.
    pub fn calls(&self) -> [bool; 2] {
        [Button::One, Button::Two].map(|b| self.is_connected() && self.input.buttons.has(b))
    }

    fn lose(&mut self) {
        self.battery = None;
        self.input = Input::default();
        self.is_recording = false;
        self.seen = None;
        self.steadiness.clear();
        self.bar = Bar::default();
        self.smooth.reset();
        self.last = None;
    }
}

fn controls(input: &Input) -> Controls {
    let b = input.buttons;
    let arrows = |less, more| f64::from(i8::from(b.has(more)) - i8::from(b.has(less)));
    let Some(n) = input.nunchuk else {
        // Its front is to the left, so that what's up on it is left.
        return Controls {
            across: arrows(Button::Up, Button::Down),
            along: arrows(Button::Right, Button::Left),
            run: false,
            jump: b.has(Button::A),
            crouch: b.has(Button::Left),
            act: b.has(Button::B),
        };
    };
    let either = |stick: f64, arrows: f64| if arrows == 0.0 { stick } else { arrows };
    Controls {
        across: either(n.stick.x, arrows(Button::Left, Button::Right)),
        along: either(n.stick.y, arrows(Button::Up, Button::Down)),
        run: n.stick.len() > RUNS || n.z,
        jump: b.has(Button::A),
        crouch: n.c,
        act: b.has(Button::B),
    }
}

/// Turns what the remote said since the last frame into this one's input. Call it before egui
/// takes `raw`.
pub fn feed(app: &mut App, ctx: &Context, raw: &mut RawInput) {
    let heard: Vec<Heard> = match &app.remote.heard {
        Some(heard) => heard.try_iter().collect(),
        None => return,
    };
    app.remote.pressed = false;
    // Those are the mouse's: the remote's are added below.
    let is_mouse = |e: &Event| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. });
    if raw.events.iter().any(is_mouse) && app.remote.held == [false; 2] {
        app.remote.yielded = app.remote.at.or(Some(app.window.center()));
        leave_keys(app);
    }
    let is_typing = app.words.is_some() || ctx.text_edit_focused();
    let is_hidden = raw.viewport().minimized == Some(true);
    if is_hidden {
        // What's drawn now would only show once the window is back.
        release(&mut app.remote, raw);
        app.laser.is_held = false;
    }
    let is_input = |h: &Heard| matches!(h, Heard::Report(_, Report::Input(_)));
    let newest = heard.iter().rposition(is_input);
    for (i, h) in heard.into_iter().enumerate() {
        match h {
            // Presses from while the app was busy or out of sight aren't meant any more.
            Heard::Report(at, Report::Input(_)) if Some(i) != newest && at.elapsed() > STALE => {}
            Heard::Connected => app.remote.state = State::Connected,
            Heard::Lost => {
                app.remote.lose();
                app.laser.is_held = false;
                release(&mut app.remote, raw);
                if app.remote.state == State::Connected {
                    app.remote.state = State::Looking;
                }
            }
            // Until it's found among the devices.
            Heard::Paired(Ok(())) => app.remote.state = State::Looking,
            Heard::Paired(Err(why)) => {
                tracing::warn!("pairing the remote: {why:?}");
                app.remote.state = State::Failed(why);
            }
            Heard::NotRecorded => app.remote.is_recording = false,
            Heard::Report(_, Report::Status { battery, .. }) => {
                app.remote.battery = Some(battery);
            }
            Heard::Report(at, Report::Input(input)) if is_hidden => {
                app.remote.input = input;
                let _ = app.remote.gestures.next(input.buttons, at);
            }
            Heard::Report(at, Report::Input(input)) => {
                take(app, raw, input, at, is_typing);
            }
        }
    }
}

impl Remote {
    /// Whether what it holds down as the mouse's second button is its B.
    pub fn is_b_held(&self) -> bool {
        self.held[1]
    }
}

/// Lets go of what's held, as a mouse would.
fn release(remote: &mut Remote, raw: &mut RawInput) {
    for (i, button) in [PointerButton::Primary, PointerButton::Secondary]
        .into_iter()
        .enumerate()
    {
        if std::mem::take(&mut remote.held[i]) {
            press(raw, remote.at, button, false);
        }
    }
}

fn press(raw: &mut RawInput, at: Option<Pos2>, button: PointerButton, pressed: bool) {
    if let Some(pos) = at {
        raw.events.push(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
}

/// The arrows are done with the keys on the screen: the pointer chooses again.
fn leave_keys(app: &mut App) {
    if std::mem::take(&mut app.remote.is_on_keys)
        && let Some(words) = &mut app.words
    {
        words.keys().let_go();
    }
}

/// What a press of the arrows, or of A once they were used, does on the keys on the screen.
fn on_keys(was: Buttons, now: Buttons, is_on_keys: bool) -> impl Iterator<Item = Ask> {
    [
        (Button::Left, Ask::Left),
        (Button::Right, Ask::Right),
        (Button::Up, Ask::Up),
        (Button::Down, Ask::Down),
        (Button::A, Ask::Press),
    ]
    .into_iter()
    .filter(move |(button, ask)| {
        now.has(*button) && !was.has(*button) && (is_on_keys || *ask != Ask::Press)
    })
    .map(|(_, ask)| ask)
}

/// `is_typing` in a line of text: B rubs out a letter there, and the arrows go from key to key
/// if there are any on the screen.
fn take(app: &mut App, raw: &mut RawInput, input: Input, at: Instant, is_typing: bool) {
    let window = app.window;
    let area = app.screen.area();
    let warp = app.settings.aim(app.screen.key()).and_then(|a| a.warp());
    let is_playing = app.is_walking();
    let is_aiming = app.aiming.is_some();
    // A question over the box comes first.
    if app.words.is_none() || app.is_busy() {
        leave_keys(app);
    }
    let remote = &mut app.remote;
    let dt = remote
        .last
        .replace(at)
        .map_or(0.01, |l| (at - l).as_secs_f64());
    let was = std::mem::replace(&mut remote.input, input);
    remote.seen = remote.bar.middle(&input);
    if let (Some(middle), Some(apart)) = (remote.seen, remote.bar.apart()) {
        // Out of sight of the bar, the eye stays where it was.
        remote.place.towards(Held::seen(middle, apart), dt);
        remote.eye.go(remote.place);
    }
    if let Some(seen) = remote.seen {
        remote.steadiness.add(seen);
        // From nowhere, it starts anew where it points now.
        if remote.pointed.is_none_or(|t| at - t > LOST) {
            remote.smooth.reset();
        }
        remote.pointed = Some(at);
        let part = remote.smooth.next(aim::on_canvas(warp.as_ref(), seen), dt);
        let part = vec2(part.x as f32, part.y as f32).clamp(vec2(0.0, 0.0), vec2(1.0, 1.0));
        // It points at all of the display, of which the window may be a part.
        let area = area.unwrap_or(window);
        let to = area.min + part * area.size();
        let presses = input.buttons != was.buttons;
        if remote
            .yielded
            .is_some_and(|from| presses || from.distance(to) > TAKES_OVER)
        {
            remote.yielded = None;
        }
        remote.at = Some(to);
        if remote.is_on_keys {
            let from = *remote.left_at.get_or_insert(to);
            if from.distance(to) > TAKES_OVER {
                leave_keys(app);
            }
        }
        let remote = &mut app.remote;
        if !is_aiming && remote.yielded.is_none() && !remote.is_on_keys {
            remote.moved = Some(at);
            raw.events.push(Event::PointerMoved(to));
        }
    } else if remote.pointed.is_none_or(|t| at - t > LOST) {
        if remote.pointed.take().is_some() {
            // A line ends where the bar was last seen: it never jumps.
            release(remote, raw);
        }
        let stick = input.nunchuk.unwrap_or_default().stick;
        if stick != Pt::default() && !is_playing && !is_aiming {
            // On from where the mouse left it.
            let mouse = remote.yielded.take().and(app.pointer);
            let from = mouse
                .or(remote.at)
                .or(app.pointer)
                .unwrap_or(window.center());
            // Slowly near the middle, to point at something small.
            let far = STEER * stick.len() * dt.min(0.1) * f64::from(window.height());
            let to = from + vec2((stick.x * far) as f32, (stick.y * far) as f32);
            let to = to.clamp(window.min, window.max);
            remote.at = Some(to);
            remote.moved = Some(at);
            raw.events.push(Event::PointerMoved(to));
            app.laser.steer();
            leave_keys(app);
        }
    }
    let has_keys = !app.is_busy();
    let remote = &mut app.remote;
    let mut is_on_key = false;
    if let Some(words) = app.words.as_mut().filter(|_| has_keys) {
        for ask in on_keys(was.buttons, input.buttons, remote.is_on_keys) {
            is_on_key |= ask == Ask::Press;
            remote.is_on_keys = true;
            remote.left_at = remote.at.filter(|_| remote.seen.is_some());
            words.keys().ask(ask);
        }
    }
    for (i, (button, mouse)) in [
        (Button::A, PointerButton::Primary),
        (Button::B, PointerButton::Secondary),
    ]
    .into_iter()
    .enumerate()
    {
        let (before, now) = (was.buttons.has(button), input.buttons.has(button));
        if button == Button::A && now && !before {
            remote.pressed = true;
        }
        // While it's played, they're the figure's.
        let may = !is_playing && !is_aiming;
        // With A held on something it still drags the box.
        let rubs = button == Button::B && is_typing && !remote.held[0];
        if now && !before && may && rubs {
            for pressed in [true, false] {
                raw.events.push(Event::Key {
                    key: Key::Backspace,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
            }
        } else if now && !before && may && button == Button::A && is_on_key {
            // It pressed a key on the screen, not what it points at.
        } else if now && !before && may && !remote.held[i] && remote.at.is_some() {
            remote.held[i] = true;
            // Out of sight of the bar, it goes on from where the mouse left the pointer.
            if remote.yielded.take().is_some() && remote.pointed.is_none() {
                remote.at = app.pointer.or(remote.at);
            }
            press(raw, remote.at, mouse, true);
        } else if !now && std::mem::take(&mut remote.held[i]) {
            press(raw, remote.at, mouse, false);
        }
    }
    for act in remote.gestures.next(input.buttons, at) {
        // The rest is the figure's while it's played.
        let is_free = !(is_typing && act.is_of_b_or_arrows())
            && (app.playing.is_none() || matches!(act, Act::Play | Act::Words | Act::Laser(false)));
        if is_free && !is_aiming || act == Act::Laser(false) {
            app.asked.push(Asked::Act(act));
        }
    }
    // Turning the hand turns what A and B hold.
    if remote.held == [true, true] {
        if let Some(roll) = input.roll() {
            let from = *remote.roll.get_or_insert(roll);
            // The short way around.
            let turned = (roll - from + 180.0).rem_euclid(360.0) - 180.0;
            let steps = (turned / TURN).trunc();
            if steps != 0.0 {
                remote.roll = Some(from + steps * TURN);
                app.asked.push(Asked::Turn(steps * TURN));
            }
        }
    } else {
        remote.roll = None;
    }
}

/// Does what the buttons asked for. Call it after the canvas had this frame's events, which
/// some of them are about.
pub fn act(app: &mut App, ctx: &Context) {
    for asked in std::mem::take(&mut app.asked) {
        let act = match asked {
            Asked::Act(act) => act,
            Asked::Turn(by) => {
                if let Some(at) = canvas::pointer(app, ctx) {
                    app.board.turn_held(by, at);
                }
                continue;
            }
        };
        // Its arrows move what's selected, if anything is.
        let way = match act {
            Act::Aside { left } => Some(pt(if left { -1.0 } else { 1.0 }, 0.0)),
            Act::Thicker => Some(pt(0.0, -1.0)),
            Act::Thinner => Some(pt(0.0, 1.0)),
            _ => None,
        };
        if way.is_some_and(|way| !app.is_busy() && app.words.is_none() && app.nudge(way)) {
            continue;
        }
        let command = match act {
            // Those come as pointer events.
            Act::Draw(_) | Act::Erase(_) => continue,
            Act::TakeBack => {
                app.board.drop_press();
                continue;
            }
            Act::Laser(on) => {
                app.laser.is_held = on;
                continue;
            }
            Act::Undo => Command::Undo,
            Act::Redo => Command::Redo,
            Act::Aside { left } => Command::Aside { left },
            Act::PreviousVersion => Command::PreviousVersion,
            Act::NextVersion => Command::NextVersion,
            Act::Larger => Command::Larger,
            Act::Smaller => Command::Smaller,
            Act::Thicker => Command::Thicker,
            Act::Thinner => Command::Thinner,
            Act::Dial => Command::Puck,
            Act::Words => {
                puck::close(app);
                Command::Words
            }
            // While someone's walked about it's theirs.
            Act::Play if app.playing.as_ref().is_some_and(Playing::has_figure) => continue,
            Act::Play => Command::Play,
            Act::Menu if app.playing.is_some() => Command::Play,
            Act::Menu if app.board.selection().is_empty() => Command::Puck,
            Act::Menu => {
                menu::open(app);
                continue;
            }
            Act::Start(player) => Command::Start(player),
        };
        // Behind the box of words nothing happens; the same button closes it.
        let is_behind = app.words.is_some() && command != Command::Words;
        if !app.is_busy() && !is_behind {
            app.run(ctx, command);
        }
    }
}

/// Its pointer, in place of the mouse's.
pub fn pointer(app: &App, ctx: &Context) {
    if let (Some(at), Some(moved), None) = (app.remote.at, app.remote.moved, &app.aiming) {
        mark(ctx, at, moved);
    }
}

/// Ophanim's own pointer, for a while after it moved and unless the mouse did since.
pub fn mark(ctx: &Context, at: Pos2, moved: Instant) {
    let left = SHOWS.saturating_sub(moved.elapsed());
    if left.is_zero() || ctx.pointer_latest_pos() != Some(at) {
        return;
    }
    let painter = ctx.layer_painter(LayerId::new(egui::Order::Tooltip, Id::unique("remote")));
    painter.circle_stroke(at, POINTER, Stroke::new(4.0, theme::CANVAS));
    painter.circle_stroke(at, POINTER, Stroke::new(2.0, theme::DIAL));
    painter.circle_filled(at, 1.5, theme::DIAL);
    ctx.set_cursor_icon(CursorIcon::None);
    ctx.request_repaint_after(left);
}

/// What its camera sees, all across the box and at most `high`.
pub fn view(remote: &Remote, ui: &mut egui::Ui, high: f32) {
    let wide = ui.available_width();
    let size = vec2(wide, (wide * CAMERA_SHAPE).min(high));
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, theme::CANVAS);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, theme::LINE),
        egui::StrokeKind::Inside,
    );
    let place = |x: f64, y: f64| {
        let part = vec2((x / wire::CAMERA[0]) as f32, (y / wire::CAMERA[1]) as f32);
        // Mirrored, so that it goes the way the hand does.
        rect.min + vec2(1.0 - part.x, part.y) * rect.size()
    };
    for [x, y] in remote.input.dots.iter().flatten() {
        painter.circle_filled(place(*x, *y), 4.0, theme::DIAL);
    }
    if let Some(seen) = remote.seen {
        painter.circle_stroke(place(seen.x, seen.y), 8.0, Stroke::new(1.0, theme::ACCENT));
    }
}

/// A remote, or in development a recording of one, played as if it was there:
/// `OPHANIM_REMOTE=recording.txt`.
enum Source {
    Device(Device),
    #[cfg(debug_assertions)]
    Recording {
        messages: std::vec::IntoIter<(u128, Vec<u8>)>,
        since: Instant,
    },
}

impl Source {
    fn all() -> Vec<Self> {
        #[cfg(debug_assertions)]
        if let Some(path) = std::env::var_os("OPHANIM_REMOTE") {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            return vec![Self::Recording {
                messages: recording::read(&text).into_iter(),
                since: Instant::now(),
            }];
        }
        Device::all().into_iter().map(Self::Device).collect()
    }

    fn write(&mut self, message: &[u8]) -> std::io::Result<()> {
        match self {
            Self::Device(device) => device.write(message),
            #[cfg(debug_assertions)]
            Self::Recording { .. } => Ok(()),
        }
    }

    fn read(&mut self, wait: Duration) -> std::io::Result<Option<Vec<u8>>> {
        match self {
            Self::Device(device) => Ok(device.read(wait)?.map(<[u8]>::to_vec)),
            #[cfg(debug_assertions)]
            Self::Recording { messages, since } => {
                let Some((at, message)) = messages.next() else {
                    std::thread::sleep(wait);
                    return Ok(None);
                };
                let at = Duration::from_millis(u64::try_from(at).unwrap_or(0));
                std::thread::sleep(at.saturating_sub(since.elapsed()));
                Ok(Some(message))
            }
        }
    }
}

/// Greets the first remote that answers.
fn connect() -> Option<Source> {
    Source::all().into_iter().find_map(|mut source| {
        source.write(&wire::ask_status()).ok()?;
        let since = Instant::now();
        // It may be sending something else already.
        while let Some(left) = ANSWERS.checked_sub(since.elapsed()) {
            let message = source.read(left).ok()??;
            if wire::read(&message).is_none() {
                continue;
            }
            for message in wire::greeting() {
                source.write(&message).ok()?;
                std::thread::sleep(APART);
            }
            return Some(source);
        }
        None
    })
}

struct Thread {
    orders: Receiver<Order>,
    tell: SyncSender<Heard>,
    ctx: Context,
    watched: Arc<AtomicBool>,
    recording: Option<(std::fs::File, Instant)>,
}

impl Thread {
    /// Until the app is gone.
    fn run(mut self) {
        loop {
            if let Some(source) = connect() {
                self.say(Heard::Connected);
                let end = self.listen(source);
                self.recording = None;
                self.say(Heard::Lost);
                if let Err(e) = end {
                    tracing::info!("the remote is gone: {e}");
                }
            }
            match self.orders.recv_timeout(LOOK_EVERY) {
                Ok(order) => self.obey(order),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Must arrive, unlike reports.
    fn say(&self, heard: Heard) {
        // Fails only if the app is gone.
        let _ = self.tell.send(heard);
        self.ctx.request_repaint();
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Pair => self.say(Heard::Paired(pairing::pair())),
            Order::Record(None) => self.recording = None,
            Order::Record(Some(path)) => {
                let folder = path.parent().unwrap_or(&path);
                let file =
                    std::fs::create_dir_all(folder).and_then(|()| std::fs::File::create_new(&path));
                match file {
                    Ok(file) => self.recording = Some((file, Instant::now())),
                    Err(e) => {
                        tracing::warn!("recording the remote: {e}");
                        self.say(Heard::NotRecorded);
                    }
                }
            }
        }
    }

    /// Tells what it says until it's gone.
    fn listen(&mut self, mut source: Source) -> std::io::Result<()> {
        let mut heard = Instant::now();
        let mut asked = Instant::now();
        let mut told = Instant::now();
        let mut was_plugged = false;
        let mut was = Input::default();
        let mut was_busy = false;
        // The last report didn't fit: the next one says how things stand.
        let mut is_owed = false;
        loop {
            match self.orders.try_recv() {
                // It's here already.
                Ok(Order::Pair) => self.say(Heard::Connected),
                Ok(order) => self.obey(order),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Ok(()),
            }
            if asked.elapsed() > ASK_EVERY {
                asked = Instant::now();
                source.write(&wire::ask_status())?;
            }
            let Some(message) = source.read(ANSWERS)? else {
                if heard.elapsed() > SILENT {
                    return Err(std::io::ErrorKind::TimedOut.into());
                }
                continue;
            };
            heard = Instant::now();
            self.record(&message);
            let Some(report) = wire::read(&message) else {
                continue;
            };
            let is_worth_it = match report {
                Report::Status { is_plugged, .. } => {
                    // It stopped sending the rest when it sent this.
                    if is_plugged && !was_plugged {
                        for message in wire::wake_plugged() {
                            source.write(&message)?;
                            std::thread::sleep(APART);
                        }
                    }
                    was_plugged = is_plugged;
                    source.write(&wire::ask_input())?;
                    true
                }
                Report::Input(input) => {
                    let steers = input.nunchuk.is_some_and(|n| n.stick != Pt::default());
                    let pressed = |i: &Input| (i.buttons, i.nunchuk.map(|n| (n.c, n.z)));
                    let is_busy = steers || input.dots.iter().any(Option::is_some);
                    let changed = pressed(&input) != pressed(&was);
                    was = input;
                    // Also the first one after, which says that it ended.
                    let ended = std::mem::replace(&mut was_busy, is_busy);
                    is_busy || ended || changed
                }
            };
            let is_watched = self.watched.load(Ordering::Relaxed);
            let is_worth_it = is_worth_it || is_owed;
            if is_worth_it || is_watched || told.elapsed() > STILL_EVERY {
                told = Instant::now();
                use std::sync::mpsc::TrySendError;
                match self.tell.try_send(Heard::Report(told, report)) {
                    Ok(()) => is_owed = false,
                    Err(TrySendError::Full(_)) => is_owed = true,
                    Err(TrySendError::Disconnected(_)) => return Ok(()),
                }
                if is_worth_it || is_watched {
                    self.ctx.request_repaint();
                }
            }
        }
    }

    fn record(&mut self, message: &[u8]) {
        let Some((file, since)) = &mut self.recording else {
            return;
        };
        let line = recording::line(since.elapsed().as_millis(), message);
        if let Err(e) = file.write_all(line.as_bytes()) {
            tracing::warn!("recording the remote: {e}");
            self.recording = None;
            self.say(Heard::NotRecorded);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(buttons: [u8; 2], nunchuk: Option<[u8; 3]>) -> Input {
        let mut message = [0u8; wire::MESSAGE];
        message[0] = 0x37;
        message[1..3].copy_from_slice(&buttons);
        if let Some([x, y, held]) = nunchuk {
            message[16..].copy_from_slice(&[x, y, 0x80, 0x80, 0x80, held]);
        } else {
            message[16..].fill(0xff);
        }
        match wire::read(&message) {
            Some(Report::Input(input)) => input,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_nunchuk_walks_runs_jumps_and_crouches() {
        // Halfway right; then all the way, with Z; then C alone.
        let walks = controls(&input([0, 0], Some([0x80 + 60, 0x80, 0x03])));
        assert!(walks.across > 0.3 && walks.across < 0.9 && !walks.run && !walks.jump);
        let acts = controls(&input([0, 0x0c], Some([0x80, 0x80, 0x03])));
        assert!(acts.jump && acts.act);
        let runs = controls(&input([0, 0], Some([0xff, 0x80, 0x02])));
        assert!(runs.across > 0.95 && runs.run && !runs.jump && !runs.crouch);
        assert!(controls(&input([0, 0], Some([0x80, 0x80, 0x01]))).crouch);
    }

    #[test]
    fn without_a_nunchuk_the_remote_is_held_sideways() {
        // Down on it points right.
        let c = controls(&input([0x04, 0x08], None));
        assert!(c.across == 1.0 && c.jump && !c.crouch);
        assert_eq!(controls(&input([0x08, 0], None)).across, -1.0);
    }
}
