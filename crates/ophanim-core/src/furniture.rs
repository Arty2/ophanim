//! How the things in the room are made, in centimetres: x to the right, y towards who looks
//! at the wall, z up, as they stand before they're turned.

use crate::beast;
use crate::body::mix;
use crate::build::{self, Build, DRAWN};
use crate::front;
use crate::geom::{Bounds, Pt, pt};
use crate::grown::{self, Chance, Grown};
use crate::mesh::{End, Mesh, Spot, arc};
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
    (31.0, 101.0),
    (35.0, 108.0),
    (40.0, 104.0),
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

fn drawn(lines: &[&[(f64, f64)]]) -> Vec<Vec<Pt>> {
    let line = |l: &&[(f64, f64)]| l.iter().map(|(x, y)| pt(*x, *y)).collect();
    lines.iter().map(line).collect()
}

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
        Kind::Child if build == build::CHILD => Some(hiding(drawn(&[CHILD]))),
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

/// A thing made of solids: a monitor lifted by `state` of 1, a fan with its blades turned by so
/// many degrees, a movable wall with so many of its ends open. The number tells one plant from another.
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
        Kind::Chair => chair(m),
        Kind::StackingChair => stacking(m),
        Kind::Steps => steps(m),
        Kind::Stool => stool(m),
        Kind::Table => table(m),
        Kind::InoxChair => inox(m, &[-33.5, 33.5], &[[-31.5, 31.5]]),
        Kind::Sofa => inox(m, &[-95.0, 0.0, 95.0], &[[-95.0, 0.0], [0.0, 95.0]]),
        Kind::CoffeeTable => coffee_table(m),
        Kind::Bed => bed(m),
        Kind::Shelf => shelf(m),
        Kind::Door => door(m),
        Kind::Wall => wall(m, state),
        Kind::MovableBoard => movable_board(m),
        Kind::Car => car(m),
        Kind::Bicycle => bicycle(m),
        Kind::Strelitzia => strelitzia(m, number),
        Kind::Monstera => monstera(m, number),
        Kind::Riser => riser(m),
        Kind::Monitor => monitor(m, state, false, number),
        Kind::WallMonitor => wall_monitor(m, false),
        Kind::Easel => easel(m),
        Kind::Stand => stand(m, state),
        Kind::Lounge => lounge(m),
        Kind::Ball => ball(m, 11.0),
        Kind::Balloon => balloon(m),
        Kind::Fan => fan(m, state),
        Kind::Rocket => rocket(m),
        Kind::Block => m.block([-50.0, 50.0], [-50.0, 50.0], [0.0, 100.0]),
        Kind::Cylinder => m.round(0.0, 0.0, 48, &[(50.0, 0.0, true), (50.0, 100.0, true)]),
        Kind::Roll => m.wheel([0.0, 0.0, 50.0], 50.0, 100.0),
    }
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
            frame([108.0, 355.0], [-68.0, 68.0]),
            across(160.0, 68.0),
            across(266.0, 68.0),
            across(1.8, 70.0),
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

/// A plank between two lines in the plane of the wall: each of its corners by x and z.
fn plank(m: &mut Mesh, corners: [(f64, f64); 4], y: [f64; 2]) {
    m.slab(&corners, y);
}

/// Enzo Mari's Sedia, 1123 xP (1973), facing right: planks 20 and strips 5 wide, all 2.5
/// thick. The seat falls to the back, which leans on the sides.
fn chair(m: &mut Mesh) {
    for part in [
        ChairPart::Strip(1),
        ChairPart::Strip(0),
        ChairPart::Seat,
        ChairPart::Plank,
    ] {
        chair_part(m, part);
    }
}

/// What of the chair is before whoever sits on it from some sides, and behind them from others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChairPart {
    /// The seat, with all that's under it.
    Seat,
    /// The back's strip at their right, 0, or at their left.
    Strip(usize),
    /// The plank on those.
    Plank,
}

pub(crate) fn chair_part(m: &mut Mesh, part: ChairPart) {
    match part {
        ChairPart::Seat => {
            for side in [-1.0, 1.0] {
                let across = |from: f64, to: f64| [side * from, side * to];
                m.block([2.5, 49.5], across(20.0, 22.5), [24.0, 44.0]);
                m.block([2.5, 7.5], across(17.5, 20.0), [0.0, 41.4]);
                m.block([44.5, 49.5], across(17.5, 20.0), [0.0, 43.8]);
                plank(
                    m,
                    [(0.0, 41.5), (0.0, 44.0), (52.0, 47.0), (52.0, 44.5)],
                    across(0.0, 20.0),
                );
            }
            m.block([0.0, 2.5], [-22.5, 22.5], [21.5, 41.5]);
            m.block([49.5, 52.0], [-22.5, 22.5], [24.5, 44.4]);
        }
        ChairPart::Strip(i) => {
            let side = if i == 0 { 1.0 } else { -1.0 };
            plank(
                m,
                [(0.4, 83.6), (11.9, 23.7), (16.8, 24.6), (5.3, 84.5)],
                [side * 22.5, side * 25.0],
            );
        }
        ChairPart::Plank => plank(
            m,
            [(5.3, 84.5), (7.8, 85.0), (11.5, 65.4), (9.1, 64.9)],
            [-25.0, 25.0],
        ),
    }
}

/// As large as IKEA's MARIUS.
fn stool(m: &mut Mesh) {
    m.round(0.0, 0.0, 48, &[(20.0, 41.0, true), (20.0, 45.0, true)]);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.tube([14.0 * x, 14.0 * y, 0.0], [12.0 * x, 12.0 * y, 41.0], 1.4);
    }
}

/// Enzo Mari's Tavolo rettangolare, 1123 xF (1973): a top of planks on two frames, which two
/// rails join with the struts between them into a truss.
fn table(m: &mut Mesh) {
    for i in 0..4 {
        let y = -40.0 + 20.0 * f64::from(i);
        m.block([0.0, 200.0], [y, y + 20.0], [70.0, 72.5]);
    }
    for (x, out) in [(37.5, -1.0), (160.0, 1.0)] {
        for y in [-40.0, 35.0] {
            m.block([x, x + 2.5], [y, y + 5.0], [0.0, 70.0]);
        }
        for z in [30.0, 65.0] {
            for x in [x - 2.5, x + 2.5] {
                m.block([x, x + 2.5], [-40.0, 40.0], [z, z + 5.0]);
            }
        }
        // The rails' ends.
        let x = if out < 0.0 {
            [35.0, 40.0]
        } else {
            [160.0, 165.0]
        };
        for z in [35.0, 58.0] {
            for y in [-5.0, 2.5] {
                m.block(x, [y, y + 2.5], [z, z + 5.0]);
            }
        }
    }
    for z in [35.0, 58.0] {
        for y in [-5.0, 2.5] {
            m.block([40.0, 160.0], [y, y + 2.5], [z, z + 5.0]);
        }
    }
    for x in [67.5, 98.75, 130.0] {
        m.block([x, x + 2.5], [-2.5, 2.5], [40.0, 58.0]);
    }
    for (low, high) in [(43.0, 61.0), (92.0, 73.5), (104.5, 123.0), (157.0, 139.0)] {
        let wide = 3.5;
        let to = high + wide;
        plank(
            m,
            [(low, 40.0), (low + wide, 40.0), (to, 58.0), (high, 58.0)],
            [-2.5, 0.0],
        );
    }
}

/// Enzo Mari's Letto, 1123 xL (1973): the mattress lies between the long boards. The slanted
/// ones brace the legs.
fn bed(m: &mut Mesh) {
    m.block([10.0, 200.0], [-43.0, 43.0], [14.0, 30.0]);
    for side in [-1.0, 1.0] {
        let across = |from: f64, to: f64| [side * from, side * to];
        m.block([0.0, 210.0], across(45.0, 47.0), [20.0, 30.0]);
        for x in [0.0, 200.0] {
            m.block([x, x + 10.0], across(43.0, 45.0), [0.0, 60.0]);
        }
        for way in [0.0, 1.0] {
            let x = |x: f64| if way == 0.0 { x } else { 210.0 - x };
            plank(
                m,
                [
                    (x(1.1), 9.8),
                    (x(47.0), 19.7),
                    (x(49.1), 9.9),
                    (x(3.2), 0.0),
                ],
                across(45.0, 47.0),
            );
        }
        m.block([30.0, 180.0], across(43.0, 45.0), [12.0, 20.0]);
    }
    for x in [3.0, 205.0] {
        for z in [30.0, 45.5] {
            m.block([x, x + 2.0], [-43.0, 43.0], [z, z + 14.5]);
        }
    }
}

/// Enzo Mari's cupboard of the same series: two doors of strips, each braced by a slanted
/// one, between two sides.
fn shelf(m: &mut Mesh) {
    let deep = |from: f64, to: f64| [33.75 - to, 33.75 - from];
    for (inner, outer) in [(2.5, 0.0), (105.0, 107.5)] {
        m.block([inner, inner + 2.5], deep(5.0, 65.0), [0.0, 175.0]);
        for z in [20.0, 95.0, 170.0] {
            m.block([outer, outer + 2.5], deep(5.0, 65.0), [z, z + 5.0]);
        }
    }
    m.block([5.0, 105.0], deep(5.0, 62.5), [15.0, 20.0]);
    m.block([5.0, 105.0], deep(5.0, 62.5), [170.0, 172.5]);
    m.block([5.0, 105.0], deep(62.5, 65.0), [15.0, 175.0]);
    let front = 33.75 - 2.5 + 0.02;
    for x in [5.0, 55.0] {
        m.block([x, x + 50.0], deep(2.5, 5.0), [20.0, 175.0]);
        for z in [20.0, 95.0, 170.0] {
            m.block([x, x + 50.0], deep(0.0, 2.5), [z, z + 5.0]);
        }
        for z in [25.0, 100.0] {
            for x in [x + 5.0, x + 45.0] {
                m.wire([[x, front, z], [x, front, z + 70.0]]);
            }
        }
    }
    for (low, high) in [(11.0, 43.7), (16.7, 49.4)] {
        for [from, to] in [[25.0, 95.0], [100.0, 170.0]] {
            let x = |z: f64| low + (high - low) * (z - 25.0) / 145.0;
            for is_other in [false, true] {
                let at = |z: f64| {
                    let x = x(z);
                    [if is_other { 110.0 - x } else { x }, front, z]
                };
                m.wire([at(from), at(to)]);
            }
        }
    }
}

/// In a frame that stands out of the wall a little: 90 by 210 with it.
fn door(m: &mut Mesh) {
    let deep = [-5.0, 5.0];
    for x in [0.0, 90.0 - DOOR_FRAME] {
        m.block([x, x + DOOR_FRAME], deep, [0.0, 210.0]);
    }
    let across = [DOOR_FRAME, 90.0 - DOOR_FRAME];
    m.block(across, deep, [DOOR_LEAF, 210.0]);
    m.block(across, [-2.0, 2.0], [0.0, DOOR_LEAF]);
    for y in [-2.0, 2.0] {
        m.tube([68.0, y * 2.5, 102.0], [81.0, y * 2.5, 102.0], 0.9);
        m.tube([80.0, y, 102.0], [80.0, y * 2.5, 102.0], 0.9);
    }
}

/// Four castors under something that begins so high: only their wheels.
fn castors(m: &mut Mesh, [x, y]: [f64; 2], high: f64) {
    let r = high / 2.0;
    for (i, k) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.wheel([x * i, y * k, r], r, r * 0.6);
    }
}

/// How many ends a movable wall has.
pub(crate) const WALL_ENDS: u8 = 2;

/// Four castors as [`castors`], that have swivelled halfway round to who looks at the wall.
fn swivelled(m: &mut Mesh, [x, y]: [f64; 2], high: f64) {
    for (i, k) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        swivelled_wheel(m, [x * i, y * k], high);
    }
}

/// One of them, so high.
fn swivelled_wheel(m: &mut Mesh, [x, y]: [f64; 2], high: f64) {
    let r = high / 2.0;
    let off = r * 0.3 * std::f64::consts::FRAC_1_SQRT_2;
    m.pipe([x - off, y - off, r], [x + off, y + off, r], r, 24);
}

/// On castors: 160 long, 300 high and 82.4 deep. Boards on a frame of 3 by 3 bars, which wires
/// brace at its ends. It has no top, and so many of its ends are open, the right one first.
fn wall(m: &mut Mesh, open: f64) {
    const BAR: f64 = 3.0;
    const BOARD: f64 = 1.2;
    const HALF: f64 = 80.0;
    /// Half as deep as the frame is, outside and inside.
    const FRAME: f64 = 40.0;
    const INSIDE: f64 = FRAME - BAR;
    /// How high the wheels are, and with them the lowest bars that go all around.
    const LOW: f64 = 9.0;
    /// From where to where its boards and posts go.
    const HIGH: [f64; 2] = [2.0, 300.0];
    let is_open = |side: f64| open > if side > 0.0 { 0.5 } else { 1.5 };
    // The frame makes room for the boards at its ends, so that it's as long with them.
    let end = |side: f64| if is_open(side) { HALF } else { HALF - BOARD };
    for side in [-1.0, 1.0] {
        let deep = |from: f64, to: f64| [side * from, side * to];
        m.block([-HALF, HALF], deep(FRAME, FRAME + BOARD), HIGH);
        for z in [HIGH[0], LOW, 57.0, 105.0, 153.0, 201.0, 249.0, 297.0] {
            let x = [BAR - end(-1.0), end(1.0) - BAR];
            m.block(x, deep(INSIDE, FRAME), [z, z + BAR]);
        }
        let end = end(side);
        // From so far inside its end.
        let along = |from: f64, to: f64| [side * (end - from), side * (end - to)];
        if !is_open(side) {
            m.block([side * end, side * HALF], [-FRAME, FRAME], HIGH);
        }
        for y in [[-FRAME, -INSIDE], [INSIDE, FRAME]] {
            m.block(along(BAR, 0.0), y, HIGH);
        }
        for z in [LOW, 57.0, 249.0, 297.0] {
            m.block(along(BAR, 0.0), [-INSIDE, INSIDE], [z, z + BAR]);
        }
        for [low, high] in [[LOW + BAR, 57.0], [249.0 + BAR, 297.0]] {
            for y in [-INSIDE, INSIDE] {
                let x = side * (end - 0.5);
                m.wire([[x, y, low], [x, -y, high]]);
            }
        }
        // What the wheels are on.
        m.block(along(18.0, 15.0), [-INSIDE, INSIDE], [LOW, LOW + BAR]);
        for y in [[-27.0, -24.0], [24.0, 27.0]] {
            m.block(along(15.0, BAR), y, [LOW, LOW + BAR]);
        }
    }
    swivelled(m, [HALF - 11.5, 25.5], LOW);
}

/// How high the wheels under the movable board and the furniture of steel are.
const WHEEL: f64 = 6.0;

/// A board of 112 by 152 between two posts on feet with castors: 120 wide, 80 deep and 206 high.
fn movable_board(m: &mut Mesh) {
    for side in [-1.0, 1.0] {
        let x = [side * 56.0, side * 60.0];
        m.block(x, [-40.0, 40.0], [WHEEL, 10.0]);
        m.block(x, [-3.0, 3.0], [10.0, 206.0]);
        // What holds the post up from the front and from behind.
        for way in [-1.0, 1.0] {
            let end = |[near, low]: [f64; 2], [far, high]: [f64; 2]| {
                [
                    [x[0], way * near, low],
                    [x[1], way * near, low],
                    [x[1], way * far, high],
                    [x[0], way * far, high],
                ]
            };
            m.between_floors(
                end([28.3, 10.0], [33.9, 10.0]),
                end([3.0, 35.3], [3.0, 40.9]),
            );
        }
    }
    for z in [10.0, 46.0, 202.0] {
        m.block([-56.0, 56.0], [-2.0, 2.0], [z, z + 4.0]);
    }
    m.block([-56.0, 56.0], [1.0, 3.0], [50.0, 202.0]);
    swivelled(m, [58.0, 37.0], WHEEL);
}

/// The top of the sofa's back, on which a cat can be: from which x to which, how near and how high.
pub(crate) const SOFA_BACK: ([f64; 2], f64, f64) = ([-95.0, 95.0], -40.0, 83.6);

/// How high one sits on [`inox`]'s cushions.
pub(crate) const INOX_SEAT: f64 = 38.0;

/// Cushions in a frame of steel tubes on castors, 80 deep. It has legs at each of `legs`, and
/// cushions from one x to another.
fn inox(m: &mut Mesh, legs: &[f64], cushions: &[[f64; 2]]) {
    const TUBE: f64 = 1.6;
    /// The middle of the tubes the cushions lie on, and of those at the top and of the arms.
    const RAIL: f64 = 28.0;
    const TOP: f64 = 82.0;
    const ARM: f64 = 62.0;
    let (Some(&left), Some(&right)) = (legs.first(), legs.last()) else {
        return;
    };
    let welded = |m: &mut Mesh, path: &[Spot], ends| m.welded(path, TUBE, ends);
    // In front the legs and rails meet by three, whose other two go these ways.
    let [down, back] = [[0.0, 0.0, -1.0], [0.0, -1.0, 0.0]];
    let inward = |x: f64| [if x > left { -1.0 } else { 1.0 }, 0.0, 0.0];
    let post = [(left, WHEEL), (left, TOP), (right, TOP), (right, WHEEL)];
    welded(m, &post.map(|(x, z)| [x, -40.0, z]), [End::Flat; 2]);
    welded(
        m,
        &[[left, 40.0, RAIL], [right, 40.0, RAIL]],
        [End::Corner([down, back]); 2],
    );
    welded(
        m,
        &[[left, -40.0, RAIL], [right, -40.0, RAIL]],
        [End::Inside; 2],
    );
    for &x in legs {
        let is_outer = x <= left || x >= right;
        let corner = |other: Spot| {
            if is_outer {
                End::Corner([inward(x), other])
            } else {
                End::Inside
            }
        };
        let leg = |y: f64, top: f64| [[x, y, WHEEL], [x, y, top]];
        welded(m, &leg(40.0, RAIL), [End::Flat, corner(back)]);
        if !is_outer {
            welded(m, &leg(-40.0, TOP), [End::Flat, End::Inside]);
        }
        let rail = [[x, -40.0, RAIL], [x, 40.0, RAIL]];
        welded(m, &rail, [End::Inside, corner(down)]);
        for y in [-40.0, 40.0] {
            swivelled_wheel(m, [x, y], WHEEL);
        }
    }
    for x in [left, right] {
        let arm = [[x, 26.0, RAIL], [x, 26.0, ARM], [x, -40.0, ARM]];
        welded(m, &arm, [End::Inside; 2]);
    }
    for &x in cushions {
        m.block(x, [-40.0, 40.0], [RAIL, INOX_SEAT]);
        m.block(x, [-40.0, -30.0], [INOX_SEAT, TOP]);
    }
}

/// A sheet of glass on a frame of 2.8 by 2.8 bars, on castors: 80 by 80, and 48 high.
fn coffee_table(m: &mut Mesh) {
    const BAR: f64 = 2.8;
    const FRAME: f64 = 43.2;
    const TOP: f64 = FRAME + BAR;
    const GLASS: f64 = 48.0;
    let [inside, outside] = [40.0 - BAR, 40.0];
    for side in [-1.0, 1.0] {
        let out = [side * inside, side * outside];
        for x in [[-outside, -inside], [inside, outside]] {
            m.block(x, out, [WHEEL, FRAME]);
        }
        m.block([-outside, outside], out, [FRAME, TOP]);
        m.block(out, [-inside, inside], [FRAME, TOP]);
    }
    swivelled(m, [40.0 - BAR / 2.0; 2], WHEEL);
    // The glass has slightly round corners. Its lower edge is on the frame, whose lines show there.
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    let corner = |(i, (x, y)): (usize, (f64, f64))| {
        (0..=3).map(move |k| {
            let angle = (i as f64 + f64::from(k) / 3.0) * std::f64::consts::FRAC_PI_2;
            [38.5 * x + angle.cos(), 38.5 * y + angle.sin(), GLASS]
        })
    };
    let ring: Vec<Spot> = corners.into_iter().enumerate().flat_map(corner).collect();
    m.wire(ring.iter().chain(ring.first()).copied());
    m.pane(ring);
    for (x, y) in corners {
        m.wire([TOP, GLASS].map(|z| [39.2 * x, 39.2 * y, z]));
    }
}

/// How high the car's body goes, up to its windows.
const BELT: f64 = 90.0;

/// A small hatchback, 398 long, 158 wide and 137 high, as few lines as it's told by. Its windows
/// are open: what's in it shows.
fn car(m: &mut Mesh) {
    let half = 79.0;
    m.along(&[
        (1.8, [34.0, 56.0], [70.0, 70.0], false),
        (6.0, [28.0, 70.0], [75.0, 75.0], false),
        (50.0, [24.0, 79.0], [half, half], false),
        (108.0, [24.0, BELT], [half, half], false),
        (312.0, [24.0, BELT], [half, half], false),
        (384.0, [26.0, 87.0], [76.0, 76.0], false),
        (397.8, [36.0, 62.0], [72.0, 72.0], false),
    ]);
    // The roof is as wide as the cabin: leaning in, its windows would show from above.
    let cabin = 68.0;
    // Thin where it goes over into the posts.
    let roof = [
        (160.0, 129.5, 0.8),
        (170.0, 132.7, 4.0),
        (184.0, 136.0, 5.0),
        (206.0, 137.0, 5.0),
        (236.0, 135.2, 5.0),
        (254.0, 131.4, 4.0),
        (266.0, 128.0, 0.8),
    ];
    let sections: Vec<_> = roof
        .iter()
        .map(|(x, z, thick)| (*x, [z - thick, *z], [cabin, cabin], false))
        .collect();
    m.along(&sections);
    for side in [-1.0, 1.0] {
        let deep = [side * (cabin - 5.0), side * cabin];
        // Beside the windscreen, between the doors and behind the last window.
        m.slab(
            &[(108.0, BELT), (117.0, BELT), (168.0, 128.8), (160.0, 129.5)],
            deep,
        );
        m.slab(
            &[(203.0, BELT), (210.0, BELT), (209.0, 132.0), (204.0, 132.0)],
            deep,
        );
        m.slab(
            // Down into the body, which slopes there.
            &[(316.0, BELT), (355.0, 84.0), (266.0, 128.0), (257.0, 127.5)],
            deep,
        );
        // 245.5 apart.
        for x in [74.0, 319.5] {
            m.wheel([x, side * 71.0, 28.0], 28.0, 17.0);
            m.wire(arc(x, side * (half + 0.8), 28.0, 15.0, [0.0, 360.0]));
        }
        // The seats, whose backs lean: what's below the windows nobody sees.
        for (x, high) in [(196.0, 0.0), (244.0, 5.0)] {
            let y = [side * 34.0 - 22.0, side * 34.0 + 22.0];
            m.slab(
                &[
                    (x, 86.0),
                    (x + 9.0, 86.0),
                    (x + 17.0, 111.0 - high),
                    (x + 9.0, 112.0 - high),
                ],
                y,
            );
            let y = [side * 34.0 - 11.0, side * 34.0 + 11.0];
            m.slab(
                &[(11.0, 113.0), (17.0, 112.5), (20.0, 122.0), (15.0, 123.0)]
                    .map(|(by, z)| (x + by, z - high)),
                y,
            );
        }
    }
    // The wheel, on the car's left.
    let rim = (0..=20).map(|i| {
        let (sin, cos) = (f64::from(i) / 20.0 * std::f64::consts::TAU).sin_cos();
        [148.0 + 6.5 * sin, -34.0 + 17.0 * cos, 105.5 + 13.5 * sin]
    });
    m.wire(rim);
    // The front and back windows' edges on the body, and all the glass.
    for x in [108.0, 355.0] {
        m.wire([[x, -cabin, BELT + 0.2], [x, cabin, BELT + 0.2]]);
    }
    let across = |x: f64, z: f64| [[x, -cabin, z], [x, cabin, z]];
    for [low, high] in [
        [across(108.0, BELT), across(160.0, 129.0)],
        [across(355.0, BELT), across(266.0, 127.6)],
    ] {
        m.pane([low[0], low[1], high[1], high[0]]);
    }
    for side in [-1.0, 1.0] {
        let at = |(x, z): (f64, f64)| [x, side * (cabin - 2.0), z];
        // Up behind the roof, so that no gap is left.
        m.pane(
            [
                (116.0, BELT),
                (204.0, BELT),
                (204.0, 134.0),
                (184.0, 133.0),
                (166.0, 129.0),
            ]
            .map(at),
        );
        m.pane(
            [
                (209.0, BELT),
                (317.0, BELT),
                (257.0, 129.0),
                (236.0, 132.5),
                (209.0, 134.0),
            ]
            .map(at),
        );
        // Two lamps at each side of the front.
        for (y, r) in [(56.0, 7.5), (38.0, 6.0)] {
            m.pipe([0.0, side * y, 46.0], [2.5, side * y, 46.0], r, 20);
        }
    }
}

fn bicycle(m: &mut Mesh) {
    let wheel = |x: f64| arc(x, 0.0, 35.0, 35.0, [0.0, 360.0]);
    m.wire(wheel(35.0));
    m.wire(wheel(140.0));
    let flat = |points: &[(f64, f64)]| -> Vec<Spot> {
        points.iter().map(|(x, z)| [*x, 0.0, *z]).collect()
    };
    m.wire(flat(&[
        (35.0, 35.0),
        (80.0, 30.0),
        (122.0, 80.0),
        (62.0, 80.0),
        (35.0, 35.0),
    ]));
    m.wire(flat(&[(80.0, 30.0), (58.0, 95.0)]));
    m.wire(flat(&[(140.0, 35.0), (117.0, 100.0)]));
    // The saddle, the handlebar and the pedals.
    m.wire(
        [
            (46.0, 0.0),
            (48.0, 7.0),
            (56.0, 7.0),
            (64.0, 1.8),
            (72.0, 1.0),
            (72.0, -1.0),
            (64.0, -1.8),
            (56.0, -7.0),
            (48.0, -7.0),
            (46.0, 0.0),
        ]
        .map(|(x, y)| [x, y, 95.5]),
    );
    m.wire([
        [104.0, -28.0, 103.0],
        [115.0, -25.0, 102.0],
        [117.0, 0.0, 100.0],
        [115.0, 25.0, 102.0],
        [104.0, 28.0, 103.0],
    ]);
    m.wire(arc(80.0, 0.0, 30.0, 8.0, [0.0, 360.0]));
    for side in [-1.0, 1.0] {
        let [x, y, z] = [80.0 + 12.0 * side, side * 12.0, 30.0 - 12.0 * side];
        m.wire([[80.0, 0.0, 30.0], [80.0, y, 30.0], [x, y, z]]);
        let out = y + side * 9.0;
        m.wire([
            [x - 5.0, y, z],
            [x + 5.0, y, z],
            [x + 5.0, out, z],
            [x - 5.0, out, z],
            [x - 5.0, y, z],
        ]);
    }
}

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

/// A deck of 100 by 50, 25 high, on a leg of 10 by 10 at each corner.
fn riser(m: &mut Mesh) {
    m.block([-50.0, 50.0], [-25.0, 25.0], [20.0, 25.0]);
    for x in [-50.0, 40.0] {
        for y in [-25.0, 15.0] {
            m.block([x, x + 10.0], [y, y + 10.0], [0.0, 20.0]);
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
    match kind {
        Kind::Monitor => monitor(m, lift, true, number),
        Kind::WallMonitor => wall_monitor(m, true),
        _ => {}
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

/// A quarter of a circle, counterclockwise from so many quarters round.
fn quarter([x, y]: [f64; 2], r: f64, from: f64) -> impl Iterator<Item = (f64, f64)> {
    const PARTS: u32 = 6;
    (0..=PARTS).map(move |i| {
        let turn = (from + f64::from(i) / f64::from(PARTS)) * std::f64::consts::FRAC_PI_2;
        (x + r * turn.cos(), y + r * turn.sin())
    })
}

/// A rectangle about the middle with round corners, half as wide and deep as given.
fn rounded([x, y]: [f64; 2], r: f64) -> Vec<(f64, f64)> {
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    let corners = (0_u32..).zip(corners);
    corners
        .flat_map(|(i, (h, k))| quarter([h * (x - r), k * (y - r)], r, f64::from(i)))
        .collect()
}

/// A screen on Vogel's motorized trolley RISE 5205, 95.3 wide and 84.4 deep, after its drawing:
/// a frame on castors, and two columns with a beam between them that they lift. Its cables and
/// fittings are left out.
fn monitor(m: &mut Mesh, lift: f64, portrait: bool, number: u64) {
    /// Half of the frame's width and depth, how wide its sides are, and how round it is
    /// outside and inside.
    const FRAME: [f64; 2] = [40.6, 35.1];
    const SIDE: f64 = 9.8;
    const ROUND: [f64; 2] = [9.8, 0.8];
    /// Half of how wide and deep the plates over the castors reach, how round their corners
    /// are, and how far along the edges they're straight and join the frame.
    const PLATES: [f64; 2] = [47.65, 42.2];
    const PLATE_ROUND: f64 = 4.2;
    const STRAIGHT: f64 = 10.9;
    const JOIN: f64 = 16.8;
    /// How high the plates begin, and the castors end.
    const PLATE: f64 = 12.4;
    const CASTOR: f64 = 10.0;
    /// How high the columns are, and how far the beam reaches below and above the middle.
    const COLUMN: f64 = 79.6;
    const BEAM: [f64; 2] = [-4.8, 8.7];
    /// Half of how high the arms are that hold the screen.
    const ARM: f64 = 31.5;

    let (_, [long, short, deep]) = screen(number);
    let middle = trolley_middle(lift, portrait, long);
    let high = [13.4, TROLLEY_FOOT];
    let inner = FRAME.map(|v| v - SIDE);
    m.frame(&rounded(FRAME, ROUND[0]), &rounded(inner, ROUND[1]), high);
    m.block([-inner[0], inner[0]], [-16.2, -1.5], high);
    // One of the plates, at the right and in front.
    let [x, y] = PLATES;
    let mut plate = vec![
        (x - JOIN, y - JOIN),
        (FRAME[0], y - JOIN),
        (x, y - STRAIGHT),
    ];
    plate.extend(quarter(
        [x - PLATE_ROUND, y - PLATE_ROUND],
        PLATE_ROUND,
        0.0,
    ));
    plate.extend([(x - STRAIGHT, y), (x - JOIN, FRAME[1])]);
    for k in [-1.0, 1.0] {
        let side = |[from, to]: [f64; 2]| if k < 0.0 { [-to, -from] } else { [from, to] };
        for front in [-1.0, 1.0] {
            let plate: Vec<_> = plate.iter().map(|(x, y)| (x * k, y * front)).collect();
            m.plate(&plate, [PLATE, high[0]]);
            // The castors roll to and from the wall.
            let ([from, to], y, r) = (side([43.7, 46.3]), front * 36.0, CASTOR / 2.0);
            m.pipe([from, y, r], [to, y, r], r, 24);
            m.round(k * 45.0, y, 16, &[(2.6, CASTOR, true), (2.6, PLATE, true)]);
        }
        // A column, and what comes out of it.
        m.block(side([24.9, 30.0]), [-12.8, -4.9], [TROLLEY_FOOT, COLUMN]);
        m.block(side([25.4, 29.4]), [-12.3, -9.0], [COLUMN, middle + 10.3]);
        m.block(
            side([38.4, 41.9]),
            [-6.5, MOUNT],
            [middle - ARM, middle + ARM],
        );
    }
    m.block([-45.8, 45.8], [-9.0, -6.5], BEAM.map(|z| middle + z));
    let [w, h] = either_way([long, short], portrait).map(|side| side / 2.0);
    m.block([-w, w], [MOUNT, MOUNT + deep], [middle - h, middle + h]);
    let [a, b, c, d] = glass(Kind::Monitor, portrait, lift, number);
    m.wire([a, b, c, d, a]);
}

/// A video wall's screen, on the wall: it has no stand, and its foot is its lower edge.
fn wall_monitor(m: &mut Mesh, portrait: bool) {
    let [long, short, deep] = WALL_SCREEN;
    let [w, h] = either_way([long, short], portrait);
    m.block([-w / 2.0, w / 2.0], [-deep / 2.0, deep / 2.0], [0.0, h]);
    let [a, b, c, d] = glass(Kind::WallMonitor, portrait, 0.0, 0);
    m.wire([a, b, c, d, a]);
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

/// On castors: two posts and a taller one between them, on which a clamp comes down to hold the
/// canvas on its tray. It all leans back.
/// How far to the front the canvas's face is at this height, of the easel as it's made.
pub(crate) fn canvas_face(z: f64) -> f64 {
    lean(z) + 2.5
}

/// The easel's posts lean back.
fn lean(z: f64) -> f64 {
    8.0 - (z - 10.0) * 0.1
}

fn easel(m: &mut Mesh) {
    for x in [-23.0, 23.0] {
        m.block([x - 2.5, x + 2.5], [-36.0, 30.0], [6.0, 11.0]);
        m.bar([x, lean(11.0), 11.0], [x, lean(148.0), 148.0], [4.0, 4.0]);
        // What holds the posts up from behind.
        m.bar([x, -32.0, 11.0], [x, lean(88.0) - 4.0, 88.0], [3.0, 3.0]);
    }
    for y in [[-34.0, -29.0], [14.0, 19.0]] {
        m.block([-20.5, 20.5], y, [6.0, 11.0]);
    }
    castors(m, [23.0, 27.0], 6.0);
    let across = |m: &mut Mesh, half: f64, z: f64, high: f64| {
        let y = lean(z);
        m.block([-half, half], [y - 2.0, y + 2.0], [z, z + high]);
    };
    across(m, 21.0, 36.0, 5.0);
    across(m, 21.0, 140.0, 5.0);
    m.bar(
        [0.0, lean(36.0), 41.0],
        [0.0, lean(190.0), 190.0],
        [5.0, 4.0],
    );
    let row = |z: f64| {
        let y = lean(z) + 2.5;
        [
            [-HALF_CANVAS, y, z],
            [HALF_CANVAS, y, z],
            [HALF_CANVAS, y + 2.5, z],
            [-HALF_CANVAS, y + 2.5, z],
        ]
    };
    m.between_floors(row(CANVAS[0]), row(CANVAS[1]));
    let y = lean(66.0) + 2.0;
    m.block([-30.0, 30.0], [y, y + 10.0], [64.0, CANVAS[0]]);
    // The clamp.
    let y = lean(CANVAS[1]);
    m.block(
        [-5.0, 5.0],
        [y - 3.0, y + 6.5],
        [CANVAS[1], CANVAS[1] + 6.0],
    );
}

/// How far the stand rises, centimetres (70 to 118 cm).
pub(crate) const STAND_LIFTS: f64 = 48.0;
const STAND_LOW: f64 = 70.0;
/// The stand's tilted plate: 35 cm wide, 28 cm deep, leaning toward who looks at it.
const STAND_PLATE: [f64; 2] = [35.0, 28.0];
const STAND_TILT: f64 = 35.0;

/// A tripod stand with a telescoping column (70 to 118 cm to the plate's middle), three plain
/// legs spread to 54 cm across, and a tilted 35 × 28 cm plate with a front lip.
fn stand(m: &mut Mesh, lift: f64) {
    const LEG_R: f64 = 1.0;
    const HALF_SPAN: f64 = 27.0;
    let leg_r = (HALF_SPAN - LEG_R) / 30.0_f64.to_radians().cos();

    const HUB_HIGH: f64 = 29.0;
    const CLAMP_Z: f64 = 54.0;
    let plate_z = STAND_LOW + STAND_LIFTS * lift;

    // Lower outer tube and upper inner tube.
    m.round(
        0.0,
        0.0,
        8,
        &[
            (1.6, 5.0, true),
            (1.6, CLAMP_Z, true),
            (1.2, CLAMP_Z, false),
            (1.2, plate_z - 1.5, true),
        ],
    );

    // Three legs spaced 120° apart: two angled forward (+y) and one straight back (-y).
    for deg in [30.0_f64, 150.0, 270.0] {
        let (sin, cos) = deg.to_radians().sin_cos();
        m.tube([0.0, 0.0, HUB_HIGH], [leg_r * cos, leg_r * sin, 0.0], LEG_R);
    }

    // Tilted 35 × 28 cm plate with a small lip along the lower front edge.
    let (sin, cos) = STAND_TILT.to_radians().sin_cos();
    let hw = STAND_PLATE[0] * 0.5;
    let hd = STAND_PLATE[1] * 0.5;
    // Local frame: u along plate down-slope (+y, -z), n perpendicular up-forward (+y, +z).
    let at = |x: f64, u: f64, n: f64| [x, u * cos + n * sin, plate_z - u * sin + n * cos];
    let plate_bottom = [
        at(-hw, -hd, 0.0),
        at(hw, -hd, 0.0),
        at(hw, hd, 0.0),
        at(-hw, hd, 0.0),
    ];
    let plate_top = [
        at(-hw, -hd, 0.6),
        at(hw, -hd, 0.6),
        at(hw, hd, 0.6),
        at(-hw, hd, 0.6),
    ];
    m.between_floors(plate_bottom, plate_top);

    let lip_bottom = [
        at(-hw, hd - 0.45, 0.6),
        at(hw, hd - 0.45, 0.6),
        at(hw, hd, 0.6),
        at(-hw, hd, 0.6),
    ];
    let lip_top = [
        at(-hw, hd - 0.45, 1.8),
        at(hw, hd - 0.45, 1.8),
        at(hw, hd, 1.8),
        at(-hw, hd, 1.8),
    ];
    m.between_floors(lip_bottom, lip_top);
}

/// The steps from the lowest up: from which x to which, and how high.
pub(crate) const STEPS: [([f64; 2], f64); 3] = [
    ([0.0, 26.0], 19.5),
    ([20.5, 46.5], 39.0),
    ([41.0, 78.0], 58.5),
];

/// Three steps on castors, up to the right: 78 deep, 51.5 wide and 170 high. Bent tubes hold
/// them at both sides, and go on as rails about the top one.
fn steps(m: &mut Mesh) {
    const TUBE: f64 = 1.5;
    let half = 51.5 / 2.0 - TUBE;
    for ([from, to], high) in STEPS {
        m.block([from, to], [-half + TUBE, half - TUBE], [high - 2.5, high]);
    }
    for side in [-1.0, 1.0] {
        let y = side * half;
        // Bent of one piece, and welded where they meet: no lines across them there.
        let mut bent = |points: &[(f64, f64)]| {
            let path: Vec<Spot> = points.iter().map(|(x, z)| [*x, y, *z]).collect();
            m.welded(&path, TUBE, [End::Inside; 2]);
        };
        // Along the floor and up the slope under the steps.
        bent(&[
            (76.5, 9.5),
            (2.5, 9.5),
            (2.5, 17.0),
            (43.0, 56.0),
            (76.5, 56.0),
        ]);
        // The rail, whose corners are bent.
        bent(&[
            (76.5, 9.5),
            (76.5, 162.0),
            (74.2, 167.0),
            (69.0, 168.5),
            (51.0, 168.5),
            (45.8, 166.3),
            (43.5, 161.0),
            (43.5, 9.5),
        ]);
        bent(&[(43.5, 70.0), (76.5, 70.0)]);
    }
    for z in [70.0, 118.0, 162.0] {
        m.welded(&[[76.5, -half, z], [76.5, half, z]], TUBE, [End::Inside; 2]);
    }
    let r = 4.0;
    for x in [r, 78.0 - r] {
        for side in [-1.0, 1.0] {
            m.wheel([x, side * half, r], r, 2.4);
        }
    }
}

/// A lounge chair of one white shell, whose back and sides are wings, on a star of four.
fn lounge(m: &mut Mesh) {
    // From the front of the seat over the hollow up to the top of the back: how near and how
    // high its middle is, how wide it is, and how far its sides rise and lean.
    let along: [(f64, f64, f64, f64, f64); 12] = [
        (33.0, 37.0, 13.0, 0.2, 0.0),
        (32.0, 39.5, 23.0, 0.8, 0.0),
        (27.0, 40.5, 28.0, 3.0, 0.0),
        (18.0, 39.5, 31.0, 9.0, 0.5),
        (7.0, 37.5, 34.5, 17.0, 2.0),
        (-4.0, 36.5, 37.0, 22.0, 4.0),
        (-13.0, 39.5, 34.0, 18.5, 7.0),
        (-19.0, 47.0, 27.5, 9.0, 8.0),
        (-22.5, 55.5, 25.5, 3.0, 9.0),
        (-25.5, 64.0, 27.5, 1.5, 9.0),
        (-28.0, 71.5, 24.0, -1.0, 7.0),
        (-29.5, 76.5, 12.0, -1.5, 2.5),
    ];
    // Rounder than those points alone.
    let point = |v: f64| -> [f64; 5] {
        let i = (v.floor() as usize).min(along.len() - 2);
        let t = v - i as f64;
        let of = |k: usize| {
            let (a, b, c, d, e) = along[k.min(along.len() - 1)];
            [a, b, c, d, e]
        };
        let (p, q, r, s) = (of(i.saturating_sub(1)), of(i), of(i + 1), of(i + 2));
        std::array::from_fn(|k| {
            let (a, b, c, d) = (p[k], q[k], r[k], s[k]);
            b + 0.5
                * t
                * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
        })
    };
    const ROWS: usize = 33;
    const ACROSS: i32 = 12;
    let rows: Vec<Vec<Spot>> = (0..=ROWS)
        .map(|i| {
            let v = i as f64 / ROWS as f64 * (along.len() - 1) as f64;
            let [y, z, half, rise, lean] = point(v);
            (-ACROSS / 2..=ACROSS / 2)
                .map(|k| {
                    let u = f64::from(k) / f64::from(ACROSS / 2);
                    let out = u.abs().powf(2.3);
                    [u * half, y + lean * out, z + rise * out]
                })
                .collect()
        })
        .collect();
    m.sheet(&rows);
    m.round(0.0, 0.0, 16, &[(1.8, 9.0, true), (1.8, 35.6, true)]);
    m.round(0.0, 0.0, 16, &[(3.4, 5.0, true), (2.4, 9.0, true)]);
    for i in 0..4 {
        let (sin, cos) =
            (f64::from(i) * std::f64::consts::FRAC_PI_2 + std::f64::consts::FRAC_PI_4).sin_cos();
        let end = |far: f64, half: f64, z: [f64; 2]| {
            let at = |aside: f64, z: f64| [cos * far - sin * aside, sin * far + cos * aside, z];
            [
                at(-half, z[0]),
                at(half, z[0]),
                at(half, z[1]),
                at(-half, z[1]),
            ]
        };
        m.between_floors(end(2.0, 1.9, [4.5, 8.0]), end(31.0, 1.3, [0.0, 2.2]));
    }
}

fn ball(m: &mut Mesh, r: f64) {
    const RINGS: i32 = 16;
    let rings: Vec<_> = (0..=RINGS)
        .map(|i| {
            let angle = f64::from(i) / f64::from(RINGS) * std::f64::consts::PI;
            (r * angle.sin().max(1e-3), r - r * angle.cos(), false)
        })
        .collect();
    m.round(0.0, 0.0, 48, &rings);
}

fn balloon(m: &mut Mesh) {
    m.round(
        0.0,
        0.0,
        32,
        &[
            (1.6, 58.0, true),
            (0.6, 60.0, false),
            (6.0, 65.0, false),
            (11.0, 71.0, false),
            (14.4, 79.0, false),
            (15.0, 86.0, false),
            (13.2, 94.0, false),
            (9.0, 100.5, false),
            (4.0, 103.5, false),
            (0.01, 104.0, false),
        ],
    );
    m.wire([
        [0.0, 0.0, 58.0],
        [2.0, 0.0, 40.0],
        [-2.0, 0.0, 20.0],
        [0.0, 0.0, 0.0],
    ]);
}

/// On a round foot, 134 high, blowing towards us: three blades about their motor in an open hoop,
/// through which one sees.
fn fan(m: &mut Mesh, turned: f64) {
    let (high, r) = (112.0, 22.0);
    m.round(0.0, 0.0, 32, &[(19.0, 0.0, true), (19.0, 3.0, true)]);
    m.round(0.0, 0.0, 12, &[(1.6, 3.0, true), (1.6, high - 3.0, true)]);
    // The hoop: a thin cylinder with nothing in it.
    m.hoop([0.0, 8.0, high], r, 12.0);
    // The motor, and what holds the hoop on it.
    m.wheel([0.0, 1.0, high], 4.5, 9.0);
    for angle in [30.0_f64, 150.0, 270.0] {
        let (sin, cos) = angle.to_radians().sin_cos();
        let at = |far: f64| [far * cos, 2.5, high + far * sin];
        m.wire([at(4.5), at(r - 0.8)]);
    }
    m.wheel([0.0, 9.0, high], 3.2, 6.0);
    for i in 0..3 {
        let turn = f64::from(i) * 120.0 + turned;
        let rows: Vec<Vec<Spot>> = (0..=9)
            .map(|k| {
                // From its root out, round at its end.
                let part = f64::from(k) / 9.0;
                let far = 3.0 + 17.0 * part;
                let half = 7.2 * ((0.05 + 0.92 * part) * std::f64::consts::PI).sin().sqrt();
                (0..=4)
                    .map(|k| {
                        let aside = f64::from(k) / 2.0 - 1.0;
                        let angle = (turn + 90.0).to_radians() + aside * half / far;
                        let (sin, cos) = angle.sin_cos();
                        [far * cos, 8.5 - aside * half * 0.4, high + far * sin]
                    })
                    .collect()
            })
            .collect();
        m.sheet(&rows);
    }
}

/// One of steel rod with a shell for the seat and one for the back, facing right. Many go on top
/// of each other.
fn stacking(m: &mut Mesh) {
    // Across a shell from one side to the other: how far to the side, of 1.
    let across = |of: &dyn Fn(f64) -> Spot| -> Vec<Spot> {
        (0..=8).map(|k| of(f64::from(k) / 4.0 - 1.0)).collect()
    };
    // From behind, where it goes up a little, to its front edge, that's rolled down: x, z and half
    // as wide.
    let seat: Vec<_> = [
        (8.5, 49.5, 14.0),
        (9.5, 47.6, 19.0),
        (12.5, 45.6, 22.0),
        (18.0, 44.4, 23.3),
        (28.0, 43.8, 23.8),
        (39.0, 44.2, 23.8),
        (46.0, 44.6, 23.3),
        (50.0, 43.8, 22.2),
        (52.0, 41.8, 20.5),
        (52.6, 39.6, 17.5),
    ]
    .iter()
    .map(|(x, z, half)| across(&|k| [*x, k * half, z + 0.7 * k * k]))
    .collect();
    m.sheet(&seat);
    // The back curves around who sits there, and is widest in its lower part.
    let back: Vec<_> = [
        (8.6, 55.0, 12.5),
        (8.0, 56.2, 16.5),
        (6.8, 59.5, 20.0),
        (5.4, 64.0, 22.4),
        (3.8, 69.0, 22.6),
        (2.3, 74.0, 21.4),
        (1.2, 77.8, 19.4),
        (0.7, 79.4, 16.5),
        (0.6, 80.0, 12.5),
    ]
    .iter()
    .map(|(x, z, half)| across(&|k| [x + 4.0 * k * k * (half / 22.6), k * half, *z]))
    .collect();
    m.sheet(&back);
    for side in [-1.0, 1.0] {
        // One rod: from the back down behind the seat, along under it, down in front, along the
        // floor, and up again to the seat's corner behind.
        m.wire([
            [7.6, side * 18.5, 70.0],
            [8.8, side * 19.6, 62.0],
            [10.2, side * 20.6, 54.0],
            [10.0, side * 21.6, 49.0],
            [12.0, side * 22.4, 44.8],
            [16.0, side * 23.0, 43.0],
            [43.0, side * 23.4, 42.8],
            [46.4, side * 23.4, 41.8],
            [47.8, side * 23.4, 39.0],
            [50.8, side * 24.2, 4.0],
            [50.2, side * 24.3, 1.6],
            [48.0, side * 24.4, 0.6],
            [6.0, side * 24.4, 0.6],
            [3.8, side * 24.3, 1.6],
            [3.6, side * 24.2, 4.0],
            [13.0, side * 23.2, 43.0],
        ]);
    }
    m.wire([[49.6, -23.9, 18.0], [49.6, 23.9, 18.0]]);
}

fn rocket(m: &mut Mesh) {
    m.round(
        0.0,
        0.0,
        32,
        &[
            (15.0, 10.0, true),
            (15.0, 90.0, true),
            (11.0, 103.0, false),
            (6.0, 116.0, false),
            (0.01, 125.0, false),
        ],
    );
    for (x, y) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
        let at = |far: f64, z: f64| [x * far, y * far, z];
        m.sheet(&[
            vec![at(15.0, 45.0), at(30.0, 15.0)],
            vec![at(15.0, 10.0), at(30.0, 0.0)],
        ]);
    }
}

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
