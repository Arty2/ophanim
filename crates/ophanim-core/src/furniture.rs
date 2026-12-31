//! How the things in the room are made, in centimetres: x to the right, y towards who looks
//! at the wall, z up, as they stand before they're turned.

use crate::beast;
use crate::body::mix;
use crate::build::{Build, DRAWN};
use crate::form::glb::{About, Turn};
use crate::front;
use crate::geom::{Bounds, Pt, pt};
use crate::grown::{self, Chance, Grown};
use crate::made::{self, State};
use crate::mesh::{Mesh, Spot, arc};
use crate::model::Kind;
use crate::outline::{outline, triangles, without_specks};
use crate::symbol::Symbol;

/// How far a lift goes, centimetres, and how high the middle of its screen is below: Vogel's
/// RISE 5205.
pub(crate) const LIFTS: f64 = 98.0;
const LOWEST: f64 = 89.4;
/// The screens the trolley comes with: inches across, then wide, high and deep. An 85″ Sony
/// Bravia, and a 75″ one (FW-75BZ35L).
const SCREENS: [(u32, [f64; 3]); 2] = [(85, [189.1, 108.5, 5.9]), (75, [168.6, 96.9, 7.2])];
/// Of the edge around what they show.
const EDGE: f64 = 1.3;
/// How high the top of the trolley's foot is: a screen on its lift stays above it.
const TROLLEY_FOOT: f64 = 18.8;
/// Where the back of the trolley's screen is.
const MOUNT: f64 = -2.4;
/// A Samsung UD46C: wide, high and deep.
const WALL_SCREEN: [f64; 3] = [102.37, 57.83, 9.55];
/// Of the edge around what that shows, which is 101.8 × 57.3.
const WALL_EDGE: f64 = 0.28;
/// How wide a door's frame is, and how high the leaf in it.
pub(crate) const DOOR_FRAME: f64 = 4.0;
pub(crate) const DOOR_LEAF: f64 = 210.0 - DOOR_FRAME;

/// How high the axles of the car's wheels are, of its height.
pub(crate) const CAR_AXLE: f64 = 28.0 / 137.0;

/// Something drawn as it's seen from the front and from above, rather than made of solids.
/// Centimetres, down the page as all lines are seen.
#[derive(Debug, Clone)]
pub(crate) struct Cutout {
    pub(crate) front: Grown,
    pub(crate) above: Grown,
    /// What of it a small map shows besides its outline, from above.
    pub(crate) marks: Vec<Vec<Pt>>,
}

/// A child with one hand up, in the manner of the grown person.
pub(crate) const CHILD: &[(f64, f64)] = &[
    (0.5, 50.0),
    (-2.0, 30.0),
    (-5.0, 8.0),
    (-3.0, 3.0),
    (-3.0, 0.0),
    (-18.0, 0.0),
    (-18.0, 3.0),
    (-11.0, 8.0),
    (-12.0, 29.0),
    (-12.5, 46.0),
    (-12.0, 58.0),
    (-10.0, 70.0),
    (-13.0, 84.0),
    (-18.0, 72.0),
    (-20.0, 58.0),
    (-18.0, 50.0),
    (-22.0, 43.0),
    (-27.0, 48.0),
    (-27.0, 60.0),
    (-24.0, 76.0),
    (-20.0, 89.0),
    (-14.0, 94.0),
    (-4.0, 97.0),
    (-4.0, 100.0),
    (-8.0, 103.5),
    (-9.2, 112.0),
    (-7.5, 119.5),
    (2.0, 122.0),
    (8.5, 118.0),
    (9.7, 109.5),
    (8.0, 103.0),
    (4.0, 100.0),
    (4.0, 97.0),
    (13.0, 95.0),
    (21.0, 90.0),
    (28.0, 82.0),
    (33.0, 93.0),
    (31.8, 101.0),
    (35.0, 107.5),
    (38.5, 103.6),
    (39.0, 92.0),
    (34.0, 75.0),
    (28.0, 71.0),
    (14.0, 81.0),
    (11.0, 70.0),
    (13.0, 57.0),
    (14.5, 44.0),
    (17.0, 27.0),
    (17.0, 9.0),
    (28.0, 3.0),
    (28.0, 0.0),
    (11.0, 0.0),
    (11.0, 8.0),
    (9.0, 28.0),
    (0.5, 50.0),
];

/// Down the page, with its foot at zero and its middle too; from above, only the middle.
fn placed(mut grown: Grown, is_above: bool) -> Grown {
    if let Some(b) = Bounds::around(grown.lines.iter().flatten().copied()) {
        let foot = if is_above { b.center().y } else { b.min.y };
        for p in grown.lines.iter_mut().flatten() {
            *p = pt(p.x - b.center().x, foot - p.y);
        }
        for piece in &mut grown.pieces {
            for p in piece.iter_mut() {
                *p = pt(p.x - b.center().x, foot - p.y);
            }
            // They go round the other way now.
            piece.reverse();
        }
    }
    grown
}

/// Lines that hide what's inside those that are closed.
fn hiding(lines: Vec<Vec<Pt>>) -> Grown {
    let closed = lines.iter().filter(|l| l.first() == l.last());
    let pieces = closed.flat_map(|l| triangles(l)).collect();
    Grown { lines, pieces }
}

/// The two drawings of what has them.
pub(crate) fn is_cutout(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Person | Kind::Sitting | Kind::Child | Kind::Cat | Kind::Dog | Kind::Tree
    )
}

/// What has one as it's drawn from the front, up the page from where it's made; from there
/// it's never drawn otherwise.
pub(crate) fn front(kind: Kind, number: u64) -> Option<Grown> {
    let symbol = |symbol: Symbol| {
        let mut lines = symbol.lines(symbol.standing_at(0.0));
        for p in lines.iter_mut().flatten() {
            *p = pt(p.x, -p.y) * 0.1;
        }
        hiding(lines)
    };
    let is_child = kind == Kind::Child;
    let build = Build::drawn(is_child, number);
    match kind {
        Kind::Person if build == DRAWN => Some(symbol(Symbol::Person)),
        Kind::Person | Kind::Child => {
            let k = if is_child { 1.0 } else { build.tall };
            let mut pieces: Vec<_> = front::drawn_pieces(is_child, &build)
                .into_iter()
                .map(|(_, piece)| piece)
                .collect();
            for p in pieces.iter_mut().flatten() {
                *p = *p * k;
            }
            let lines = without_specks(outline(&[pieces.clone()]), k);
            Some(Grown { lines, pieces })
        }
        Kind::Sitting => Some(symbol(Symbol::Sitting)),
        Kind::Cat | Kind::Dog => beast::standing(kind),
        Kind::Tree => {
            let mut front = grown::tree(number);
            front.lines = open_below(&front.lines);
            Some(front)
        }
        _ => None,
    }
}

/// How deep an animal is, centimetres.
pub(crate) fn deep(kind: Kind) -> Option<f64> {
    Some(Bounds::around(cutout(kind, 0)?.above.lines.into_iter().flatten())?.height())
}

pub(crate) fn cutout(kind: Kind, number: u64) -> Option<Cutout> {
    let front = front(kind, number)?;
    let above = match kind {
        Kind::Person => grown::person_above(),
        Kind::Sitting => grown::sitting_above(),
        Kind::Child => grown::child_above(),
        Kind::Cat => grown::cat_above(),
        Kind::Dog => grown::dog_above(),
        _ => {
            let mut above = grown::tree_above(number);
            // As wide from above as from the front.
            let wide = |lines: &[Vec<Pt>]| {
                let around = Bounds::around(lines.iter().flatten().copied());
                around.map_or(1.0, |b| b.width())
            };
            let k = wide(&front.lines) / wide(&above.lines);
            for p in above.lines.iter_mut().chain(&mut above.pieces).flatten() {
                *p = *p * k;
            }
            above
        }
    };
    // Marked in the same coordinates as it's drawn in, so it's placed with it.
    let lines = above.lines.len();
    let mut above = above;
    above.lines.extend(grown::head_above(kind));
    if matches!(kind, Kind::Person | Kind::Child) {
        let (build, usual) = (
            Build::drawn(kind == Kind::Child, number),
            Build::drawn(kind == Kind::Child, 0),
        );
        let tall = build.tall / usual.tall;
        let wide = tall * mix(1.0, build.shoulders / usual.shoulders, 0.7);
        let deep = tall * mix(1.0, build.waist / usual.waist, 0.4);
        for p in above.lines.iter_mut().chain(&mut above.pieces).flatten() {
            *p = pt(p.x * wide, p.y * deep);
        }
    }
    let mut above = placed(above, true);
    let marks = above.lines.split_off(lines);
    Some(Cutout {
        front: placed(front, false),
        above,
        marks,
    })
}

/// A trunk grows out of the floor: without the line along it.
pub(crate) fn open_below(lines: &[Vec<Pt>]) -> Vec<Vec<Pt>> {
    let low = lines.iter().flatten().map(|p| p.y).fold(f64::MAX, f64::min);
    let is_low = |w: &[Pt]| w.iter().all(|p| p.y < low + 0.5);
    let mut open = Vec::with_capacity(lines.len());
    for line in lines {
        let mut parts: Vec<Vec<Pt>> = vec![Vec::new()];
        for w in line.windows(2) {
            if is_low(w) {
                parts.push(Vec::new());
            } else if let Some(part) = parts.last_mut() {
                if part.is_empty() {
                    part.push(w[0]);
                }
                part.push(w[1]);
            }
        }
        // Where it began is no end, if it was closed.
        if parts.len() > 1 && line.first() == line.last() {
            let begins = parts.remove(0);
            if let Some(last) = parts.last_mut() {
                last.extend(begins.into_iter().skip(usize::from(!last.is_empty())));
            }
        }
        open.extend(parts.into_iter().filter(|p| p.len() > 1));
    }
    open
}

/// A thing made of solids, most from a file of their own: a monitor lifted by `state` of 1, a fan with its blades or a car with
/// its wheels turned by so many degrees, a movable wall with so many of its ends open. The number tells one plant from another.
pub(crate) fn build(m: &mut Mesh, kind: Kind, state: f64, number: u64) {
    match kind {
        Kind::Person
        | Kind::Sitting
        | Kind::Child
        | Kind::Cat
        | Kind::Dog
        | Kind::Tree
        | Kind::Form
        | Kind::Text => {}
        Kind::Strelitzia => strelitzia(m, number),
        Kind::Monstera => monstera(m, number),
        Kind::Monitor | Kind::WallMonitor => monitor(m, kind, state, false, number),
        // From none to both.
        Kind::Wall => made::wall(m, state as u8),
        Kind::Fan | Kind::Car => moved(m, kind, (state / 360.0).rem_euclid(1.0)),
        Kind::Stand => moved(m, kind, state),
        Kind::Block => m.block([-50.0, 50.0], [-50.0, 50.0], [0.0, 100.0]),
        Kind::Cylinder => m.round(0.0, 0.0, 48, &[(50.0, 0.0, true), (50.0, 100.0, true)]),
        Kind::Roll => m.wheel([0.0, 0.0, 50.0], 50.0, 100.0),
        // All else stands still.
        _ => moved(m, kind, 0.0),
    }
}

/// What's made in a file, so far through its animation.
fn moved(m: &mut Mesh, kind: Kind, at: f64) {
    let state = State {
        at,
        ..State::default()
    };
    made::build(m, kind, state);
}

/// How far what turns on a bicycle has turned, degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Ridden {
    /// Forward.
    pub wheels: f64,
    /// Forward, from where they are in the file.
    pub cranks: f64,
    /// Toward the side that's near before it's turned.
    pub steering: f64,
}

/// A bicycle as it's ridden. Its pedals stay level.
pub(crate) fn bicycle(m: &mut Mesh, ridden: Ridden) {
    let turn = |name, about, by| Turn { name, about, by };
    let turns = [
        turn("wheel-rear", About::Near, -ridden.wheels),
        turn("wheel-front", About::Near, -ridden.wheels),
        turn("cranks", About::Near, -ridden.cranks),
        turn("pedal-left", About::Near, ridden.cranks),
        turn("pedal-right", About::Near, ridden.cranks),
        turn("steering", About::Up, -ridden.steering),
    ];
    let state = State {
        turns: &turns,
        ..State::default()
    };
    made::build(m, Kind::Bicycle, state);
}

/// The lines that say what it is on a small map, besides its outline, from above: x and y. What
/// isn't named here is known by its outline, or drawn with a [`Cutout`].
pub(crate) fn marks(kind: Kind) -> Vec<Vec<(f64, f64)>> {
    let frame =
        |[x, to]: [f64; 2], [y, low]: [f64; 2]| vec![(x, y), (to, y), (to, low), (x, low), (x, y)];
    let across = |x: f64, half: f64| vec![(x, -half), (x, half)];
    match kind {
        // The windows, and the roof between them.
        Kind::Car => vec![
            frame([112.0, 345.0], [-68.0, 68.0]),
            across(162.0, 68.0),
            across(288.0, 68.0),
            across(9.0, 64.0),
        ],
        Kind::Chair => vec![across(9.0, 25.0)],
        Kind::StackingChair => vec![vec![
            (4.0, -24.0),
            (10.0, -18.0),
            (11.0, 0.0),
            (10.0, 18.0),
            (4.0, 24.0),
        ]],
        Kind::Lounge => vec![vec![
            (-25.0, 12.0),
            (-25.0, -6.0),
            (-16.0, -20.0),
            (0.0, -24.0),
            (16.0, -20.0),
            (25.0, -6.0),
            (25.0, 12.0),
        ]],
        // The back they lean on, and between the two seats.
        Kind::InoxChair => vec![vec![(-31.5, -30.0), (31.5, -30.0)]],
        Kind::Sofa => vec![vec![(-95.0, -30.0), (95.0, -30.0)], across(0.0, 40.0)],
        Kind::Bed => vec![frame([18.0, 58.0], [-31.0, 31.0])],
        // Its two doors.
        Kind::Shelf => vec![
            vec![(0.0, 25.0), (110.0, 25.0)],
            vec![(55.0, 25.0), (55.0, 33.0)],
        ],
        Kind::Fan => vec![frame([-22.0, 22.0], [2.0, 14.0])],
        Kind::Steps => vec![across(20.5, 24.0), across(41.0, 24.0)],
        // The canvas on it.
        Kind::Easel => vec![frame([-HALF_CANVAS, HALF_CANVAS], [-6.0, 14.0])],
        // The tilted plate, as seen from above.
        Kind::Stand => {
            let half_d = STAND_PLATE[1] * 0.5 * STAND_TILT.to_radians().cos();
            vec![frame(
                [-STAND_PLATE[0] * 0.5, STAND_PLATE[0] * 0.5],
                [-half_d, half_d],
            )]
        }
        _ => Vec::new(),
    }
}

/// How many ends a movable wall has.
pub(crate) const WALL_ENDS: u8 = 2;

/// The top of the sofa's back, on which a cat can be: from which x to which, how near and how high.
pub(crate) const SOFA_BACK: ([f64; 2], f64, f64) = ([-95.0, 95.0], -40.0, 83.6);

/// How high one sits on [`inox`]'s cushions.
pub(crate) const INOX_SEAT: f64 = 38.0;

/// How high that is.
pub(crate) const POT: f64 = 45.0;

/// The round pot both plants stand in, and the earth in it.
fn pot(m: &mut Mesh) {
    m.round(0.0, 0.0, 48, &[(25.0, 0.0, true), (25.0, POT, true)]);
    let earth = m.ring([0.0, 0.0, POT + 0.05], 23.0, 48);
    m.wire(earth.into_iter().cycle().take(49).collect::<Vec<_>>());
}

/// Which way a leaf goes, degrees, how far out and how high its stem ends, and how long it is.
type Leaf = (f64, f64, f64, f64);
/// How steeply a leaf leaves its stem, and how much further down it points at its end, radians.
type Bend = [f64; 2];

/// A leaf on its stem: `edge` tells how wide it is at a part of its length, how far ahead of
/// its midrib that is, and how much it bends over, all of its length.
/// All stems come out of the earth at about the same spot.
fn leaf(
    m: &mut Mesh,
    i: usize,
    (way, out, high, long): Leaf,
    edge: &[(f64, f64, f64)],
    bend: Bend,
) {
    let (sin, cos) = way.to_radians().sin_cos();
    let foot = 1.0 + ((i * 5) % 7) as f64 * 0.4;
    let at = |far: f64, aside: f64, z: f64| [cos * far - sin * aside, sin * far + cos * aside, z];
    m.wire((0..=6).map(|k| {
        let part = f64::from(k) / 6.0;
        at(
            foot + (out - foot) * part * part,
            0.0,
            45.0 + (high - 45.0) * part,
        )
    }));
    let mut rows = Vec::new();
    let (mut far, mut z, mut was) = (out, high, 0.0);
    for (part, half, ahead) in edge {
        let angle = bend[0] - part * part * bend[1];
        let step = (part - was) * long;
        (far, z, was) = (far + angle.cos() * step, z + angle.sin() * step, *part);
        let (half, ahead) = (half * long, ahead * long);
        rows.push(
            [-1.0, 0.0, 1.0]
                .map(|side: f64| {
                    let on = ahead * side.abs();
                    let up = side.abs() * half * 0.2;
                    at(
                        far + angle.cos() * on,
                        side * half,
                        z + angle.sin() * on + up,
                    )
                })
                .to_vec(),
        );
    }
    m.rib(rows.iter().map(|r: &Vec<Spot>| {
        let [x, y, z] = r[1];
        [x, y, z + 0.2]
    }));
    m.sheet(&rows);
}

/// How one plant is unlike the others of its kind; the first of each is as it's written down.
struct Own {
    number: u64,
    chance: Chance,
    /// How far all of it is turned, degrees, and whether left and right are swapped.
    turn: f64,
    is_swapped: bool,
    /// The least and the most of its height each leaf has.
    uneven: [f64; 2],
}

impl Own {
    /// One turned by as much as `turns` either way.
    fn new(number: u64, turns: f64, uneven: [f64; 2]) -> Self {
        let mut chance = Chance::new(number);
        let (turn, side) = (chance.between(-turns, turns), chance.between(0.0, 1.0));
        Self {
            number,
            chance,
            turn: if number == 0 { 0.0 } else { turn },
            is_swapped: number != 0 && side > 0.5,
            uneven,
        }
    }

    /// Its leaf that would be this one: another way, out, up and long. Some are missing, but
    /// not of the first `kept`.
    fn leaf(&mut self, i: usize, kept: usize, (way, out, high, long): Leaf) -> Option<Leaf> {
        /// How many are missing, of 1.
        const MISSING: f64 = 0.25;
        /// None starts lower than this, well above the pot's rim, centimetres.
        const LOWEST: f64 = 64.0;
        if self.number == 0 {
            return Some((way, out, high, long));
        }
        let c = &mut self.chance;
        let is_missing = c.between(0.0, 1.0) < MISSING && i >= kept;
        let way = way + c.between(-16.0, 16.0);
        let leaf = (
            if self.is_swapped { 180.0 - way } else { way } + self.turn,
            out * c.between(0.75, 1.25),
            (high * c.between(self.uneven[0], self.uneven[1])).max(LOWEST.min(high)),
            long * c.between(0.82, 1.14),
        );
        (!is_missing).then_some(leaf)
    }
}

/// A bird of paradise, about 2 m high: broad leaves like paddles, and two flowers.
fn strelitzia(m: &mut Mesh, number: u64) {
    // Most in one plane, as they grow. Some of the young ones stand up straight.
    const ARCHES: Bend = [1.15, 1.35];
    const STANDS: Bend = [1.5, 0.22];
    const LEAVES: [(Leaf, Bend); 9] = [
        ((8.0, 38.0, 92.0, 88.0), ARCHES),
        ((196.0, 46.0, 126.0, 82.0), ARCHES),
        ((35.0, 24.0, 66.0, 54.0), ARCHES),
        ((172.0, 24.0, 82.0, 72.0), ARCHES),
        ((338.0, 20.0, 148.0, 74.0), ARCHES),
        ((118.0, 18.0, 72.0, 46.0), ARCHES),
        ((20.0, 9.0, 124.0, 60.0), STANDS),
        ((205.0, 15.0, 106.0, 52.0), STANDS),
        ((290.0, 5.0, 168.0, 74.0), STANDS),
    ];
    const EDGE: [(f64, f64, f64); 9] = [
        (0.0, 0.01, 0.0),
        (0.08, 0.12, 0.0),
        (0.2, 0.19, 0.0),
        (0.35, 0.225, 0.0),
        (0.5, 0.225, 0.0),
        (0.65, 0.2, 0.0),
        (0.8, 0.145, 0.0),
        (0.92, 0.075, 0.0),
        (1.0, 0.005, 0.0),
    ];
    pot(m);
    let mut own = Own::new(number, 20.0, [0.68, 1.2]);
    for (i, (of, bend)) in LEAVES.into_iter().enumerate() {
        if let Some(of) = own.leaf(i, 2, of) {
            leaf(m, i, of, &EDGE, bend);
        }
    }
    // A flower looks like a bird's head: a beak, and what stands up on it.
    for (i, (way, out, high)) in [(28.0, 26.0, 150.0), (200.0, 30.0, 140.0)]
        .into_iter()
        .enumerate()
    {
        let Some((way, out, high, _)) = own.leaf(i, 1, (way, out, high, 0.0)) else {
            continue;
        };
        let (sin, cos) = f64::to_radians(way).sin_cos();
        let at = |far: f64, z: f64| [cos * far, sin * far, z];
        m.wire([at(2.0, 45.0), at(out * 0.5, high * 0.7), at(out, high)]);
        m.wire([
            at(out, high),
            at(out + 19.0, high + 4.0),
            at(out + 2.0, high + 4.5),
            at(out, high),
        ]);
        for (over, up) in [(-3.0, 17.0), (8.0, 18.0)] {
            m.wire([
                at(out + 3.0, high + 4.5),
                at(out + over, high + up),
                at(out + 6.0, high + 4.5),
            ]);
        }
    }
}

/// A Swiss cheese plant, about 1.4 m high: leaves like hearts, cut in from their edges.
fn monstera(m: &mut Mesh, number: u64) {
    const LEAVES: [Leaf; 9] = [
        (78.0, 20.0, 96.0, 56.0),
        (22.0, 40.0, 108.0, 50.0),
        (128.0, 30.0, 122.0, 46.0),
        (52.0, 12.0, 140.0, 44.0),
        (187.0, 48.0, 92.0, 54.0),
        (352.0, 34.0, 78.0, 34.0),
        (146.0, 44.0, 72.0, 36.0),
        (302.0, 18.0, 126.0, 40.0),
        (222.0, 14.0, 146.0, 48.0),
    ];
    // The lobes point ahead, and those at the stem back.
    const EDGE: [(f64, f64, f64); 12] = [
        (0.0, 0.16, -0.16),
        (0.06, 0.4, -0.12),
        (0.16, 0.49, -0.02),
        (0.31, 0.49, 0.05),
        (0.34, 0.17, 0.01),
        (0.38, 0.46, 0.08),
        (0.54, 0.42, 0.11),
        (0.57, 0.14, 0.02),
        (0.61, 0.36, 0.1),
        (0.76, 0.26, 0.12),
        (0.79, 0.1, 0.04),
        (1.0, 0.005, 0.0),
    ];
    pot(m);
    let mut own = Own::new(number, 180.0, [0.86, 1.12]);
    for (i, of) in LEAVES.into_iter().enumerate() {
        if let Some(of) = own.leaf(i, 3, of) {
            leaf(m, i, of, &EDGE, [-0.5, 0.5]);
        }
    }
}

/// The screen on the trolley with this number: inches across, then wide, high and deep. Any
/// other number is the first: files may have those.
pub(crate) fn screen(number: u64) -> (u32, [f64; 3]) {
    let own = usize::try_from(number).ok().and_then(|n| SCREENS.get(n));
    own.copied().unwrap_or(SCREENS[0])
}

/// The number of the screen after the one with this number.
pub(crate) fn next_screen(number: u64) -> u64 {
    let many = SCREENS.len() as u64;
    if number < many {
        (number + 1) % many
    } else {
        1
    }
}

/// A monitor with its screen upright, its lift so far up. Nothing for what's no monitor.
pub(crate) fn upright(m: &mut Mesh, kind: Kind, lift: f64, number: u64) {
    if kind.is_monitor() {
        monitor(m, kind, lift, true, number);
    }
}

/// How wide and high something is that's `[long, short]`, on its long side or `portrait`.
fn either_way([long, short]: [f64; 2], portrait: bool) -> [f64; 2] {
    if portrait {
        [short, long]
    } else {
        [long, short]
    }
}

/// How high the middle of the trolley's screen is. Upright it's mounted higher, to stay clear
/// of the trolley at the lowest.
fn trolley_middle(lift: f64, portrait: bool, long: f64) -> f64 {
    let lowest = if portrait {
        LOWEST.max(TROLLEY_FOOT + long / 2.0)
    } else {
        LOWEST
    };
    lowest + LIFTS * lift
}

/// A screen, on the wall or on Vogel's motorized trolley RISE 5205, whose file has all the screens
/// it comes with.
fn monitor(m: &mut Mesh, kind: Kind, lift: f64, portrait: bool, number: u64) {
    if kind == Kind::WallMonitor {
        // Its foot is its lower edge.
        let [long, short, _] = WALL_SCREEN;
        let state = State {
            upright: portrait.then_some(("screen", (long - short) / 2.0)),
            ..State::default()
        };
        return made::build(m, kind, state);
    }
    let (inches, [long, ..]) = screen(number);
    let screen = format!("screen-{inches}");
    let highest = trolley_middle(1.0, true, SCREENS[0].1[0]);
    let state = State {
        at: (trolley_middle(lift, portrait, long) - LOWEST) / (highest - LOWEST),
        turns: &[],
        only: &["trolley", "columns", "mount", &screen],
        upright: portrait.then_some((&screen, 0.0)),
    };
    made::build(m, kind, state);
}

/// The corners of what a monitor shows, from the top left clockwise.
pub(crate) fn glass(kind: Kind, portrait: bool, lift: f64, number: u64) -> [Spot; 4] {
    let (size, edge, middle, front) = if kind == Kind::WallMonitor {
        let [long, short, deep] = WALL_SCREEN;
        let size = either_way([long, short], portrait);
        (size, WALL_EDGE, size[1] / 2.0, deep / 2.0 + 0.05)
    } else {
        let (_, [long, short, deep]) = screen(number);
        let size = either_way([long, short], portrait);
        let middle = trolley_middle(lift, portrait, long);
        (size, EDGE, middle, MOUNT + deep + 0.05)
    };
    let [w, h] = size.map(|side| side / 2.0 - edge);
    [(-w, h), (w, h), (w, -h), (-w, -h)].map(|(x, z)| [x, front, middle + z])
}

/// The canvas on the easel: how high its lower and upper edges are, and half its width.
pub(crate) const CANVAS: [f64; 2] = [68.0, 166.0];
pub(crate) const HALF_CANVAS: f64 = 30.0;

/// How far to the front the canvas's face is at this height, of the easel as it's made.
pub(crate) fn canvas_face(z: f64) -> f64 {
    lean(z) + 2.5
}

/// The easel's posts lean back.
fn lean(z: f64) -> f64 {
    8.0 - (z - 10.0) * 0.1
}

/// How far the stand rises, centimetres (70 to 118 cm).
pub(crate) const STAND_LIFTS: f64 = 48.0;
/// The stand's tilted plate: 35 cm wide, 28 cm deep, leaning toward who looks at it.
const STAND_PLATE: [f64; 2] = [35.0, 28.0];
const STAND_TILT: f64 = 35.0;

/// The steps from the lowest up: from which x to which, and how high.
pub(crate) const STEPS: [([f64; 2], f64); 3] = [
    ([0.0, 26.0], 19.5),
    ([20.5, 46.5], 39.0),
    ([41.0, 78.0], 58.5),
];

/// A door from above is drawn open between the two sides of its frame, with its swing.
pub(crate) fn door_above() -> Vec<Vec<Pt>> {
    let rect = |[left, right]: [f64; 2], [top, bottom]: [f64; 2]| {
        let from = pt(left, top);
        let around = [pt(right, top), pt(right, bottom), pt(left, bottom)];
        [from].into_iter().chain(around).chain([from]).collect()
    };
    let hinge = -45.0 + DOOR_FRAME;
    let wide = 90.0 - 2.0 * DOOR_FRAME;
    let swing = arc(hinge, 0.0, 0.0, wide, [0.0, 90.0]);
    vec![
        rect([-45.0, hinge], [-5.0, 5.0]),
        rect([-hinge, 45.0], [-5.0, 5.0]),
        rect([hinge, hinge + 4.0], [-wide, 0.0]),
        // It ends at the leaf's corner.
        swing.into_iter().map(|[x, _, z]| pt(x, -z)).collect(),
    ]
}
