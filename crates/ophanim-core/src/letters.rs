//! 3D text: the outlines of what's written, made solid.

use std::sync::{Arc, OnceLock};

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider as _};

use crate::form::{Form, Raw};
use crate::geom::{Pt, pt};
use crate::mesh::Spot;

/// The font of all that's written on the canvas: IBM Plex Mono.
pub const WRITTEN: &[u8] = include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf");
/// It, and what stands in for what it lacks, as Greek: the same one as in flat text.
const FONTS: [&[u8]; 2] = [WRITTEN, epaint_default_fonts::HACK_REGULAR];

/// The most letters of one.
pub const LONGEST: usize = 100;
/// How deep it is, of its height.
const DEEP: f64 = 0.2;
/// How high a line of flat text is, of its font's size.
const LINE: f64 = 1.3;
/// How large the font is as it's made, centimetres.
const EM: f64 = 100.0;
/// How far a curve turns until the next corner at most, degrees: less than what gets a line.
const STEP: f64 = 25.0;

/// How many millimetres a centimetre of the solid is, for letters as large as those of a flat
/// text this high.
pub(crate) fn scale(high: f64) -> f64 {
    high / LINE / EM
}

/// The solid a text makes; `None` if there's nothing to see of it.
pub(crate) fn solid(text: &str) -> Option<Form> {
    let fonts: Vec<FontRef<'_>> = FONTS.iter().filter_map(|f| FontRef::new(f).ok()).collect();
    let mut letters: Vec<Vec<Vec<Pt>>> = Vec::new();
    let mut x = 0.0;
    for letter in text.chars() {
        let (mut lines, wide) = outline(&fonts, letter)?;
        for p in lines.iter_mut().flatten() {
            p.x += x;
        }
        x += wide;
        letters.push(lines);
    }
    let all = || letters.iter().flatten().flatten();
    let low = all().map(|p| p.y).fold(f64::MAX, f64::min);
    let high = all().map(|p| p.y).fold(f64::MIN, f64::max);
    let half = (high - low) * DEEP / 2.0;
    let mut raw = Raw {
        unit: Some(1.0),
        ..Raw::default()
    };
    for area in letters.into_iter().flat_map(areas) {
        extrude(&mut raw, &area, half);
    }
    Form::of(raw).ok()
}

/// A letter's lines, in centimetres from its left and up from what it stands on, and how wide
/// it is.
fn outline(fonts: &[FontRef<'_>], letter: char) -> Option<(Vec<Vec<Pt>>, f64)> {
    let known = |f: &&FontRef<'_>| f.charmap().map(letter).is_some();
    // One that none has is an empty box, as in flat text.
    let font = fonts.iter().find(known).or(fonts.first())?;
    let glyph = font.charmap().map(letter).unwrap_or_default();
    let metrics = font.glyph_metrics(Size::new(EM as f32), LocationRef::default());
    let wide = metrics.advance_width(glyph)?;
    let mut pen = Pen::default();
    if let Some(drawn) = font.outline_glyphs().get(glyph) {
        let settings = DrawSettings::unhinted(Size::new(EM as f32), LocationRef::default());
        drawn.draw(settings, &mut pen).ok()?;
    }
    Some((pen.lines, wide.into()))
}

/// Draws lines and curves as corners.
#[derive(Debug, Default)]
struct Pen {
    lines: Vec<Vec<Pt>>,
}

impl Pen {
    fn put(&mut self, p: Pt) {
        if let Some(line) = self.lines.last_mut()
            && line.last().is_none_or(|last| last.dist(p) > 1e-6)
        {
            line.push(p);
        }
    }

    fn last(&self) -> Pt {
        let last = self.lines.last().and_then(|l| l.last());
        last.copied().unwrap_or_default()
    }

    /// A curve that starts and ends along these ways.
    fn curve(&mut self, [from, to]: [Pt; 2], at: impl Fn(f64) -> Pt) {
        let turn = (from.x * to.y - from.y * to.x).atan2(from.x * to.x + from.y * to.y);
        let steps = (turn.to_degrees().abs() / STEP).ceil().max(1.0);
        for i in 1..=steps as usize {
            self.put(at(i as f64 / steps));
        }
    }
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.lines.push(Vec::new());
        self.put(pt(x.into(), y.into()));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.put(pt(x.into(), y.into()));
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let (a, b, c) = (
            self.last(),
            pt(cx0.into(), cy0.into()),
            pt(x.into(), y.into()),
        );
        self.curve([b - a, c - b], |t| {
            let s = 1.0 - t;
            a * (s * s) + b * (2.0 * s * t) + c * (t * t)
        });
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (b, c) = (pt(cx0.into(), cy0.into()), pt(cx1.into(), cy1.into()));
        let (a, d) = (self.last(), pt(x.into(), y.into()));
        self.curve([b - a, d - c], |t| {
            let s = 1.0 - t;
            a * (s * s * s) + b * (3.0 * s * s * t) + c * (3.0 * s * t * t) + d * (t * t * t)
        });
    }

    fn close(&mut self) {
        if let Some(line) = self.lines.last_mut() {
            while line.len() > 1 && line[0].dist(line[line.len() - 1]) <= 1e-6 {
                line.pop();
            }
        }
    }
}

/// What's inside a line, but for the holes in it.
#[derive(Debug)]
struct Area {
    /// Its lines: what's inside is at the left of each, going along it.
    lines: Vec<Vec<Pt>>,
}

/// Twice what's inside, less than nothing if it goes round clockwise.
fn inside(line: &[Pt]) -> f64 {
    let next = line.iter().cycle().skip(1);
    line.iter().zip(next).map(|(a, b)| across(*a, *b)).sum()
}

fn across(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}

fn holds(line: &[Pt], p: Pt) -> bool {
    let next = line.iter().cycle().skip(1);
    let crossed = line.iter().zip(next).filter(|(a, b)| {
        (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
    });
    crossed.count() % 2 == 1
}

/// Which lines are holes in which others: what's filled goes round the one way, holes the
/// other.
fn areas(mut lines: Vec<Vec<Pt>>) -> Vec<Area> {
    lines.retain(|l| l.len() >= 3 && inside(l).abs() > 1e-6);
    let largest = lines.iter().map(|l| inside(l));
    let largest = largest.max_by(|a, b| a.abs().total_cmp(&b.abs()));
    if largest.is_some_and(|size| size < 0.0) {
        for line in &mut lines {
            line.reverse();
        }
    }
    let (filled, holes): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| inside(l) > 0.0);
    let mut areas: Vec<Area> = filled
        .into_iter()
        .map(|l| Area { lines: vec![l] })
        .collect();
    for hole in holes {
        let around = areas.iter_mut().filter(|a| holds(&a.lines[0], hole[0]));
        let least = around.min_by(|a, b| inside(&a.lines[0]).total_cmp(&inside(&b.lines[0])));
        if let Some(area) = least {
            area.lines.push(hole);
        }
    }
    areas
}

impl Area {
    /// All its corners, and one line through them round all of it, with a way to each hole
    /// and back.
    fn joined(&self) -> (Vec<Pt>, Vec<u32>) {
        let spots: Vec<Pt> = self.lines.iter().flatten().copied().collect();
        let mut from = 0;
        let mut lines = self.lines.iter().map(|l| {
            from += l.len() as u32;
            (from - l.len() as u32..from).collect::<Vec<u32>>()
        });
        let mut whole = lines.next().unwrap_or_default();
        let mut holes: Vec<Vec<u32>> = lines.collect();
        let spot = |c: u32| spots[c as usize];
        while !holes.is_empty() {
            // The shortest way that crosses nothing.
            let mut ways = Vec::new();
            for (h, hole) in holes.iter().enumerate() {
                for (i, a) in hole.iter().enumerate() {
                    for (k, b) in whole.iter().enumerate() {
                        ways.push((spot(*a).dist(spot(*b)), h, i, k));
                    }
                }
            }
            ways.sort_by(|a, b| a.0.total_cmp(&b.0));
            let is_free = |h: usize, i: usize, k: usize| {
                let (a, b) = (spot(holes[h][i]), spot(whole[k]));
                // A corner may be there twice, with a way to a hole from it: only one of them
                // is on the right side of that.
                let opens = |line: &[u32], i: usize, to: Pt| {
                    let at = |i: usize| spot(line[i % line.len()]);
                    is_between([at(i + line.len() - 1), at(i), at(i + 1)], to)
                };
                opens(&holes[h], i, b)
                    && opens(&whole, k, a)
                    && holes.iter().chain([&whole]).all(|line| {
                        let next = line.iter().cycle().skip(1);
                        let mut edges = line.iter().zip(next);
                        !edges.any(|(c, d)| meets([a, b], [spot(*c), spot(*d)]))
                    })
            };
            let free = ways.iter().find(|(_, h, i, k)| is_free(*h, *i, *k));
            let Some((_, h, i, k)) = free.or(ways.first()).copied() else {
                break;
            };
            let mut hole = holes.remove(h);
            hole.rotate_left(i);
            hole.push(hole[0]);
            hole.push(whole[k]);
            whole.splice(k + 1..k + 1, hole);
        }
        (spots, whole)
    }
}

/// At which side of a line a point is: more than nothing at its left.
fn side(a: Pt, b: Pt, p: Pt) -> f64 {
    across(b - a, p - a)
}

/// Whether the way from a corner to there starts inside, which is at the left of its lines.
fn is_between([before, at, after]: [Pt; 3], to: Pt) -> bool {
    let (left_of_before, left_of_after) = (side(before, at, to) > 0.0, side(at, after, to) > 0.0);
    if side(before, at, after) > 0.0 {
        left_of_before && left_of_after
    } else {
        left_of_before || left_of_after
    }
}

/// Whether two lines cross or touch, unless they have an end in common.
fn meets([a, b]: [Pt; 2], [c, d]: [Pt; 2]) -> bool {
    let is_apart = [c, d].iter().all(|p| *p != a && *p != b);
    is_apart && side(a, b, c) * side(a, b, d) <= 0.0 && side(c, d, a) * side(c, d, b) <= 0.0
}

/// Its front, its back and what's between them.
fn extrude(raw: &mut Raw, area: &Area, half: f64) {
    let (spots, whole) = area.joined();
    let from = raw.spots.len() as u32;
    let many = spots.len() as u32;
    let near = |y: f64| spots.iter().map(move |p| -> Spot { [p.x, y, p.y] });
    raw.spots.extend(near(half));
    raw.spots.extend(near(-half));
    raw.sides.push(whole.iter().map(|c| from + c).collect());
    raw.sides
        .push(whole.iter().rev().map(|c| from + many + c).collect());
    let mut first = from;
    for line in &area.lines {
        let long = line.len() as u32;
        for i in 0..long {
            let (a, b) = (first + i, first + (i + 1) % long);
            raw.sides.push(vec![a, b, b + many, a + many]);
        }
        first += long;
    }
}

/// What a 3D text says. Its solid is made when it's first asked for, and shared by its copies.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub(crate) struct Words {
    pub text: String,
    #[serde(skip)]
    form: OnceLock<Option<Arc<Form>>>,
}

impl Words {
    pub fn new(text: String) -> Self {
        Self {
            text,
            form: OnceLock::new(),
        }
    }

    /// `None` if there's nothing to see of it.
    pub fn form(&self) -> Option<&Form> {
        let make = || solid(&self.text).map(Arc::new);
        self.form.get_or_init(make).as_deref()
    }
}

impl PartialEq for Words {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_is_closed_and_has_no_lines_across_its_front() {
        let fonts: Vec<_> = FONTS.iter().map(|f| FontRef::new(f).unwrap()).collect();
        let first = fonts[0].charmap();
        let greek = ('Α'..='ώ').filter(|c| *c != '\u{3a2}');
        let letters = first.mappings().filter_map(|(c, _)| char::from_u32(c));
        let mut seen = 0;
        for letter in letters.chain(greek) {
            let (lines, _) = outline(&fonts, letter).unwrap();
            let areas = areas(lines);
            if areas.is_empty() {
                continue;
            }
            seen += 1;
            for area in areas {
                let mut raw = Raw::default();
                extrude(&mut raw, &area, 5.0);
                raw.unit = Some(1.0);
                let form = Form::of(raw).unwrap();
                assert!(form.sides().iter().all(|s| !s.is_sheet), "{letter:?}");
                let spots: Vec<Spot> = form.spots(0).collect();
                let mut front = 0.0;
                let mut lines = 0;
                for side in form.sides() {
                    let at: Vec<Pt> = side
                        .corners
                        .iter()
                        .map(|c| spots[*c as usize])
                        .map(|s| pt(s[0], s[2]))
                        .collect();
                    if side.corners.iter().all(|c| spots[*c as usize][1] > 0.0) {
                        front += inside(&at).abs();
                        lines += side.sharp.count_ones() as usize;
                    }
                }
                let should: f64 = area.lines.iter().map(|l| inside(l)).sum();
                assert!(
                    (front - should).abs() < should * 1e-3,
                    "{letter:?} {front} {should}"
                );
                // Each is around its outside or a hole.
                let around: usize = area.lines.iter().map(Vec::len).sum();
                assert!(lines <= around, "{letter:?} {lines} {around}");
            }
        }
        assert!(seen > 900, "{seen}");
    }

    #[test]
    fn a_long_text_keeps_its_corners() {
        let text = "@&8g%Q$".repeat(LONGEST / 7);
        let form = solid(&text).unwrap();
        assert!(form.sides().iter().all(|s| !s.is_sheet));
        // None of them is made coarser.
        assert!(form.sides().len() < crate::form::MOST_SIDES);
        assert!(solid("").is_none() && solid(" ").is_none());
    }
}
