//! Gamepads: a thread reads them, and here what they say becomes pointer events like the
//! mouse's, and commands. While the drawing plays they're the figures': see `playing.rs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread::Thread;
use std::time::{Duration, Instant};

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, vec2};
use ophanim_core::geom::Pt;
use ophanim_core::pad::{Button, Gestures, Pad};
use ophanim_core::play::PLAYERS;
use ophanim_core::remote::Act;
use ophanim_core::seats::PADS;

use crate::app::App;
use crate::remote::{self, Asked};

/// How often they're read, and others looked for: that takes Windows long.
const READS: Duration = Duration::from_millis(8);
const LOOKS: Duration = Duration::from_secs(3);
/// Changes waiting for the app. With more, the thread waits to tell the newest.
const WAITING: usize = 256;
/// How fast a stick moves the pointer, window heights a second.
const STEER: f64 = 0.9;
/// The longest a frame counts, seconds: after a slow one the pointer doesn't leap.
const FRAME: f64 = 0.1;
/// The right stick turns what's held by such steps, degrees.
const TURN: f64 = 15.0;
/// Presses older than this, from while the app was busy, aren't meant any more.
const STALE: Duration = Duration::from_millis(500);
/// Those that press as the mouse does.
const PRESSES: [(Button, PointerButton); 3] = [
    (Button::A, PointerButton::Primary),
    (Button::B, PointerButton::Secondary),
    (Button::X, PointerButton::Middle),
];

type All = [Option<Pad>; PADS];

pub struct Pads {
    heard: Option<(Receiver<(Instant, All)>, Thread)>,
    /// They're only read while Ophanim is in front, or plays: another game may use them.
    wanted: Arc<AtomicBool>,
    pub now: All,
    gestures: Gestures,
    /// As the app was told.
    held: [bool; PRESSES.len()],
    is_laser: bool,
    /// When the pointer was last moved, while the stick is out.
    steered: Option<Instant>,
    /// Where its pointer is, and since when.
    at: Option<(Pos2, Instant)>,
}

impl Pads {
    pub fn new(ctx: &Context) -> Self {
        let (tell, heard) = sync_channel(WAITING);
        let wanted = Arc::new(AtomicBool::new(false));
        let (ctx, reads) = (ctx.clone(), Arc::clone(&wanted));
        let started = std::thread::Builder::new()
            .name("gamepads".to_owned())
            .spawn(move || listen(&tell, &reads, &ctx));
        if let Err(e) = &started {
            tracing::warn!("no thread for the gamepads: {e}");
        }
        Self {
            heard: started.ok().map(|t| (heard, t.thread().clone())),
            wanted,
            now: All::default(),
            gestures: Gestures::default(),
            held: [false; PRESSES.len()],
            is_laser: false,
            steered: None,
            at: None,
        }
    }

    /// Whether what they hold down as the mouse's second button is B.
    pub fn is_b_held(&self) -> bool {
        self.held[1]
    }

    /// All of them as one.
    pub fn merged(&self) -> Pad {
        Pad::merged(self.now.into_iter().flatten())
    }

    /// Lets go of what's held, as a mouse would.
    fn release(&mut self, raw: &mut RawInput, at: Pos2) {
        for (held, (_, button)) in self.held.iter_mut().zip(PRESSES) {
            if std::mem::take(held) {
                press(raw, at, button, false);
            }
        }
        self.steered = None;
    }
}

/// Tells what changed, until the app is gone.
fn listen(tell: &SyncSender<(Instant, All)>, wanted: &AtomicBool, ctx: &Context) {
    let mut pads = All::default();
    let mut told = All::default();
    let mut looked: Option<Instant> = None;
    loop {
        if !wanted.load(Ordering::Relaxed) {
            // It's told all anew when it's wanted again.
            (pads, told, looked) = (All::default(), All::default(), None);
            std::thread::park();
            continue;
        }
        let looks = looked.is_none_or(|at| at.elapsed() >= LOOKS);
        if looks {
            looked = Some(Instant::now());
        }
        for (which, pad) in pads.iter_mut().enumerate() {
            if looks || pad.is_some() {
                *pad = read(which);
            }
        }
        let is_news = pads.iter().zip(&told).any(|pair| match pair {
            (Some(now), Some(was)) => now.differs(was),
            (now, was) => now.is_some() != was.is_some(),
        });
        if is_news {
            match tell.try_send((Instant::now(), pads)) {
                Ok(()) => told = pads,
                // It's told the next time.
                Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => return,
            }
            ctx.request_repaint();
        }
        let wait = if pads.iter().any(Option::is_some) {
            READS
        } else {
            LOOKS
        };
        std::thread::park_timeout(wait);
    }
}

#[cfg(not(debug_assertions))]
fn read(which: usize) -> Option<Pad> {
    ophanim_win::gamepad::read(which)
}

/// One of the gamepads, or in development a script of the first, played as if it was there:
/// `OPHANIM_PAD=script.txt`. Its lines are the milliseconds from when it's first read, the
/// buttons in hexadecimal, and how far the sticks are right and down.
#[cfg(debug_assertions)]
fn read(which: usize) -> Option<Pad> {
    use ophanim_core::geom::pt;
    use ophanim_core::pad::Buttons;
    use std::sync::LazyLock;

    static SCRIPT: LazyLock<Option<(Instant, String)>> = LazyLock::new(|| {
        let text = std::fs::read_to_string(std::env::var_os("OPHANIM_PAD")?).ok()?;
        Some((Instant::now(), text))
    });
    let Some((since, text)) = &*SCRIPT else {
        return ophanim_win::gamepad::read(which);
    };
    let lines = text.lines().filter_map(|line| {
        let mut parts = line.split_whitespace();
        let at = Duration::from_millis(parts.next()?.parse().ok()?);
        let buttons = Buttons(u16::from_str_radix(parts.next()?, 16).ok()?);
        let mut way = || parts.next().map_or(Some(0.0), |v| v.parse().ok());
        let (left, right) = (pt(way()?, way()?), pt(way()?, way()?));
        let pad = Pad {
            buttons,
            left,
            right,
        };
        Some((at, pad))
    });
    let past = lines.take_while(|(at, _)| *at <= since.elapsed());
    (which == 0).then(|| past.last().map_or(Pad::default(), |(_, pad)| pad))
}

fn press(raw: &mut RawInput, pos: Pos2, button: PointerButton, pressed: bool) {
    raw.events.push(Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    });
}

/// Turns what the gamepads said since the last frame into this one's input. Call it before the
/// remote's, for which this counts as the mouse, and before egui takes `raw`.
pub fn feed(app: &mut App, ctx: &Context, raw: &mut RawInput) {
    let window = app.window;
    let is_playing = app.is_walking();
    let is_hidden = raw.viewport().minimized == Some(true);
    let is_wanted = !is_hidden && (raw.focused || app.playing.is_some());
    let may_draw = is_wanted && raw.focused && !is_playing && app.aiming.is_none();
    let pads = &mut app.pads;
    let Some((heard, thread)) = &pads.heard else {
        return;
    };
    let was_wanted = pads.wanted.swap(is_wanted, Ordering::Relaxed);
    if is_wanted && !was_wanted {
        thread.unpark();
    }
    let heard: Vec<_> = heard.try_iter().collect();
    // On from where the mouse or the remote left it.
    let mut at = app.pointer.unwrap_or(window.center());
    if !may_draw {
        pads.release(raw, at);
        if std::mem::take(&mut pads.is_laser) {
            app.laser.is_held = false;
        }
    }
    if !is_wanted {
        pads.now = All::default();
        pads.gestures = Gestures::default();
        return;
    }

    let steer = pads.merged().steer();
    let now = Instant::now();
    if let (true, Some(since)) = (may_draw, pads.steered) {
        let far = STEER * (now - since).as_secs_f64().min(FRAME) * f64::from(window.height());
        let to = at + vec2((steer.x * far) as f32, (steer.y * far) as f32);
        at = to.clamp(window.min, window.max);
        pads.at = Some((at, now));
        raw.events.push(Event::PointerMoved(at));
    }

    let last = heard.len().saturating_sub(1);
    for (i, (when, all)) in heard.into_iter().enumerate() {
        if pads.now.iter().all(Option::is_none) {
            // What's held on one that's just found isn't meant yet.
            pads.gestures = Gestures::default();
        }
        let is_new = i == last || when.elapsed() <= STALE;
        let is_meant = may_draw && is_new;
        let here = all.iter().zip(pads.now).filter(|(now, _)| now.is_some());
        for (which, (now, was)) in here.enumerate() {
            let starts = |p: Option<Pad>| p.is_some_and(|p| p.buttons.has(Button::View));
            // One that's just found may be held for something else.
            if is_meant && app.playing.is_none() && was.is_some() && starts(*now) && !starts(was) {
                let player = which.min(PLAYERS - 1);
                app.asked.push(Asked::Act(Act::Start(player)));
            }
        }
        pads.now = all;
        let pad = pads.merged();
        for (held, (button, mouse)) in pads.held.iter_mut().zip(PRESSES) {
            if is_meant && pads.gestures.is_new(pad.buttons, button) && !*held {
                *held = true;
                pads.at = Some((at, now));
                raw.events.push(Event::PointerMoved(at));
                press(raw, at, mouse, true);
            } else if !pad.buttons.has(button) && std::mem::take(held) {
                press(raw, at, mouse, false);
            }
        }
        for act in pads.gestures.next(pad.buttons, when) {
            match act {
                // Another may hold it.
                Act::Laser(false) if !pads.is_laser => continue,
                Act::Laser(on) if is_meant || !on => pads.is_laser = on,
                Act::Menu if is_playing && is_new => {}
                // While it's played they're the figures'.
                _ if is_meant && app.playing.is_none() => {}
                _ => continue,
            }
            app.asked.push(Asked::Act(act));
        }
    }

    let pad = pads.merged();
    let steps = pads.gestures.turn(pad.turn(), now);
    if may_draw && steps != 0 && pads.held.contains(&true) {
        app.asked.push(Asked::Turn(f64::from(steps) * TURN));
    }
    let is_out = may_draw && pad.steer() != Pt::default();
    pads.steered = is_out.then_some(now);
    if is_out || may_draw && pad.turn() != 0 {
        ctx.request_repaint();
    }
}

/// Its pointer, in place of the mouse's.
pub fn pointer(app: &App, ctx: &Context) {
    if let (Some((at, moved)), None) = (app.pads.at, &app.aiming) {
        remote::mark(ctx, at, moved);
    }
}
