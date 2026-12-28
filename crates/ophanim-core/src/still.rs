//! People, animals and trees that are only drawn, from the sides, from behind and
//! isometrically: out of the joints that whoever moves has. From the front they're as they're
//! drawn by hand, and turned a little from there they're on their way to that.

use crate::beast;
use crate::body::{self, Limbs, Pose};
use crate::build::{Build, CHILD};
use crate::figure::figure;
use crate::front::{self, Numbered, TALL};
use crate::furniture;
use crate::geom::{Bounds, Pt, pt};
use crate::grown;
use crate::model::Kind;
use crate::outline::outline;
use crate::sight::Sight;
use crate::solid::Layer;

/// How something looks from a side: down the page from the middle of its foot, centimetres.
#[derive(Debug, Clone, Default)]
pub(crate) struct Still {
    pub(crate) lines: Vec<Vec<Pt>>,
    /// Its parts, the farthest first, and how near each is.
    pub(crate) layers: Vec<Layer>,
}

impl Still {
    /// Puts something in their hand, so near: before them, or behind them if they look away.
    pub(crate) fn add_beside(&mut self, pieces: Vec<Vec<Pt>>, near: f64) {
        let layer = Layer {
            pieces,
            near,
            deep: 0.01,
        };
        let at = if near < 0.0 { 0 } else { self.layers.len() };
        self.layers.insert(at, layer);
        let all: Vec<_> = self.layers.iter().map(|l| l.pieces.clone()).collect();
        self.lines = outline(&all);
    }
}

/// How far each arm and each leg is from their middle, and how thick those and the body are to
/// each side, parts of their height.
const ARM: [f64; 2] = [0.17, 0.03];
const LEG: [f64; 2] = [0.075, 0.05];
const BODY: f64 = 0.08;
/// The child that's drawn: sturdier than one who walks about, with a larger head.
const SMALL: Build = Build {
    limbs: 1.4,
    waist: 1.3,
    hips: 1.1,
    ..CHILD
};
const LARGER: f64 = 1.18;
/// `None` for what's made of solids.
pub(crate) fn still(kind: Kind, number: u64, sight: Sight) -> Option<Still> {
    let front = furniture::front(kind, number)?;
    let front = Bounds::around(front.lines.iter().flatten().copied())?;
    let mut still = match kind {
        Kind::Person | Kind::Sitting => figure(kind, sight)?,
        Kind::Child => {
            let drawn = front::child_pieces(furniture::CHILD);
            someone(Pose::looking_up(), &SMALL, sight, drawn)
        }
        Kind::Tree => tree(number, sight),
        _ => animal(kind, sight)?,
    };
    // They're made about a middle of their own, and stand where they do from the front.
    let own = match kind {
        Kind::Cat | Kind::Dog => beast::middle(kind)?,
        _ => 0.0,
    };
    let mut by = sight.at(own - front.center().x, -front.min.y, 0.0);
    if sight.is_level() {
        // However its feet are turned, they're on the floor.
        let points = still.lines.iter().flatten();
        by.y = -points.map(|p| p.y).reduce(f64::min)?;
    }
    let k = sight.scale();
    let place = |p: Pt| {
        let p = (p + by) * k;
        pt(p.x, -p.y)
    };
    for p in still.lines.iter_mut().flatten() {
        *p = place(*p);
    }
    for layer in &mut still.layers {
        for p in layer.pieces.iter_mut().flatten() {
            *p = place(*p);
        }
        // They go round the other way now.
        layer.pieces.iter_mut().for_each(|piece| piece.reverse());
        layer.near *= k;
        layer.deep *= k;
    }
    Some(still)
}

/// A limb or more, still to be ordered.
struct Part {
    pieces: Vec<Vec<Pt>>,
    /// To their left and ahead of them, parts of their height.
    at: [f64; 2],
    deep: f64,
}

/// A person this large and so far forward, from their own middle.
struct Placed {
    high: f64,
    at: Pt,
}

impl Placed {
    fn layer(&self, part: Part, sight: Sight) -> Layer {
        let [left, ahead] = part.at;
        let mut pieces = part.pieces;
        for p in pieces.iter_mut().flatten() {
            *p = *p * self.high + self.at;
        }
        Layer {
            pieces,
            near: sight.see(left, 0.0, ahead).1 * self.high,
            deep: part.deep * self.high,
        }
    }
}

fn arm(i: usize, pieces: Vec<Vec<Pt>>, ahead: f64) -> Part {
    let way = [-1.0, 1.0][i];
    Part {
        pieces,
        at: [ARM[0] * way, ahead],
        deep: ARM[1],
    }
}

fn leg(i: usize, pieces: Vec<Vec<Pt>>, ahead: f64) -> Part {
    let way = [-1.0, 1.0][i];
    Part {
        pieces,
        at: [LEG[0] * way, ahead],
        deep: LEG[1],
    }
}

fn body(pieces: Vec<Vec<Pt>>) -> Part {
    Part {
        pieces,
        at: [0.0; 2],
        deep: BODY,
    }
}

/// How much one sees of their side, from the left if it's less than 0, and of their front.
fn sides(sight: Sight) -> (f64, f64) {
    let (sin, cos) = sight.turn().to_radians().sin_cos();
    (-sin, cos)
}

/// Someone who stands.
fn someone(pose: Pose, build: &Build, sight: Sight, drawn: Vec<Numbered>) -> Still {
    let mut limbs = pose.limbs(sight, 0.0, None, build);
    let head = &mut limbs.head;
    if *build == SMALL {
        // They're no taller by that.
        let points = head.iter().flatten().copied();
        let top = points
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap_or_default();
        for p in head.iter_mut().flatten() {
            *p = top + (*p - top) * LARGER;
        }
    }
    assembled(limbs, sight, TALL * build.tall, Some(drawn))
}

/// Someone so high out of their limbs, on their way to how they're `drawn` from the front.
pub(crate) fn assembled(
    limbs: Limbs,
    sight: Sight,
    high: f64,
    drawn: Option<Vec<Numbered>>,
) -> Still {
    let (side, front) = sides(sight);
    let Limbs {
        trunk: mut whole,
        mut head,
        mut legs,
        mut arms,
        shoulders,
        ..
    } = limbs;
    let placed = Placed {
        high,
        at: Pt::default(),
    };
    let is_apart = side.abs() >= body::APART;
    let near = usize::from(side < 0.0);
    if sight.is_level() {
        whole.append(&mut head);
    }
    let mut parts = Vec::new();
    if is_apart {
        whole.append(&mut legs[near]);
        parts.push(arm(1 - near, std::mem::take(&mut arms[1 - near]), 0.0));
        parts.push(leg(1 - near, std::mem::take(&mut legs[1 - near]), 0.0));
    } else {
        // In the order in which they become the drawing.
        let [right, left] = &mut arms;
        for limb in legs.iter_mut().chain([left, right]) {
            whole.append(limb);
        }
        if let Some(drawn) = drawn.filter(|_| sight.is_level()) {
            // On their way to how they're drawn.
            let part = 1.0 - body::eased(side.abs() / body::APART);
            whole = body::toward_drawn(&whole, drawn, placed.high, part, front < 0.0);
        }
    }
    parts.push(body(whole));
    if !head.is_empty() {
        parts.push(body(head));
    }
    if is_apart {
        parts.push(arm(near, std::mem::take(&mut arms[near]), 0.0));
    }
    let layers: Vec<_> = parts.into_iter().map(|p| placed.layer(p, sight)).collect();
    let pieces: Vec<_> = layers.iter().map(|l| l.pieces.clone()).collect();
    let mut lines = outline(&pieces);
    if is_apart {
        lines = body::opened_at(lines, shoulders[near] * placed.high, placed.high);
    }
    Still { lines, layers }
}

fn animal(kind: Kind, sight: Sight) -> Option<Still> {
    let seen = beast::still(kind, sight)?;
    let deep = furniture::deep(kind)? / 2.0;
    let middle = pt(beast::middle(kind)?, 0.0);
    let mut still = Still {
        lines: seen.lines,
        layers: Vec::new(),
    };
    for part in seen.parts {
        still.layers.push(Layer {
            pieces: part.pieces,
            near: part.near,
            deep,
        });
    }
    let pieces = still.layers.iter_mut().flat_map(|l| &mut l.pieces);
    for p in still.lines.iter_mut().chain(pieces).flatten() {
        *p = *p - middle;
    }
    Some(still)
}

fn tree(number: u64, sight: Sight) -> Still {
    let grown = grown::tree_from(number, sight);
    Still {
        lines: furniture::open_below(&grown.lines),
        layers: vec![Layer {
            pieces: grown.pieces,
            near: 0.0,
            deep: 0.0,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::Shape;
    use crate::mesh::View;
    use crate::model::Model;

    const ALL: [Kind; 6] = [
        Kind::Person,
        Kind::Child,
        Kind::Sitting,
        Kind::Cat,
        Kind::Dog,
        Kind::Tree,
    ];

    fn frame(kind: Kind, view: View, yaw: f64) -> Bounds {
        Model::new(kind, view, Pt::default(), 1).spun(yaw).frame()
    }

    #[test]
    fn nothing_jumps_while_it_is_turned_round() {
        for kind in ALL {
            let high = kind.size()[2];
            for view in [View::Front, View::Isometric] {
                let mut was = frame(kind, view, 0.0);
                for yaw in 1..=360 {
                    let is = frame(kind, view, f64::from(yaw));
                    let far = is.min.dist(was.min).max(is.max.dist(was.max));
                    assert!(far < 0.045 * high, "{kind:?} {view:?} {yaw}: {far}");
                    was = is;
                }
            }
        }
    }

    #[test]
    fn everyone_is_as_high_from_every_side() {
        for kind in ALL {
            let front = frame(kind, View::Front, 0.0);
            for view in [View::Left, View::Back, View::Right] {
                let is = frame(kind, view, 0.0);
                assert!(is.max.y.abs() < 1e-6, "{kind:?} {view:?}");
                let off = is.height() / front.height();
                assert!((0.96..1.04).contains(&off), "{kind:?} {view:?}: {off}");
            }
        }
    }

    #[test]
    fn a_person_is_narrow_from_the_side_and_the_hand_they_raise_stays_theirs() {
        let wide = |view| frame(Kind::Person, view, 0.0).width();
        for view in [View::Left, View::Right] {
            assert!((200.0..500.0).contains(&wide(view)), "{}", wide(view));
        }
        assert!((wide(View::Front) - wide(View::Back)).abs() < 1.0);
        // The highest of it is to the right from the front, and to the left from behind.
        let hand = |view, yaw| {
            let model = Model::new(Kind::Person, view, Pt::default(), 0).spun(yaw);
            let lines = Shape::Model(model).lines().concat();
            lines
                .into_iter()
                .min_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap()
                .x
        };
        assert!(hand(View::Front, 0.0) > 100.0 && hand(View::Front, 30.0) > 100.0);
        assert!(hand(View::Back, 0.0) < -100.0 && hand(View::Front, 150.0) < -100.0);
    }

    #[test]
    fn a_mirror_shows_one_that_is_turned_the_other_way() {
        for kind in ALL {
            for (view, yaw) in [(View::Front, 40.0), (View::Isometric, 100.0)] {
                let model = Model::new(kind, view, Pt::default(), 2).spun(yaw);
                let sides = |model: &Model| {
                    let b = model.frame();
                    [b.min.x, b.max.x, b.min.y, b.max.y]
                };
                let [left, right, top, low] = sides(&model);
                let is = sides(&model.flipped(false, Pt::default()));
                for (a, b) in is.into_iter().zip([-right, -left, top, low]) {
                    assert!((a - b).abs() < 1e-6, "{kind:?} {view:?}");
                }
            }
        }
    }

    #[test]
    fn who_sits_has_their_own_chair_under_them_from_every_side() {
        for view in [View::Left, View::Right, View::Isometric] {
            for yaw in [0.0, 50.0, 200.0] {
                let sitter = Model::new(Kind::Sitting, view, Pt::default(), 0).spun(yaw);
                let chair = sitter.emptied().unwrap();
                let points = Shape::Model(sitter).lines().concat();
                // Its legs are there, where they are without them.
                let feet = Shape::Model(chair).bounds();
                let low = points.iter().any(|p| (p.y - feet.max.y).abs() < 1.0);
                let aside = points
                    .iter()
                    .any(|p| (p.x - feet.min.x).abs() < 1.0 || (p.x - feet.max.x).abs() < 1.0);
                assert!(low && aside, "{view:?} {yaw}");
            }
        }
    }
}
