//! Which display the canvas is on, and its calibration there.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use egui::{Context, Id, Pos2, Rect, ViewportCommand, pos2};
use ophanim_core::calibrate::{Calibration, Warp};
use ophanim_core::devices::Display;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::settings::Settings;
use ophanim_core::view::UNCALIBRATED_MM_PER_PX;

/// How often the displays are read again, while there's something to show anyway.
const EVERY: Duration = Duration::from_secs(2);

/// The window before it was spread over all displays.
#[derive(Clone, Copy, Default)]
struct Before {
    /// Its position and size, if they're known.
    place: Option<(Pos2, egui::Vec2)>,
    was_full: bool,
    was_maximized: bool,
}

#[derive(Default)]
pub struct Screen {
    displays: Vec<Display>,
    job: Option<Receiver<Vec<Display>>>,
    looked: Option<Instant>,
    /// Which display it is, for its calibrations. Several together have one of their own.
    key: String,
    /// All of that display, or those, pixels; zero if it isn't known.
    resolution: [u32; 2],
    /// The canvas, pixels.
    canvas: [u32; 2],
    /// All of the display, in the window's points: more than the window unless that's full
    /// screen.
    area: Option<Rect>,
    /// Pixels before a calibration's corners count, for the calibration screen.
    is_plain: bool,
    is_calibrated: bool,
    mm_per_px: Option<f64>,
    mm_down: Option<f64>,
    warp: Option<Warp>,
}

impl Screen {
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn resolution(&self) -> [u32; 2] {
        self.resolution
    }

    pub fn canvas(&self) -> [u32; 2] {
        self.canvas
    }

    pub fn is_calibrated(&self) -> bool {
        self.is_calibrated
    }

    pub fn mm_per_px(&self) -> f64 {
        self.mm_per_px.unwrap_or(UNCALIBRATED_MM_PER_PX)
    }

    /// How high the canvas is, millimetres.
    pub fn height_mm(&self) -> f64 {
        f64::from(self.canvas[1]) * self.mm_down()
    }

    /// Millimetres in a pixel of the display down.
    pub fn mm_down(&self) -> f64 {
        self.mm_down.unwrap_or_else(|| self.mm_per_px())
    }

    /// The display's place about the window's, for the remote, which points at all of it.
    pub fn area(&self) -> Option<Rect> {
        self.area
    }

    /// What squares up the projection, if anything does.
    pub fn warp(&self) -> Option<Warp> {
        self.warp.filter(|_| !self.is_plain)
    }

    /// Shows the canvas as the projector does, to calibrate it anew.
    pub fn set_plain(&mut self, is_plain: bool) {
        self.is_plain = is_plain;
    }

    /// Follows the window from display to display. Call it each frame, before anything goes
    /// by what it says.
    pub fn follow(&mut self, ctx: &Context, canvas: Rect, settings: &Settings) {
        self.look(ctx);
        let ppp = ctx.pixels_per_point();
        let size = canvas.size() * ppp;
        self.canvas = [size.x, size.y].map(|v| v.round().max(1.0) as u32);
        let inner = ctx.input(|i| i.viewport().inner_rect);
        if let Some(window) = inner {
            let window = Rect::from_min_max(window.min * ppp, window.max * ppp);
            let (key, area) = place(&self.displays, window);
            self.key = key;
            self.resolution = area.map_or([0; 2], |a| [a.width() as u32, a.height() as u32]);
            self.area = area.map(|a| {
                let in_window = |p: Pos2| canvas.min + (p - window.min) / ppp;
                Rect::from_min_max(in_window(a.min), in_window(a.max))
            });
        }
        let found = settings.calibration(&self.key, self.resolution);
        // From the display's bottom left corner to the canvas's, whole pixels.
        let at = self.area.map_or_else(Pt::default, |area| {
            let off = (canvas.left_bottom() - area.left_bottom()) * ppp;
            pt(off.x.round().into(), off.y.round().into())
        });
        self.is_calibrated = found.is_some();
        self.mm_per_px = found.map(|c| c.mm);
        self.mm_down = found.and_then(|c| c.mm_down);
        self.warp = found.and_then(|c: &Calibration| c.warp(self.canvas, at));
    }

    /// Reads the displays on a thread, now and then: they come and go.
    fn look(&mut self, ctx: &Context) {
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(displays) => self.displays = displays,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {}
            }
            self.job = None;
        }
        if self.looked.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        self.looked = Some(Instant::now());
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let had = self.displays.clone();
        std::thread::spawn(move || {
            let displays = ophanim_win::os::displays();
            let is_new = displays != had;
            // Fails only if the app is gone.
            let _ = tx.send(displays);
            if is_new {
                ctx.request_repaint();
            }
        });
        self.job = Some(rx);
    }
}

fn area(d: &Display) -> Rect {
    let min = pos2(d.at.0 as f32, d.at.1 as f32);
    Rect::from_min_size(min, egui::vec2(d.size.0 as f32, d.size.1 as f32))
}

/// The key and place of the display that `window` is on, or of all those it covers.
fn place(displays: &[Display], window: Rect) -> (String, Option<Rect>) {
    let covered = displays
        .iter()
        .filter(|d| window.contains(area(d).center()));
    let covered: Vec<&Display> = covered.collect();
    if covered.len() > 1 {
        let keys: Vec<&str> = covered.iter().map(|d| d.key.as_str()).collect();
        let all = covered.iter().map(|d| area(d)).reduce(Rect::union);
        return (keys.join("+"), all);
    }
    let on = displays.iter().max_by(|a, b| {
        let shared = |d| area(d).intersect(window);
        let size = |r: Rect| r.width().max(0.0) * r.height().max(0.0);
        size(shared(a)).total_cmp(&size(shared(b)))
    });
    on.map_or_else(Default::default, |d| (d.key.clone(), Some(area(d))))
}

fn before_id() -> Id {
    Id::unique("before all displays")
}

/// Whether the window is spread over all displays.
pub fn is_spread(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Before>(before_id())).is_some()
}

pub fn is_full_screen(ctx: &Context) -> bool {
    is_spread(ctx) || ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
}

/// Fills the display, and gives whether it did already.
pub fn fill(ctx: &Context) -> bool {
    let was_full = is_full_screen(ctx);
    if !was_full {
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
    }
    was_full
}

/// Puts the window back after [`fill`].
pub fn unfill(ctx: &Context, was_full: bool) {
    if !was_full {
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
    }
}

/// Spreads the window over all displays, as two projectors that make one picture are, or puts
/// it back.
pub fn toggle_spread(screen: &Screen, ctx: &Context) {
    let move_to = |at: Pos2, size: egui::Vec2| {
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(at));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    };
    if let Some(before) = ctx.data(|d| d.get_temp::<Before>(before_id())) {
        ctx.data_mut(|d| d.remove::<Before>(before_id()));
        if let Some((at, size)) = before.place {
            move_to(at, size);
        }
        if before.was_maximized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        }
        if before.was_full {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
        }
        return;
    }
    let Some(all) = screen.displays.iter().map(area).reduce(Rect::union) else {
        return;
    };
    let before = ctx.input(|i| {
        let v = i.viewport();
        let place = v.outer_rect.zip(v.inner_rect);
        Before {
            place: place.map(|(outer, inner)| (outer.min, inner.size())),
            was_full: v.fullscreen.unwrap_or(false),
            was_maximized: v.maximized.unwrap_or(false),
        }
    });
    ctx.data_mut(|d| d.insert_temp(before_id(), before));
    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
    let ppp = ctx.pixels_per_point();
    move_to(all.min / ppp, all.size() / ppp);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(key: &str, at: (i32, i32), size: (i32, i32)) -> Display {
        Display {
            key: key.to_owned(),
            at,
            size,
            hertz: None,
            scale: None,
            is_primary: false,
        }
    }

    #[test]
    fn a_window_has_the_display_it_is_mostly_on_or_all_it_covers() {
        let displays = [
            display("a", (0, 0), (1920, 1080)),
            display("b", (1920, 0), (1920, 1080)),
        ];
        let window = |x: f32, wide: f32| Rect::from_min_size(pos2(x, 0.0), egui::vec2(wide, 800.0));
        let first = |x, wide| place(&displays, window(x, wide)).0;
        assert_eq!(first(1500.0, 800.0), "a");
        assert_eq!(first(1700.0, 800.0), "b");
        let (both, all) = place(&displays, window(0.0, 3840.0));
        assert_eq!(both, "a+b");
        assert_eq!(all.map(|a| a.width()), Some(3840.0));
        assert_eq!(place(&[], window(0.0, 800.0)), (String::new(), None));
    }
}
