//! What a screen of Seraphim's shows, from what it tells its devices: its picture as pieces
//! to draw, in the screen's own pixels.
//!
//! It follows Seraphim's page (`crates/seraphim-remote/web/face.js` and `draw.js` there), and
//! is checked against a part of its `vectors.json`.

use serde::Deserialize;

use crate::drawing::Rgb;
use crate::geom::{Bounds, Pt, pt};

/// The state's version this reads.
pub const VERSION: u32 = 1;
/// The largest side of a screen or a picture, pixels: anything larger is a mistake.
const MOST_PX: u32 = 1 << 16;
/// The most tiles drawn each way.
const MOST_TILES: f64 = 64.0;

const BLACK: Rgb = Rgb([0, 0, 0]);
const WHITE: Rgb = Rgb([0xff, 0xff, 0xff]);
const GRAY: Rgb = Rgb([0x80, 0x80, 0x80]);
const WARNING: Rgb = Rgb([0xff, 0x83, 0x2b]);
const OVER: Rgb = Rgb([0xda, 0x1e, 0x28]);
const PAUSED: Rgb = Rgb([0xf1, 0xc2, 0x1b]);
/// Where nothing covers a desktop that isn't shown.
const DESKTOP: Rgb = Rgb([0x20, 0x20, 0x20]);

/// What the event `state` says.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Told {
    pub me: Me,
    pub show: Show,
}

/// This device, as Seraphim lists it.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Me {
    pub name: String,
    /// Whether it may still change that itself: not once it's named in Seraphim.
    pub may_rename: bool,
    /// Goes up when the PC asks which device this is.
    pub flash: u64,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Show {
    /// 0 while Seraphim has nothing to say yet.
    pub version: u32,
    /// Local time on the PC less UTC.
    pub utc_offset_secs: i64,
    pub cues: Cues,
    pub screens: Vec<Screen>,
}

impl Show {
    /// The screen to show. A frame that only watches is told of one; one that was given
    /// control is told of all, and shows the audience's first.
    pub fn watched(&self) -> Option<&Screen> {
        let mut open = self.screens.iter().filter(|s| s.open);
        let first = open.clone().next();
        open.find(|s| s.audience).or(first)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Cues {
    pub heads_up: bool,
    pub times_up: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Screen {
    /// A display's number, or `V1` for a virtual screen.
    pub key: String,
    pub width: u32,
    pub height: u32,
    /// The size of the display it's a copy of.
    pub copy_of: Option<(u32, u32)>,
    pub fit: Fit,
    pub turned_deg: u32,
    pub open: bool,
    /// It's marked for the audience.
    pub audience: bool,
    /// Its desktop's live picture, while nothing covers it.
    pub desktop: Option<String>,
    pub blackout: bool,
    pub live: Layers,
}

/// How a picture fills a place of another shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    Cover,
    Stretch,
    Tile,
    #[default]
    #[serde(other)]
    Fit,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Layers {
    pub clock: Option<Clock>,
    pub message: String,
    pub timer_white: bool,
    pub media: Option<Media>,
    pub media_white: bool,
    pub mask: Option<Mask>,
    pub mask_white: bool,
    pub pattern: Option<String>,
    pub pattern_picture: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Media {
    pub kind: String,
    pub picture: Option<String>,
    pub size: Option<(u32, u32)>,
    pub fit: Fit,
    pub size_pct: u32,
    pub offset: (i32, i32),
    pub rotation_deg: u32,
    pub flip: Flip,
    pub paused: bool,
}

impl Default for Media {
    fn default() -> Self {
        Self {
            kind: String::new(),
            picture: None,
            size: None,
            fit: Fit::Fit,
            size_pct: 100,
            offset: (0, 0),
            rotation_deg: 0,
            flip: Flip::None,
            paused: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flip {
    Horizontal,
    Vertical,
    #[default]
    #[serde(other)]
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Mask {
    Aspect {
        w: u16,
        h: u16,
    },
    Edges {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Clock {
    pub mode: Mode,
    pub ends_at: Option<i64>,
    pub paused_at: Option<i64>,
    pub total_secs: i64,
    pub warn_secs: Option<i64>,
    pub laps: Vec<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Clock,
    Minutes {
        secs: i64,
    },
    Until {
        minute_of_day: i64,
    },
    Stopwatch,
    #[serde(other)]
    Unknown,
}

/// The PC's time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Now {
    /// Seconds since 1970, UTC.
    pub unix: i64,
    /// Seconds since midnight, there.
    pub local: i64,
}

const DAY: i64 = 86_400;
const HOUR: i64 = 3600;
const MOST_COUNTDOWN: i64 = 100 * HOUR - 1;

impl Now {
    pub fn new(unix: i64, utc_offset_secs: i64) -> Self {
        let local = unix.saturating_add(utc_offset_secs).rem_euclid(DAY);
        Self { unix, local }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Band {
    #[default]
    Normal,
    Warning,
    Over,
    Paused,
}

impl Band {
    fn color(self) -> Rgb {
        match self {
            Self::Normal => WHITE,
            Self::Warning => WARNING,
            Self::Over => OVER,
            Self::Paused => PAUSED,
        }
    }
}

/// What a clock says at a moment.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
struct Face {
    digits: String,
    /// It's past its end.
    plus: bool,
    band: Band,
    /// Whether the colons show: a clock's blink.
    colon: bool,
    paused: bool,
    warned: bool,
    laps: Vec<String>,
}

/// Past an hour `H:MM:SS`, else `MM:SS`.
fn spell(s: i64, is_long: bool) -> String {
    if is_long {
        format!("{}:{:02}:{:02}", s / HOUR, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

fn lap(s: i64) -> String {
    if s >= HOUR {
        spell(s, true)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// When a countdown of `total` seconds warns, unless its `own` warning is shorter than it.
fn warns_at(total: i64, own: Option<i64>) -> i64 {
    own.filter(|own| *own < total).unwrap_or(match total {
        ..=60 => 30,
        61..=120 => 60,
        121..=600 => 120,
        _ => 300,
    })
}

impl Clock {
    fn counts_down(&self) -> bool {
        matches!(self.mode, Mode::Minutes { .. } | Mode::Until { .. })
    }

    /// A countdown's length, if it started now.
    fn length(&self, now: Now) -> i64 {
        match self.mode {
            Mode::Until { minute_of_day } => {
                let left = minute_of_day.clamp(0, 1440) * 60 - now.local;
                if left <= 0 { left + DAY } else { left }
            }
            Mode::Minutes { secs } => secs.clamp(0, MOST_COUNTDOWN),
            _ => 0,
        }
    }

    fn face(&self, now: Now) -> Face {
        let paused = self.ends_at.and(self.paused_at);
        let at = paused.unwrap_or(now.unix);
        match self.mode {
            Mode::Clock | Mode::Unknown => {
                let s = now.local.rem_euclid(DAY);
                Face {
                    digits: format!("{:02}:{:02}", s / HOUR, s / 60 % 60),
                    colon: s % 2 == 0,
                    ..Face::default()
                }
            }
            Mode::Stopwatch => {
                let up = self.ends_at.map_or(0, |from| at.saturating_sub(from));
                let up = up.max(0);
                Face {
                    digits: spell(up, up >= HOUR),
                    colon: true,
                    paused: paused.is_some(),
                    band: if paused.is_some() {
                        Band::Paused
                    } else {
                        Band::Normal
                    },
                    laps: self.laps.iter().rev().map(|s| lap((*s).max(0))).collect(),
                    ..Face::default()
                }
            }
            Mode::Minutes { .. } | Mode::Until { .. } => {
                let length = self.length(now);
                let total = self.ends_at.map_or(length, |_| self.total_secs);
                let left = self.ends_at.map_or(length, |end| end.saturating_sub(at));
                let is_paused = paused.is_some() && left > 0;
                let warned = self.ends_at.is_some() && left <= warns_at(total, self.warn_secs);
                Face {
                    digits: spell(left.saturating_abs(), total >= HOUR && left >= 0),
                    plus: left < 0,
                    band: match () {
                        () if left < 0 => Band::Over,
                        () if is_paused => Band::Paused,
                        () if warned => Band::Warning,
                        () => Band::Normal,
                    },
                    colon: true,
                    paused: is_paused,
                    warned,
                    laps: Vec::new(),
                }
            }
        }
    }
}

/// A box of whole pixels: left, top, width and height.
type Whole = (i64, i64, i64, i64);

impl Mask {
    /// The part of a `w` by `h` screen it leaves showing.
    fn visible(&self, w: i64, h: i64) -> Whole {
        match *self {
            Self::Unknown => (0, 0, w, h),
            Self::Aspect { w: aw, h: ah } => {
                let (aw, ah) = (i64::from(aw.max(1)), i64::from(ah.max(1)));
                let (mut vw, mut vh) = (w, w * ah / aw);
                if vh > h {
                    (vw, vh) = (h * aw / ah, h);
                }
                ((w - vw) / 2, (h - vh) / 2, vw, vh)
            }
            Self::Edges {
                left,
                top,
                right,
                bottom,
            } => {
                let cut = |share: f32, of: i64| (share.clamp(0.0, 0.45) * of as f32).round() as i64;
                let (l, r) = (cut(left, w), cut(right, w));
                let (t, b) = (cut(top, h), cut(bottom, h));
                (l, t, (w - l - r).max(1), (h - t - b).max(1))
            }
        }
    }
}

fn bounds((x, y, w, h): Whole) -> Bounds {
    let min = pt(x as f64, y as f64);
    Bounds::of(min, min + pt(w as f64, h as f64))
}

impl Layers {
    fn is_clear(&self) -> bool {
        let has_timer = self.clock.is_some() || !self.message.is_empty();
        !has_timer && self.media.is_none() && self.mask.is_none() && self.pattern.is_none()
    }

    fn ground(&self) -> Rgb {
        let is_white = match self.media {
            Some(_) => self.media_white,
            None => self.timer_white,
        };
        if is_white { WHITE } else { BLACK }
    }

    /// The color to write `color` in: white turns black on white.
    fn ink(&self, color: Rgb) -> Rgb {
        let is_dark = match self.media {
            Some(_) => self.timer_white,
            None => self.ground() == WHITE,
        };
        if is_dark && color == WHITE {
            BLACK
        } else {
            color
        }
    }
}

/// How something written is set in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    /// So that its capitals are as high as the place, in its middle.
    Capitals,
    /// So that its line is as high as the place, smaller if it's too long for it.
    Line,
}

/// The two marks above a countdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Heads Up is still to come.
    Bell,
    /// Time's Up is.
    Bells,
}

/// Which picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The still of this name.
    Still(String),
    /// The live desktop of this name.
    Desktop(String),
}

/// A part of what a screen shows. They're drawn in their order.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Fill(Bounds, Rgb),
    Text {
        text: String,
        at: Bounds,
        set: Set,
        color: Rgb,
    },
    Mark(Mark, Bounds, Rgb),
    /// A picture with its left top, right top, right bottom and left bottom corners here. It
    /// may stick out of the screen, where it mustn't show.
    Picture(Source, [Pt; 4]),
}

/// Corners of `b` in a picture's order.
pub fn corners(b: Bounds) -> [Pt; 4] {
    [b.min, pt(b.max.x, b.min.y), b.max, pt(b.min.x, b.max.y)]
}

// Of the digits' height, or as said, as in Seraphim.
const MARK: f64 = 0.22;
const MARK_STEP: f64 = 0.55;
const LAP: f64 = 0.13;
const LAP_GAP: f64 = 0.9;
const OF_WIDTH: f64 = 0.96;
const OF_HEIGHT: f64 = 0.5;
/// How wide digits, colons and the plus with its gap are, for their height: about as in the
/// fonts that Seraphim uses.
const DIGIT: f64 = 0.8;
const COLON: f64 = 0.42;
const PLUS: f64 = 0.95;

impl Screen {
    fn size(&self) -> Pt {
        let side = |v: u32| f64::from(v.clamp(1, MOST_PX));
        pt(side(self.width), side(self.height))
    }

    /// How a screen shows in a place `wide` by `high`: where its corners go there, and how
    /// long a pixel is. What sticks out is cut off.
    pub fn placed(&self, place: Pt) -> Placed {
        let size = self.size();
        let turn = match self.turned_deg % 360 {
            // It's upright then, as the place may be too.
            turn @ (90 | 270) if place.x < place.y => turn - 90,
            turn => turn,
        };
        let is_across = turn == 90 || turn == 270;
        let shown = if is_across { pt(size.y, size.x) } else { size };
        let (x, y) = (place.x / shown.x, place.y / shown.y);
        let (x, y) = match self.fit {
            Fit::Stretch => (x, y),
            Fit::Cover => (x.max(y), x.max(y)),
            Fit::Fit | Fit::Tile => (x.min(y), x.min(y)),
        };
        Placed {
            size,
            turn: f64::from(turn),
            scale: pt(x, y),
            middle: place * 0.5,
        }
    }

    /// Everything it shows, from the back to the front.
    pub fn pieces(&self, now: Now, cues: Cues, paused: &str) -> Vec<Piece> {
        let size = self.size();
        let all = Bounds::of(pt(0.0, 0.0), size);
        let layers = &self.live;
        let mut out = Vec::new();
        let desktop = |out: &mut Vec<Piece>| {
            out.push(Piece::Fill(all, DESKTOP));
            if let Some(id) = &self.desktop {
                let source = Source::Desktop(id.clone());
                out.push(Piece::Picture(source, corners(all)));
            }
        };
        if self.blackout {
            out.push(Piece::Fill(all, BLACK));
        } else if let Some(pattern) = &layers.pattern {
            let plain = match pattern.as_str() {
                "black" => Some(BLACK),
                "white" => Some(WHITE),
                "gray" => Some(GRAY),
                _ => None,
            };
            out.push(Piece::Fill(all, plain.unwrap_or(DESKTOP)));
            if let (None, Some(id)) = (plain, &layers.pattern_picture) {
                out.push(Piece::Picture(Source::Still(id.clone()), corners(all)));
            }
        } else if layers.is_clear() {
            desktop(&mut out);
        } else {
            let area = layers
                .mask
                .as_ref()
                .map_or(all, |m| bounds(m.visible(size.x as i64, size.y as i64)));
            let has_words = layers.clock.is_some() || !layers.message.is_empty();
            if layers.media.is_some() || has_words {
                out.push(Piece::Fill(all, layers.ground()));
            } else {
                desktop(&mut out);
            }
            if let Some(media) = &layers.media {
                media.pieces(size, self.copy_of, &mut out);
            }
            if let Some(clock) = &layers.clock {
                layers.clock_pieces(clock, area, now, cues, paused, &mut out);
            } else if !layers.message.is_empty() {
                let high = Row::new("00:00", area).line(area).height() / 2.0;
                let middle = area.center().y;
                out.push(Piece::Text {
                    text: layers.message.clone(),
                    at: Bounds::of(pt(area.min.x, middle - high), pt(area.max.x, middle + high)),
                    set: Set::Line,
                    color: layers.ink(WHITE),
                });
            }
            if layers.mask.is_some() {
                let color = if layers.mask_white { WHITE } else { BLACK };
                let bars = [
                    (all.min, pt(all.max.x, area.min.y)),
                    (pt(all.min.x, area.max.y), all.max),
                    (pt(all.min.x, area.min.y), pt(area.min.x, area.max.y)),
                    (pt(area.max.x, area.min.y), pt(all.max.x, area.max.y)),
                ];
                let bars = bars.into_iter().filter(|(a, b)| a.x < b.x && a.y < b.y);
                out.extend(bars.map(|(a, b)| Piece::Fill(Bounds::of(a, b), color)));
            }
        }
        out
    }

    /// Whether what it shows changes with time: a clock's.
    pub fn ticks(&self) -> bool {
        !self.blackout && self.live.pattern.is_none() && self.live.clock.is_some()
    }

    /// The pictures it needs now.
    pub fn stills(&self) -> impl Iterator<Item = &str> {
        let live = &self.live;
        let media = live.media.as_ref().and_then(|m| m.picture.as_deref());
        media.into_iter().chain(live.pattern_picture.as_deref())
    }

    /// What people call it: `A` for the first virtual screen, else its number.
    pub fn letter(&self) -> String {
        let of = |n: &str| {
            Some(char::from(
                b'A' + n.parse::<u8>().ok()?.checked_sub(1)? % 26,
            ))
        };
        let letter = self.key.strip_prefix('V').and_then(of);
        letter.map_or_else(|| self.key.clone(), String::from)
    }
}

/// Where a screen's pixels are in a place of another size and shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    size: Pt,
    turn: f64,
    scale: Pt,
    middle: Pt,
}

impl Placed {
    /// A pixel of the screen, in the place.
    pub fn at(&self, px: Pt) -> Pt {
        let p = (px - self.size * 0.5).turned(self.turn, pt(0.0, 0.0));
        self.middle + pt(p.x * self.scale.x, p.y * self.scale.y)
    }
}

/// Where a row of digits goes.
struct Row {
    /// Its left end and its top.
    from: Pt,
    high: f64,
}

impl Row {
    fn new(digits: &str, area: Bounds) -> Self {
        let wide = |c| if c == ':' { COLON } else { DIGIT };
        let row: f64 = digits.chars().map(wide).sum();
        let high = (area.width() * OF_WIDTH / (row + 2.0 * PLUS))
            .min(area.height() * OF_HEIGHT)
            .max(8.0);
        let above = high * MARK * 4.0 / 3.0;
        let free = (area.height() - (above + high * 1.85)) / 2.0;
        Self {
            from: pt(
                area.center().x - row * high / 2.0,
                area.min.y + free.max(0.0) + above,
            ),
            high,
        }
    }

    /// Where the message under it goes.
    fn line(&self, area: Bounds) -> Bounds {
        let top = self.from.y + self.high * 1.25;
        let high = (self.high * 2.0 / 3.0).min(area.max.y - top).max(12.0);
        Bounds::of(pt(area.min.x, top), pt(area.max.x, top + high))
    }
}

impl Layers {
    fn clock_pieces(
        &self,
        clock: &Clock,
        area: Bounds,
        now: Now,
        cues: Cues,
        paused: &str,
        out: &mut Vec<Piece>,
    ) {
        let face = clock.face(now);
        let row = Row::new(&face.digits, area);
        let high = row.high;
        let color = self.ink(face.band.color());
        let mut letter = |c: char, x: f64, wide: f64| {
            let min = pt(x, row.from.y);
            out.push(Piece::Text {
                text: c.to_string(),
                at: Bounds::of(min, min + pt(wide, high)),
                set: Set::Capitals,
                color,
            });
        };
        let mut x = row.from.x;
        for c in face.digits.chars() {
            let wide = high * if c == ':' { COLON } else { DIGIT };
            if c != ':' || face.colon {
                letter(c, x, wide);
            }
            x += wide;
        }
        if face.plus {
            let wide = high * PLUS;
            letter('+', row.from.x - wide, wide);
        }
        let side = high * MARK;
        let marks = marks(clock, &face, cues);
        let from = area.center().x - (side + side * MARK_STEP * (marks.len() as f64 - 1.0)) / 2.0;
        let top = (row.from.y - side * 4.0 / 3.0).max(area.min.y);
        for (i, (mark, color)) in marks.into_iter().enumerate() {
            let min = pt(from + side * MARK_STEP * i as f64, top);
            let at = Bounds::of(min, min + pt(side, side));
            out.push(Piece::Mark(mark, at, self.ink(color)));
        }
        if !face.laps.is_empty() {
            let tall = high * LAP * 1.4;
            let bottom = row.from.y - high * LAP * LAP_GAP;
            // As many as fit, the newest first.
            let fits = (area.width() * OF_WIDTH / (tall * 0.5)) as usize;
            let mut text = String::new();
            for lap in &face.laps {
                if !text.is_empty() {
                    if text.len() + lap.len() + 7 > fits {
                        text.push_str(" / …");
                        break;
                    }
                    text.push_str(" / ");
                }
                text.push_str(lap);
            }
            let at = Bounds::of(pt(area.min.x, bottom - tall), pt(area.max.x, bottom));
            out.push(Piece::Text {
                text,
                at,
                set: Set::Line,
                color,
            });
        }
        let text = if face.paused { paused } else { &self.message };
        if !text.is_empty() {
            out.push(Piece::Text {
                text: text.to_owned(),
                at: row.line(area),
                set: Set::Line,
                color,
            });
        }
    }
}

fn marks(clock: &Clock, face: &Face, cues: Cues) -> Vec<(Mark, Rgb)> {
    if !clock.counts_down() || face.band == Band::Over {
        return Vec::new();
    }
    let plain = if face.paused { PAUSED } else { WHITE };
    let mut out = Vec::new();
    if cues.heads_up && !face.warned {
        out.push((Mark::Bell, plain));
    }
    if cues.times_up {
        let is_near = face.warned && !face.paused;
        out.push((Mark::Bells, if is_near { WARNING } else { plain }));
    }
    out
}

impl Media {
    /// Its still, as it lies on a screen of `size`. `of`: the display it's a copy of, in
    /// whose pixels it's moved and tiled.
    fn pieces(&self, size: Pt, of: Option<(u32, u32)>, out: &mut Vec<Piece>) {
        let (Some(id), Some((w, h))) = (&self.picture, self.size) else {
            return;
        };
        let side = |v: u32| f64::from(v.clamp(1, MOST_PX));
        let picture = pt(side(w), side(h));
        let k = of.map_or(pt(1.0, 1.0), |(w, h)| {
            pt(size.x / side(w), size.y / side(h))
        });
        let turn = f64::from(self.rotation_deg % 360);
        let (sin, cos) = turn.to_radians().sin_cos();
        let (sin, cos) = (sin.abs(), cos.abs());
        let around = pt(
            picture.x * cos + picture.y * sin,
            picture.x * sin + picture.y * cos,
        );
        let fill = pt(size.x / around.x, size.y / around.y);
        let share = f64::from(self.size_pct) / 100.0;
        let scale = match self.fit {
            Fit::Stretch => fill,
            Fit::Fit => pt(1.0, 1.0) * (fill.x.min(fill.y) * share),
            Fit::Cover => pt(1.0, 1.0) * (fill.x.max(fill.y) * share),
            Fit::Tile => pt(1.0, 1.0) * (k.x.min(k.y) * share),
        };
        let offset = pt(
            f64::from(self.offset.0) * k.x,
            f64::from(self.offset.1) * k.y,
        );
        let middle = size * 0.5 + offset;
        let tile = pt(around.x * scale.x, around.y * scale.y);
        if !(tile.x > 0.0 && tile.y > 0.0) {
            return;
        }
        let flip = match self.flip {
            Flip::None => pt(1.0, 1.0),
            Flip::Horizontal => pt(-1.0, 1.0),
            Flip::Vertical => pt(1.0, -1.0),
        };
        let mut place = |middle: Pt| {
            let half = picture * 0.5;
            let its = corners(Bounds::of(pt(0.0, 0.0) - half, half)).map(|c| {
                let c = pt(c.x * flip.x, c.y * flip.y).turned(turn, pt(0.0, 0.0));
                middle + pt(c.x * scale.x, c.y * scale.y)
            });
            out.push(Piece::Picture(Source::Still(id.clone()), its));
        };
        if self.fit != Fit::Tile {
            place(middle);
            return;
        }
        let range = |middle: f64, tile: f64, size: f64| {
            let first = ((-tile / 2.0 - middle) / tile).ceil();
            let last = ((size + tile / 2.0 - middle) / tile).floor();
            (
                first as i64,
                (last as i64).min((first as i64).saturating_add(MOST_TILES as i64)),
            )
        };
        let (x0, x1) = range(middle.x, tile.x, size.x);
        let (y0, y1) = range(middle.y, tile.y, size.y);
        for (x, y) in (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))) {
            place(middle + pt(tile.x * x as f64, tile.y * y as f64));
        }
    }
}

/// A picture's corners cut to what's inside `cell`: a shape's points, each with the part of
/// the picture there, across and down.
pub fn cut(quad: [Pt; 4], cell: Bounds) -> Vec<(Pt, Pt)> {
    let parts = [pt(0.0, 0.0), pt(1.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)];
    let mut shape: Vec<(Pt, Pt)> = quad.into_iter().zip(parts).collect();
    // How far inside each side.
    let sides: [fn(Pt, Bounds) -> f64; 4] = [
        |p, b| p.x - b.min.x,
        |p, b| b.max.x - p.x,
        |p, b| p.y - b.min.y,
        |p, b| b.max.y - p.y,
    ];
    for side in sides {
        let mut kept = Vec::with_capacity(shape.len() + 1);
        for (i, &(p, u)) in shape.iter().enumerate() {
            let (q, v) = shape[(i + 1) % shape.len()];
            let (a, b) = (side(p, cell), side(q, cell));
            if a >= 0.0 {
                kept.push((p, u));
            }
            if (a >= 0.0) != (b >= 0.0) {
                let t = a / (a - b);
                kept.push((p.lerp(q, t), u.lerp(v, t)));
            }
        }
        shape = kept;
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Vectors {
        faces: Vec<FaceCase>,
        masks: Vec<MaskCase>,
        screens: Vec<ScreenCase>,
    }

    #[derive(Deserialize)]
    struct FaceCase {
        clock: Clock,
        now: Now,
        face: Face,
    }

    #[derive(Deserialize)]
    struct MaskCase {
        mask: Mask,
        w: i64,
        h: i64,
        visible: Whole4,
    }

    #[derive(Deserialize)]
    struct Whole4 {
        x: i64,
        y: i64,
        w: i64,
        h: i64,
    }

    #[derive(Deserialize)]
    struct ScreenCase {
        screen: Screen,
        live: Look,
    }

    #[derive(Deserialize)]
    struct Look {
        ground: String,
        ink: String,
    }

    fn hex(Rgb([r, g, b]): Rgb) -> String {
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// Written by Seraphim's own tests.
    #[test]
    fn says_what_seraphim_says() {
        let vectors: Vectors =
            serde_json::from_str(include_str!("../tests/seraphim.json")).unwrap();
        assert!(vectors.faces.len() > 100);
        for case in vectors.faces {
            assert_eq!(case.clock.face(case.now), case.face, "{:?}", case.clock);
        }
        for case in vectors.masks {
            let Whole4 { x, y, w, h } = case.visible;
            let seen = case.mask.visible(case.w, case.h);
            assert_eq!(seen, (x, y, w, h), "{:?}", case.mask);
        }
        for ScreenCase { screen, live } in vectors.screens {
            assert_eq!(hex(screen.live.ground()), live.ground);
            assert_eq!(hex(screen.live.ink(WHITE)), live.ink);
        }
    }

    fn screen(live: &str) -> Screen {
        let text = format!(r#"{{"key":"V1","width":1920,"height":1080,"live":{live}}}"#);
        serde_json::from_str(&text).unwrap()
    }

    const NOON: Now = Now {
        unix: 1_000_000,
        local: 43_200,
    };

    #[test]
    fn a_message_goes_under_the_time() {
        let s = screen(r#"{"clock":{"mode":{"kind":"clock"}},"message":"Welcome"}"#);
        assert!(s.ticks() && s.letter() == "A");
        let pieces = s.pieces(NOON, Cues::default(), "Paused");
        let texts: Vec<_> = pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Text { text, at, .. } => Some((text.as_str(), *at)),
                _ => None,
            })
            .collect();
        let said: String = texts.iter().map(|(t, _)| *t).collect();
        assert_eq!(said, "12:00Welcome");
        let (digit, message) = (texts[0].1, texts[5].1);
        assert!(message.min.y > digit.max.y && message.max.y < 1080.0);
        assert!(
            texts
                .iter()
                .all(|(_, b)| b.min.x >= 0.0 && b.max.x <= 1920.0)
        );
    }

    #[test]
    fn the_audiences_screen_is_shown() {
        let of = |screens: &str| {
            let text = format!(r#"{{"screens":[{screens}]}}"#);
            let show: Show = serde_json::from_str(&text).unwrap();
            show.watched().map(|s| s.key.clone())
        };
        let shut = r#"{"key":"1","open":false,"audience":true}"#;
        assert_eq!(of(shut), None);
        let open = r#"{"key":"2","open":true}"#;
        assert_eq!(of(&format!("{shut},{open}")).as_deref(), Some("2"));
        let audience = r#"{"key":"3","open":true,"audience":true}"#;
        assert_eq!(of(&format!("{open},{audience}")).as_deref(), Some("3"));
    }

    #[test]
    fn unknown_values_are_skipped() {
        let s = screen(r#"{"mask":{"kind":"star","n":5},"new":1,"media":{"fit":"twist"}}"#);
        assert_eq!(s.live.mask, Some(Mask::Unknown));
        assert!(!s.pieces(NOON, Cues::default(), "").is_empty());
    }

    #[test]
    fn media_lies_as_it_was_set() {
        let of = |more: &str| {
            let media = r#"{"media":{"kind":"picture","picture":"p","size":[960,1080]"#;
            let pieces = screen(&format!("{media}{more}}}}}")).pieces(NOON, Cues::default(), "");
            let quads = pieces.into_iter().filter_map(|p| match p {
                Piece::Picture(_, quad) => Some(quad),
                _ => None,
            });
            quads.collect::<Vec<_>>()
        };
        assert_eq!(of("")[0][0], pt(480.0, 0.0));
        assert_eq!(of(r#","fit":"stretch""#)[0][2], pt(1920.0, 1080.0));
        assert_eq!(of(r#","flip":"horizontal""#)[0][0], pt(1440.0, 0.0));
        let tiled = of(r#","fit":"tile""#);
        assert!(tiled.len() >= 3 && tiled.len() <= 9, "{}", tiled.len());
        // However small, it's no endless number of them.
        let tiny = of(r#","fit":"tile","size_pct":1"#);
        assert!(tiny.len() < 5000);
        assert!(of(r#","size_pct":0"#).is_empty());
    }

    #[test]
    fn a_turned_screen_fits_its_place() {
        let mut s = screen("{}");
        (s.width, s.height, s.turned_deg) = (1080, 1920, 90);
        let across = s.placed(pt(1920.0, 1080.0));
        assert!(across.at(pt(0.0, 0.0)).dist(pt(1920.0, 0.0)) < 1e-6);
        let upright = s.placed(pt(540.0, 960.0));
        assert!(upright.at(pt(0.0, 0.0)).dist(pt(0.0, 0.0)) < 1e-6);
        s.turned_deg = 0;
        let bars = s.placed(pt(1080.0, 1080.0));
        assert!(bars.at(pt(0.0, 0.0)).dist(pt(236.25, 0.0)) < 1e-6);
    }

    #[test]
    fn pictures_are_cut_at_the_edge() {
        let cell = Bounds::of(pt(0.0, 0.0), pt(10.0, 10.0));
        let quad = corners(Bounds::of(pt(-10.0, 0.0), pt(10.0, 10.0)));
        let kept = cut(quad, cell);
        assert_eq!(kept.len(), 4);
        assert!(kept.iter().all(|(p, u)| p.x >= 0.0 && u.x >= 0.5));
        assert!(cut(corners(Bounds::of(pt(20.0, 0.0), pt(30.0, 5.0))), cell).is_empty());
    }
}
