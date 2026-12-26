//! How the things in the room are made, in centimetres: x to the right, y towards who looks
//! at the wall, z up, as they stand before they're turned.

use crate::geom::{Bounds, Pt, pt};
use crate::grown::{self, Chance, Grown};
use crate::mesh::{Mesh, Spot, arc};
use crate::model::Kind;
use crate::outline::triangles;
use crate::symbol::Symbol;

/// How far a lift goes, centimetres, and how high the middle of its screen is below: Vogel's
/// RISE 5308.
pub(crate) const LIFTS: f64 = 98.0;
const LOWEST: f64 = 89.3;
/// How wide and high the monitor's screen itself is.
const SCREEN: [f64; 2] = [189.1, 108.5];
/// How wide a door's frame is, and how high the leaf in it.
pub(crate) const DOOR_FRAME: f64 = 4.0;
pub(crate) const DOOR_LEAF: f64 = 210.0 - DOOR_FRAME;

/// Something drawn as it's seen from the front and from above, rather than made of solids.
/// Centimetres, down the page as all lines are seen.
#[derive(Debug, Clone)]
pub(crate) struct Cutout {
    pub(crate) front: Grown,
    pub(crate) above: Grown,
}

/// What a cat and a dog hide: their outlines, closed.
const CAT_WHOLE: &[(f64, f64)] = &[
    (10.0, 0.0),
    (10.0, 16.0),
    (6.0, 25.0),
    (34.0, 25.0),
    (37.0, 30.0),
    (36.0, 38.0),
    (39.0, 35.0),
    (43.0, 35.0),
    (46.0, 38.0),
    (46.0, 29.0),
    (42.0, 25.0),
    (37.0, 18.0),
    (37.0, 0.0),
    (32.0, 0.0),
    (32.0, 14.0),
    (15.0, 14.0),
    (15.0, 0.0),
];
const DOG_WHOLE: &[(f64, f64)] = &[
    (12.0, 0.0),
    (12.0, 28.0),
    (8.0, 48.0),
    (58.0, 50.0),
    (66.0, 66.0),
    (80.0, 66.0),
    (92.0, 59.0),
    (90.0, 53.0),
    (76.0, 52.0),
    (68.0, 34.0),
    (66.0, 0.0),
    (58.0, 0.0),
    (58.0, 28.0),
    (22.0, 28.0),
    (20.0, 0.0),
];

/// A child with one hand up, in the manner of the grown person.
const CHILD: &[(f64, f64)] = &[
    (1.0, 50.0),
    (-2.0, 30.0),
    (-5.0, 8.0),
    (-3.0, 3.0),
    (-3.0, 0.0),
    (-18.0, 0.0),
    (-18.0, 3.0),
    (-11.0, 8.0),
    (-12.0, 29.0),
    (-14.0, 46.0),
    (-13.0, 58.0),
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
    (-9.0, 104.0),
    (-11.0, 112.0),
    (-7.0, 119.0),
    (1.0, 122.0),
    (8.0, 119.0),
    (11.0, 112.0),
    (9.0, 104.0),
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
    (14.0, 57.0),
    (16.0, 44.0),
    (17.0, 27.0),
    (17.0, 9.0),
    (28.0, 3.0),
    (28.0, 0.0),
    (11.0, 0.0),
    (11.0, 8.0),
    (9.0, 28.0),
    (1.0, 50.0),
];

const CAT: &[&[(f64, f64)]] = &[
    &[
        (10.0, 0.0),
        (10.0, 16.0),
        (6.0, 25.0),
        (2.0, 46.0),
        (0.0, 46.0),
    ],
    &[(6.0, 25.0), (34.0, 25.0), (37.0, 30.0)],
    &[
        (37.0, 30.0),
        (36.0, 38.0),
        (39.0, 35.0),
        (43.0, 35.0),
        (46.0, 38.0),
        (46.0, 29.0),
        (42.0, 25.0),
        (37.0, 18.0),
        (37.0, 0.0),
    ],
    &[(15.0, 0.0), (15.0, 14.0), (32.0, 14.0), (32.0, 0.0)],
];

const DOG: &[&[(f64, f64)]] = &[
    &[(12.0, 0.0), (12.0, 28.0), (8.0, 48.0), (0.0, 62.0)],
    &[(8.0, 48.0), (58.0, 50.0), (66.0, 66.0)],
    &[
        (66.0, 66.0),
        (62.0, 52.0),
        (70.0, 68.0),
        (80.0, 66.0),
        (92.0, 59.0),
        (90.0, 53.0),
        (76.0, 52.0),
        (68.0, 34.0),
        (66.0, 0.0),
    ],
    &[(20.0, 0.0), (22.0, 28.0), (58.0, 28.0), (58.0, 0.0)],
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

/// Lines that hide what's inside those that are closed, and inside `whole`.
fn hiding(lines: Vec<Vec<Pt>>, whole: &[(f64, f64)]) -> Grown {
    let whole: Vec<Pt> = whole.iter().map(|(x, y)| pt(*x, *y)).collect();
    let closed = lines.iter().filter(|l| l.first() == l.last());
    let pieces = closed.chain([&whole]).flat_map(|l| triangles(l)).collect();
    Grown { lines, pieces }
}

/// The two drawings of what has them.
pub(crate) fn cutout(kind: Kind, number: u64) -> Option<Cutout> {
    let symbol = |symbol: Symbol| {
        let mut lines = symbol.lines(symbol.standing_at(0.0));
        for p in lines.iter_mut().flatten() {
            *p = pt(p.x, -p.y) * 0.1;
        }
        hiding(lines, &[])
    };
    let (front, above) = match kind {
        Kind::Person => (symbol(Symbol::Person), grown::person_above()),
        Kind::Sitting => (symbol(Symbol::Sitting), grown::sitting_above()),
        Kind::Child => (hiding(drawn(&[CHILD]), &[]), grown::child_above()),
        Kind::Cat => (hiding(drawn(CAT), CAT_WHOLE), grown::cat_above()),
        Kind::Dog => (hiding(drawn(DOG), DOG_WHOLE), grown::dog_above()),
        Kind::Tree => {
            let mut front = grown::tree(number);
            front.lines = open_below(&front.lines);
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
            (front, above)
        }
        _ => return None,
    };
    Some(Cutout {
        front: placed(front, false),
        above: placed(above, true),
    })
}

/// A trunk grows out of the floor: without the line along it.
fn open_below(lines: &[Vec<Pt>]) -> Vec<Vec<Pt>> {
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
/// many degrees. The number tells one plant from another.
pub(crate) fn build(m: &mut Mesh, kind: Kind, state: f64, number: u64) {
    match kind {
        Kind::Person | Kind::Sitting | Kind::Child | Kind::Cat | Kind::Dog | Kind::Tree => {}
        Kind::Chair => chair(m),
        Kind::Stool => stool(m),
        Kind::Table => table(m),
        Kind::Sofa => sofa(m),
        Kind::Bed => bed(m),
        Kind::Shelf => shelf(m),
        Kind::Door => door(m),
        Kind::Wall => wall(m),
        Kind::Car => car(m),
        Kind::Bicycle => bicycle(m),
        Kind::Strelitzia => strelitzia(m, number),
        Kind::Monstera => monstera(m, number),
        Kind::Riser => riser(m),
        Kind::Monitor => monitor(m, state),
        Kind::Easel => easel(m),
        Kind::Lounge => lounge(m),
        Kind::Ball => ball(m, 11.0),
        Kind::Balloon => balloon(m),
        Kind::Fan => fan(m, state),
        Kind::Rocket => rocket(m),
    }
}

/// A plank between two lines in the plane of the wall: each of its corners by x and z.
fn plank(m: &mut Mesh, corners: [(f64, f64); 4], y: [f64; 2]) {
    m.slab(&corners, y);
}

/// Enzo Mari's Sedia, 1123 xP (1973), facing right: planks 20 and strips 5 wide, all 2.5
/// thick. The seat falls to the back, which leans on the sides.
fn chair(m: &mut Mesh) {
    for side in [-1.0, 1.0] {
        let across = |from: f64, to: f64| [side * from, side * to];
        m.block([2.5, 49.5], across(20.0, 22.5), [24.0, 44.0]);
        m.block([2.5, 7.5], across(17.5, 20.0), [0.0, 41.4]);
        m.block([44.5, 49.5], across(17.5, 20.0), [0.0, 43.8]);
        // The back's strip.
        plank(
            m,
            [(0.4, 83.6), (11.9, 23.7), (16.8, 24.6), (5.3, 84.5)],
            across(22.5, 25.0),
        );
        plank(
            m,
            [(0.0, 41.5), (0.0, 44.0), (52.0, 47.0), (52.0, 44.5)],
            across(0.0, 20.0),
        );
    }
    m.block([0.0, 2.5], [-22.5, 22.5], [21.5, 41.5]);
    m.block([49.5, 52.0], [-22.5, 22.5], [24.5, 44.4]);
    plank(
        m,
        [(5.3, 84.5), (7.8, 85.0), (11.5, 65.4), (9.1, 64.9)],
        [-25.0, 25.0],
    );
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

/// Two seats between two boards on legs to lean on.
fn sofa(m: &mut Mesh) {
    // From the front to the back.
    let deep = |from: f64, to: f64| [41.25 - to, 41.25 - from];
    for x in [0.0, 190.0] {
        m.block([x, x + 20.0], deep(0.0, 80.0), [57.0, 60.0]);
        for from in [2.5, 72.5] {
            m.block([x + 7.5, x + 12.5], deep(from, from + 5.0), [0.0, 57.0]);
        }
    }
    m.block([20.0, 190.0], deep(4.0, 76.0), [20.0, 33.0]);
    for x in [20.0, 105.0] {
        m.block([x, x + 85.0], deep(2.0, 60.0), [33.0, 49.0]);
        m.block([x, x + 85.0], deep(60.0, 76.0), [33.0, 85.0]);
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

/// On castors: 160 long, 300 high and 80 deep.
fn wall(m: &mut Mesh) {
    m.block([-80.0, 80.0], [-40.0, 40.0], [12.0, 300.0]);
    castors(m, [66.0, 30.0], 12.0);
}

/// The profile of the car's roof and windows, and how high the glass begins.
const BELT: f64 = 90.0;

/// A small hatchback, 398 long, 158 wide and 137 high, as few lines as it's told by.
fn car(m: &mut Mesh) {
    let half = 79.0;
    m.along(&[
        (0.0, [34.0, 56.0], [70.0, 70.0], false),
        (6.0, [28.0, 70.0], [75.0, 75.0], false),
        (50.0, [24.0, 79.0], [half, half], false),
        (108.0, [24.0, BELT], [half, half], false),
        (312.0, [24.0, BELT], [half, half], false),
        (384.0, [26.0, 87.0], [76.0, 76.0], false),
        (397.8, [36.0, 62.0], [72.0, 72.0], false),
    ]);
    // The cabin, as wide at its roof: leaning in, its windows would show from above.
    let cabin = 68.0;
    let roof = [
        (108.0, 90.2, false),
        (162.0, 130.5, true),
        (182.0, 136.0, false),
        (206.0, 137.0, false),
        (238.0, 135.0, false),
        (264.0, 129.0, true),
        (355.0, 92.0, false),
    ];
    let sections: Vec<_> = roof
        .iter()
        .map(|(x, z, is_sharp)| (*x, [BELT - 1.0, *z], [cabin, cabin], *is_sharp))
        .collect();
    m.along(&sections);
    for side in [-1.0, 1.0] {
        // The windows, and the post between them.
        let window = |points: &[(f64, f64)]| -> Vec<Spot> {
            let at = |(x, z): &(f64, f64)| [*x, side * (cabin + 0.2), *z];
            points.iter().map(at).collect()
        };
        m.wire(window(&[
            (124.0, 93.0),
            (166.0, 126.0),
            (206.0, 131.0),
            (260.0, 124.0),
            (322.0, 97.0),
            (318.0, 93.0),
            (124.0, 93.0),
        ]));
        m.wire(window(&[(206.0, 93.0), (206.0, 131.0)]));
        // 245.5 apart.
        for x in [74.0, 319.5] {
            m.wheel([x, side * 71.0, 28.0], 28.0, 17.0);
            m.wire(arc(x, side * (half + 0.8), 28.0, 15.0, [0.0, 360.0]));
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
fn leaf(
    m: &mut Mesh,
    i: usize,
    (way, out, high, long): Leaf,
    edge: &[(f64, f64, f64)],
    bend: Bend,
) {
    let (sin, cos) = way.to_radians().sin_cos();
    let foot = 4.0 + ((i * 5) % 7) as f64;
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
    m.wire(rows.iter().map(|r: &Vec<Spot>| {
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
}

impl Own {
    /// One turned by as much as `turns` either way.
    fn new(number: u64, turns: f64) -> Self {
        let mut chance = Chance::new(number);
        let (turn, side) = (chance.between(-turns, turns), chance.between(0.0, 1.0));
        Self {
            number,
            chance,
            turn: if number == 0 { 0.0 } else { turn },
            is_swapped: number != 0 && side > 0.5,
        }
    }

    /// Its leaf that would be this one: another way, out, up and long. Some are missing, but
    /// not of the first `kept`.
    fn leaf(&mut self, i: usize, kept: usize, (way, out, high, long): Leaf) -> Option<Leaf> {
        /// How many are missing, of 1.
        const MISSING: f64 = 0.25;
        if self.number == 0 {
            return Some((way, out, high, long));
        }
        let c = &mut self.chance;
        let is_missing = c.between(0.0, 1.0) < MISSING && i >= kept;
        let way = way + c.between(-16.0, 16.0);
        let leaf = (
            if self.is_swapped { 180.0 - way } else { way } + self.turn,
            out * c.between(0.75, 1.25),
            high * c.between(0.86, 1.12),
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
        ((8.0, 34.0, 108.0, 90.0), ARCHES),
        ((196.0, 40.0, 116.0, 84.0), ARCHES),
        ((35.0, 26.0, 84.0, 64.0), ARCHES),
        ((172.0, 22.0, 134.0, 78.0), ARCHES),
        ((338.0, 24.0, 138.0, 70.0), ARCHES),
        ((118.0, 20.0, 88.0, 56.0), ARCHES),
        ((20.0, 9.0, 152.0, 76.0), STANDS),
        ((205.0, 13.0, 140.0, 70.0), STANDS),
        ((290.0, 5.0, 166.0, 72.0), STANDS),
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
    let mut own = Own::new(number, 20.0);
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
        m.wire([at(5.0, 45.0), at(out * 0.5, high * 0.7), at(out, high)]);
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
    let mut own = Own::new(number, 180.0);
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

/// An 85″ Sony Bravia, 189.1 × 108.5 × 5.9, on Vogel's motorized trolley RISE 5308, 95.5 wide
/// and 84.6 deep.
fn monitor(m: &mut Mesh, lift: f64) {
    let middle = LOWEST + LIFTS * lift;
    for x in [-1.0, 1.0] {
        let x = x * 44.0;
        m.block([x - 3.75, x + 3.75], [-42.3, 42.3], [7.4, 14.0]);
    }
    m.block([-40.25, 40.25], [-16.0, -4.0], [7.4, 14.0]);
    castors(m, [44.0, 37.0], 7.4);
    // The column, and what comes out of it.
    m.block([-14.0, 14.0], [-16.0, -4.0], [14.0, 112.0]);
    m.block(
        [-11.0, 11.0],
        [-14.0, -5.0],
        [112.0, f64::max(middle + 22.0, 113.0)],
    );
    for z in [-20.0, 14.0] {
        let z = middle + z;
        m.block([-38.0, 38.0], [-4.0, -1.0], [z, z + 6.0]);
    }
    let (w, h) = (SCREEN[0] / 2.0, SCREEN[1] / 2.0);
    m.block([-w, w], [-1.0, 4.9], [middle - h, middle + h]);
    let [a, b, c, d] = glass(lift);
    m.wire([a, b, c, d, a]);
}

/// The corners of what the monitor shows, from the top left clockwise.
pub(crate) fn glass(lift: f64) -> [Spot; 4] {
    /// Of the edge around it.
    const EDGE: f64 = 1.3;
    let [w, h] = SCREEN.map(|side| side / 2.0 - EDGE);
    let middle = LOWEST + LIFTS * lift;
    [(-w, h), (w, h), (w, -h), (-w, -h)].map(|(x, z)| [x, 4.95, middle + z])
}

/// The canvas on the easel: how high its lower and upper edges are, and half its width.
pub(crate) const CANVAS: [f64; 2] = [68.0, 166.0];
pub(crate) const HALF_CANVAS: f64 = 30.0;

/// On castors: a pad on a board that leans back on two posts, with a tray for the pens.
fn easel(m: &mut Mesh) {
    // Everything on the posts leans back with them.
    let lean = |z: f64| 10.0 - (z - 10.0) * 0.085;
    for x in [-24.0, 24.0] {
        m.block([x - 2.5, x + 2.5], [-30.0, 30.0], [5.0, 10.0]);
        m.bar([x, lean(10.0), 10.0], [x, lean(172.0), 172.0], [4.0, 4.0]);
    }
    m.block([-21.5, 21.5], [-28.0, -23.0], [5.0, 10.0]);
    castors(m, [24.0, 26.0], 5.0);
    let row = |z: f64| {
        let y = lean(z) + 2.0;
        [
            [-HALF_CANVAS, y, z],
            [HALF_CANVAS, y, z],
            [HALF_CANVAS, y + 2.0, z],
            [-HALF_CANVAS, y + 2.0, z],
        ]
    };
    m.between_floors(row(CANVAS[0]), row(CANVAS[1]));
    let y = lean(66.0) + 2.0;
    m.block([-30.0, 30.0], [y, y + 11.0], [64.0, 68.0]);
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

/// On a round foot, 134 high, blowing towards us.
fn fan(m: &mut Mesh, turned: f64) {
    let (high, r) = (112.0, 22.0);
    m.round(0.0, 0.0, 32, &[(19.0, 0.0, true), (19.0, 3.0, true)]);
    m.round(0.0, 0.0, 12, &[(1.6, 3.0, true), (1.6, high, true)]);
    m.block([-5.0, 5.0], [-9.0, 3.0], [high - 5.0, high + 5.0]);
    // The cage, with three blades about their middle.
    m.wheel([0.0, 8.0, high], r, 10.0);
    let y = 13.2;
    m.wire(arc(0.0, y, high, 4.0, [0.0, 360.0]));
    for i in 0..3 {
        let turn = f64::from(i) * 120.0 + turned;
        let at = |far: f64, angle: f64| {
            let (sin, cos) = (turn + angle).to_radians().sin_cos();
            [far * cos, y, high + far * sin]
        };
        m.wire([
            at(4.0, 70.0),
            at(11.0, 57.0),
            at(18.0, 62.0),
            at(19.5, 85.0),
            at(18.0, 108.0),
            at(11.0, 116.0),
            at(4.0, 110.0),
        ]);
    }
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
    m.wire(arc(0.0, 15.3, 78.0, 8.0, [0.0, 360.0]));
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
