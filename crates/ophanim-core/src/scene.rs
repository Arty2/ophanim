//! What hides what: things in the room and people are in front of what comes before them in the
//! drawing.

use std::collections::HashMap;

use crate::dash::Dash;
use crate::drawing::{Object, ObjectId, Shape, Style};
use crate::geom::{Bounds, Pt};
use crate::hand::Hand;
use crate::mesh::part_inside;
use crate::outline::is_in;

/// The shortest piece of a line that's kept, millimetres.
const SHORTEST: f64 = 1.0;
/// A line this little inside the edge of what hides it is still seen, millimetres: two that
/// stand side by side both keep theirs.
const EDGE: f64 = 0.05;
/// How many hiding pieces are looked at together.
const TOGETHER: usize = 16;

/// Something as it's seen.
#[derive(Debug)]
pub struct Seen<'a> {
    pub id: ObjectId,
    pub shape: &'a Shape,
    /// What it hides, in pieces without hollows that go round as a [`crate::outline::hull`]
    /// does.
    pub pieces: Vec<Vec<Pt>>,
    /// Whether what's hidden of it is shown nevertheless, dashed.
    pub is_ghost: bool,
    /// Whether there's paint on it, or it shows something, which is hidden too.
    pub is_painted: bool,
}

impl<'a> Seen<'a> {
    /// An object as it's drawn. What's faint hides nothing.
    pub fn of(o: &'a Object) -> Self {
        Self {
            id: o.id,
            shape: &o.shape,
            pieces: if o.traits.faded {
                Vec::new()
            } else {
                o.shape.pieces()
            },
            is_ghost: is_someone(&o.shape),
            is_painted: o.paint.is_some() || o.traits.joined.is_some(),
        }
    }
}

/// Whether it's someone, whose hidden parts show dashed.
fn is_someone(shape: &Shape) -> bool {
    match shape.model() {
        Some(model) => model.kind().is_someone(),
        None => shape.person().is_some(),
    }
}

/// What's left of something behind others.
#[derive(Debug, Clone, PartialEq)]
pub struct Covered {
    /// Its lines that are seen.
    pub shown: Shape,
    /// Those that aren't, if they're shown nevertheless.
    pub hidden: Option<Shape>,
    /// What's in front of it.
    by: Vec<(Bounds, Vec<Pt>)>,
}

impl Covered {
    /// The pieces that hide something on it, if it's painted or shows something.
    pub fn pieces(&self) -> impl Iterator<Item = &[Pt]> {
        self.by.iter().map(|(_, piece)| piece.as_slice())
    }

    /// Whether what's at `p` on it is hidden.
    pub fn hides(&self, p: Pt) -> bool {
        let at = Bounds::of(p, p);
        let mut by = self.by.iter().filter(|(b, _)| b.meets(&at, 0.0));
        by.any(|(_, piece)| is_in(piece, p))
    }
}

/// How wide a hidden line is, of the line it's of: thinner, as in an architect's drawing. So
/// its dashes are short enough to show behind something low.
const HIDDEN: f64 = 0.5;

/// How hidden parts are drawn, whatever the style.
pub fn ghost(style: Style) -> Style {
    Style {
        dash: Dash::Dashed,
        hand: Hand::Clean,
        width: style.width * HIDDEN,
        ..style
    }
}

/// Pieces that are near each other, with what's around them all.
struct Bunch<'a> {
    around: Bounds,
    pieces: Vec<(Bounds, &'a [Pt])>,
}

fn bunches(pieces: &[Vec<Pt>]) -> Vec<Bunch<'_>> {
    let pieces: Vec<_> = pieces
        .iter()
        .filter_map(|p| Some((Bounds::around(p.iter().copied())?, p.as_slice())))
        .collect();
    pieces
        .chunks(TOGETHER)
        .filter_map(|some| {
            let around = some.iter().map(|(b, _)| *b).reduce(Bounds::union)?;
            Some(Bunch {
                around,
                pieces: some.to_vec(),
            })
        })
        .collect()
}

/// Which of `things`, the nearest last, are hidden in part, and what's left of them. Pictures,
/// text, notes, screens and measures are never hidden.
pub fn cover(things: &[Seen<'_>]) -> HashMap<ObjectId, Covered> {
    let mut covered = HashMap::new();
    let mut hiding: Vec<Bunch<'_>> = Vec::new();
    for thing in things.iter().rev() {
        let is_drawn = !matches!(
            thing.shape,
            Shape::Picture { .. }
                | Shape::Text { .. }
                | Shape::Screen { .. }
                | Shape::Measure { .. }
                | Shape::Note { .. }
        );
        if is_drawn && !hiding.is_empty() {
            let bounds = thing.shape.drawn();
            let near: Vec<_> = hiding
                .iter()
                .filter(|h| h.around.meets(&bounds, EDGE))
                .flat_map(|h| &h.pieces)
                .filter(|(b, _)| b.meets(&bounds, EDGE))
                .collect();
            if let Some(left) = left_of(thing, &near) {
                covered.insert(thing.id, left);
            }
        }
        hiding.extend(bunches(&thing.pieces));
    }
    covered
}

/// `None` if nothing hides any of it.
fn left_of(thing: &Seen<'_>, near: &[&(Bounds, &[Pt])]) -> Option<Covered> {
    if near.is_empty() {
        return None;
    }
    let lines = thing.shape.lines();
    let (mut shown, mut hidden) = (Vec::new(), Vec::new());
    for line in &lines {
        divide(line, near, &mut shown, &mut hidden);
    }
    if hidden.is_empty() && !thing.is_painted {
        return None;
    }
    let is_ghost = thing.is_ghost && !hidden.is_empty();
    let by = near.iter().filter(|_| thing.is_painted);
    Some(Covered {
        shown: Shape::Figure { lines: shown },
        hidden: is_ghost.then_some(Shape::Figure { lines: hidden }),
        by: by.map(|(b, piece)| (*b, piece.to_vec())).collect(),
    })
}

/// Divides a line into the parts that are seen and those that aren't.
fn divide(
    line: &[Pt],
    near: &[&(Bounds, &[Pt])],
    shown: &mut Vec<Vec<Pt>>,
    hidden: &mut Vec<Vec<Pt>>,
) {
    // Whether each part of it is hidden, one after the other.
    let mut parts: Vec<(bool, Vec<Pt>)> = Vec::new();
    let mut go = |is_hidden: bool, a: Pt, b: Pt| match parts.last_mut() {
        Some((is, part)) if *is == is_hidden => part.push(b),
        _ => parts.push((is_hidden, vec![a, b])),
    };
    let mut inside: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for w in line.windows(2) {
        let [p, q] = [w[0], w[1]];
        let (around, long) = (Bounds::of(p, q), p.dist(q));
        if long == 0.0 {
            continue;
        }
        inside.clear();
        // Those it only runs along the edge of, by the side they're on.
        let mut beside: [Vec<[f64; 2]>; 2] = Default::default();
        for (_, piece) in near.iter().filter(|(b, _)| b.meets(&around, EDGE)) {
            let Some((first, last)) = part_inside(p, q, piece, EDGE) else {
                continue;
            };
            if let Some((start, end)) = part_inside(p, q, piece, -EDGE) {
                inside.push(([start, end], [first, last]));
            } else if (last - first) * long > SHORTEST {
                let d = q - p;
                let side: f64 = piece
                    .iter()
                    .map(|c| d.x * (c.y - p.y) - d.y * (c.x - p.x))
                    .sum();
                beside[usize::from(side > 0.0)].push([first, last]);
            }
        }
        // Between two of them it's behind both.
        for [a, b] in &beside[0] {
            for [c, d] in &beside[1] {
                let both = [a.max(*c), b.min(*d)];
                if both[0] < both[1] {
                    inside.push((both, both));
                }
            }
        }
        inside.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        // Two pieces that meet each leave out a little beside their common edge: much of a line
        // that's nearly along it. There's none between them once both are a hair larger.
        let gap = SHORTEST / long;
        let (mut from, mut closes) = (0.0, 0.0_f64);
        for ([start, end], [first, last]) in &inside {
            let (start, mut end) = (*start, *end);
            let is_seam = from > 0.0 && *first <= closes;
            closes = closes.max(*last);
            if end <= from {
                continue;
            }
            let start = if start - from > gap && !is_seam {
                start
            } else {
                from
            };
            if 1.0 - end <= gap {
                end = 1.0;
            }
            if start > from {
                go(false, p.lerp(q, from), p.lerp(q, start));
            }
            go(true, p.lerp(q, start), p.lerp(q, end));
            from = end;
        }
        if from < 1.0 {
            go(false, p.lerp(q, from), q);
        }
    }
    let is_closed = line.len() > 2 && line.first() == line.last();
    if is_closed && parts.len() > 1 && parts.first().map(|p| p.0) == parts.last().map(|p| p.0) {
        // Where it starts is no end.
        if let Some((_, end)) = parts.pop() {
            let start = std::mem::replace(&mut parts[0].1, end);
            parts[0].1.extend(start.into_iter().skip(1));
        }
    }
    for (is_hidden, part) in parts {
        if is_hidden { &mut *hidden } else { &mut *shown }.push(part);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::{Drawing, Rgb};
    use crate::eye::Eye;
    use crate::geom::pt;
    use crate::mesh::View;
    use crate::model::{Kind, Model};

    const STYLE: Style = Style {
        color: Rgb::WHITE,
        width: 5.0,
        dash: Dash::Solid,
        hand: Hand::Clean,
    };

    fn long(shape: &Shape) -> f64 {
        let lines = shape.lines();
        let of = |l: &Vec<Pt>| l.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>();
        lines.iter().map(of).sum()
    }

    fn covers(shapes: Vec<Shape>) -> (Vec<ObjectId>, HashMap<ObjectId, Covered>) {
        let mut d = Drawing::default();
        let ids = shapes.into_iter().map(|s| d.add(STYLE, s)).collect();
        let seen: Vec<_> = d.objects().iter().map(|o| Seen::of(o)).collect();
        (ids, cover(&seen))
    }

    fn model(kind: Kind, view: View, x: f64) -> Shape {
        Shape::Model(Model::new(kind, view, pt(x, 0.0), 0))
    }

    #[test]
    fn a_riser_hides_what_is_behind_it() {
        let line = Shape::Line {
            a: pt(-1000.0, -220.0),
            b: pt(1000.0, -220.0),
        };
        let (ids, covered) = covers(vec![line, model(Kind::Riser, View::Front, 0.0)]);
        let left = &covered[&ids[0]];
        assert_eq!(left.shown.lines().len(), 2);
        assert!((long(&left.shown) - 1000.0).abs() < 1.0, "{left:?}");
        // It's no one, so nothing shows what's hidden.
        assert_eq!(left.hidden, None);
        assert!(!covered.contains_key(&ids[1]));
    }

    #[test]
    fn what_leans_out_in_perspective_is_hidden_there_too() {
        let table = Model::new(Kind::Table, View::Front, pt(3000.0, 0.0), 0);
        let leaning = Shape::Model(table.eyed(Some(Eye::flat(0.0, crate::eye::Held::default()))));
        let (plain, drawn) = (leaning.bounds(), leaning.drawn());
        assert!(drawn.min.x < plain.min.x - 50.0);
        // Before only what leans out.
        let before = Shape::Rect {
            a: drawn.min - pt(100.0, 100.0),
            b: pt(plain.min.x - 10.0, 0.0),
            turn: 0.0,
        };
        let mut d = Drawing::default();
        let table = d.add(STYLE, leaning);
        d.add(STYLE, before);
        let mut seen: Vec<_> = d.objects().iter().map(|o| Seen::of(o)).collect();
        // As something solid hides it.
        seen[1].pieces = seen[1].shape.lines();
        assert!(cover(&seen).contains_key(&table));
        let all = crate::export::area(&d, crate::units::Unit::Mm).unwrap();
        assert!(all.min.x < drawn.min.x);
    }

    #[test]
    fn someone_behind_a_sofa_is_dashed_there() {
        for view in [View::Front, View::Above] {
            let person = model(Kind::Person, view, 0.0);
            let whole = long(&person);
            let (ids, covered) = covers(vec![person, model(Kind::Sofa, view, 0.0)]);
            let left = &covered[&ids[0]];
            let hidden = left.hidden.as_ref().map_or(0.0, long);
            assert!(hidden > 300.0, "{hidden}");
            let all = long(&left.shown) + hidden;
            assert!((all - whole).abs() < whole * 0.001, "{all} {whole}");
        }
    }

    #[test]
    fn someone_before_a_shelf_hides_it() {
        let (ids, covered) = covers(vec![
            model(Kind::Shelf, View::Front, 0.0),
            model(Kind::Person, View::Front, 0.0),
        ]);
        assert!(covered[&ids[0]].hidden.is_none());
        assert_eq!(covered.len(), 1);
    }

    #[test]
    fn those_side_by_side_keep_their_edges() {
        let wide = Kind::Riser.size()[0];
        let (_, covered) = covers(vec![
            model(Kind::Riser, View::Front, 0.0),
            model(Kind::Riser, View::Front, wide),
        ]);
        assert!(covered.is_empty(), "{covered:?}");
    }

    #[test]
    fn nothing_shows_through_the_seams_of_what_is_round() {
        // Up and down behind a ball, and nearly so.
        for i in 0..97 {
            let x = -100.0 + f64::from(i) * 2.0;
            for aside in [0.0, 0.7, 3.0] {
                let line = Shape::Line {
                    a: pt(x, -500.0),
                    b: pt(x + aside, 0.0),
                };
                let ball = Model::new(Kind::Ball, View::Front, pt(0.0, 0.0), 0);
                let (ids, covered) = covers(vec![line, Shape::Model(ball)]);
                let shown = covered[&ids[0]].shown.lines();
                // Above it, and at most under it.
                assert!(shown.len() <= 2, "{x} {aside}: {shown:?}");
            }
        }
    }
}
