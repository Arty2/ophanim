//! Things in the room that are made in a 3D program rather than in code: a GLB file each, in
//! `assets/models`, whose `README.md` says what's in one.

use std::sync::OnceLock;

use crate::form::Form;
use crate::form::glb::{Part, Rig, Turn};
use crate::mesh::{Mesh, Spot};
use crate::model::Kind;

/// What a node's called that's a hoop: a thin sheet with nothing in it, which has its lines from
/// every side.
const HOOP: &str = "hoop";
/// How the name of a node begins that's seen through, and has no lines itself.
const GLASS: &str = "glass";

/// One of them, once it's read.
#[derive(Debug)]
struct Made {
    rig: Rig,
    parts: Vec<(Part, Form)>,
}

/// How a thing is just now.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct State<'a> {
    /// How far through its animation it is, from 0 to 1.
    pub at: f64,
    /// Nodes that are turned besides that.
    pub turns: &'a [Turn<'a>],
    /// The only nodes there are, by how their names begin; all if there are none of these.
    pub only: &'a [&'a str],
    /// A node that's turned upright about its origin, and then raised by so many centimetres.
    pub upright: Option<(&'a str, f64)>,
}

impl Made {
    fn read(data: &[u8]) -> Option<Self> {
        let (rig, parts) = Rig::read(data).ok()?;
        let parts = parts.into_iter().map(|mut part| {
            let spots = std::mem::take(&mut part.spots);
            let faces = std::mem::take(&mut part.faces);
            let form = Form::as_made(&spots, &faces, std::mem::take(&mut part.sides));
            (part, form)
        });
        Some(Self {
            parts: parts.collect(),
            rig,
        })
    }

    fn build(&self, mesh: &mut Mesh, state: State<'_>) {
        let places = self.rig.at(state.at, state.turns);
        let is_there = |part: &Part| {
            state.only.is_empty() || state.only.iter().any(|only| part.name.starts_with(only))
        };
        for (part, form) in self.parts.iter().filter(|(part, _)| is_there(part)) {
            let place = part.place(&places);
            let upright = state.upright.filter(|(name, _)| *name == part.name);
            let put = |spot: Spot| {
                let Some((_, up)) = upright else {
                    return place.put(spot);
                };
                let [x, y, z] = place.put([-spot[2], spot[1], spot[0]]);
                [x, y, z + up]
            };
            if part.name.starts_with(GLASS) {
                let spots: Vec<Spot> = form.spots(0).map(put).collect();
                for side in form.sides() {
                    mesh.pane(side.corners.iter().map(|c| spots[*c as usize]));
                }
                continue;
            }
            mesh.read_part(form, part.name == HOOP, put);
            for line in &part.lines {
                mesh.wire(line.iter().copied().map(put));
            }
        }
    }
}

/// The file of this name, read once.
macro_rules! made {
    ($name:literal) => {{
        static MADE: OnceLock<Option<Made>> = OnceLock::new();
        let data = include_bytes!(concat!("../../../assets/models/", $name, ".glb"));
        MADE.get_or_init(|| Made::read(data)).as_ref()
    }};
}

/// The file of one of them; of a movable wall that with so many open ends.
fn file(kind: Kind, open_ends: u8) -> Option<&'static Made> {
    match kind {
        Kind::Chair => made!("chair"),
        Kind::StackingChair => made!("stacking-chair"),
        Kind::Stool => made!("stool"),
        Kind::Table => made!("table"),
        Kind::Sofa => made!("sofa"),
        Kind::InoxChair => made!("inox-chair"),
        Kind::CoffeeTable => made!("coffee-table"),
        Kind::Bed => made!("bed"),
        Kind::Shelf => made!("shelf"),
        Kind::Door => made!("door"),
        Kind::Wall => match open_ends {
            0 => made!("wall-0"),
            1 => made!("wall-1"),
            _ => made!("wall-2"),
        },
        Kind::MovableBoard => made!("movable-board"),
        Kind::Car => made!("car"),
        Kind::Bicycle => made!("bicycle"),
        Kind::Riser => made!("riser"),
        Kind::Steps => made!("steps"),
        Kind::Monitor => made!("monitor"),
        Kind::WallMonitor => made!("wall-monitor"),
        Kind::Easel => made!("easel"),
        Kind::Stand => made!("stand"),
        Kind::Lounge => made!("lounge"),
        Kind::Ball => made!("ball"),
        Kind::Balloon => made!("balloon"),
        Kind::Fan => made!("fan"),
        Kind::Rocket => made!("rocket"),
        _ => None,
    }
}

/// Makes one of them as it is just now. What isn't one of them makes nothing.
pub(crate) fn build(mesh: &mut Mesh, kind: Kind, state: State<'_>) {
    if let Some(made) = file(kind, 0) {
        made.build(mesh, state);
    }
}

/// Makes a movable wall with so many of its ends open.
pub(crate) fn wall(mesh: &mut Mesh, open_ends: u8) {
    if let Some(made) = file(Kind::Wall, open_ends) {
        made.build(mesh, State::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furniture;
    use crate::mesh::View;

    fn made(kind: Kind, state: f64, number: u64) -> Mesh {
        let mut mesh = Mesh::new(0.0);
        furniture::build(&mut mesh, kind, state, number);
        mesh
    }

    fn fan(degrees: f64) -> Mesh {
        made(Kind::Fan, degrees, 0)
    }

    fn assert_is(is: [Spot; 2], was: [Spot; 2], of: &str) {
        for (a, b) in is.iter().flatten().zip(was.iter().flatten()) {
            assert!((a - b).abs() < 0.02, "{of}: {is:?}, not {was:?}");
        }
    }

    /// Drawings and Play count on where each begins and ends, right, near and up: whoever
    /// changes a file sees here what they changed.
    #[test]
    fn all_are_as_large_as_ever_and_where_they_were() {
        for (kind, from, to) in [
            (Kind::Chair, [0.0, -25.0, 0.0], [52.0, 25.0, 85.0]),
            (Kind::StackingChair, [0.6, -24.4, 0.6], [52.6, 24.4, 80.0]),
            (Kind::Stool, [-20.0, -20.0, -0.1], [20.0, 20.0, 45.0]),
            (Kind::Table, [0.0, -40.0, 0.0], [200.0, 40.0, 72.5]),
            (Kind::Sofa, [-97.76, -42.76, 0.0], [97.76, 42.76, 83.6]),
            (Kind::InoxChair, [-36.26, -42.76, 0.0], [36.26, 42.76, 83.6]),
            (
                Kind::CoffeeTable,
                [-41.36, -41.36, 0.0],
                [41.36, 41.36, 48.0],
            ),
            (Kind::Bed, [0.0, -47.0, 0.0], [210.0, 47.0, 60.0]),
            (Kind::Shelf, [0.0, -31.25, 0.0], [110.0, 33.75, 175.0]),
            (Kind::Door, [0.0, -5.9, 0.0], [90.0, 5.9, 210.0]),
            (Kind::Wall, [-80.0, -41.2, 0.0], [80.0, 41.2, 300.0]),
            (
                Kind::MovableBoard,
                [-60.76, -40.0, 0.0],
                [60.76, 40.0, 206.0],
            ),
            (Kind::Car, [0.0, -79.8, 0.0], [397.8, 79.8, 137.0]),
            (Kind::Bicycle, [0.0, -28.0, 0.0], [175.0, 28.0, 103.0]),
            (Kind::Riser, [-50.0, -25.0, 0.0], [50.0, 25.0, 25.0]),
            (Kind::Steps, [0.0, -25.75, 0.0], [78.0, 25.75, 170.0]),
            (Kind::Easel, [-30.0, -36.0, 0.0], [30.0, 30.0, 190.0]),
            (Kind::Lounge, [-37.0, -29.5, 0.0], [37.0, 33.0, 76.5]),
            (Kind::Ball, [-11.0, -11.0, 0.0], [11.0, 11.0, 22.0]),
            (Kind::Balloon, [-15.0, -15.0, 0.0], [15.0, 15.0, 104.0]),
            (Kind::Fan, [-22.0, -19.0, 0.0], [22.0, 19.0, 134.0]),
            (Kind::Rocket, [-30.0, -30.0, 0.0], [30.0, 30.0, 125.0]),
        ] {
            assert_is(
                made(kind, 0.0, 0).extent(),
                [from, to],
                &format!("{kind:?}"),
            );
        }
        for open in 0..=furniture::WALL_ENDS {
            let is = made(Kind::Wall, open.into(), 0).extent();
            assert_is(is, made(Kind::Wall, 0.0, 0).extent(), "a wall");
        }
    }

    #[test]
    fn a_bicycle_and_the_stand_are_solid_all_over() {
        // Lines alone have no body in Cell and Clay, and hide nothing.
        let has_body = |kind: Kind, [from, to]: [Spot; 2]| {
            made(kind, 0.0, 0).triangles().iter().any(|side| {
                let is_in = |c: Spot| (0..3).all(|k| (from[k]..=to[k]).contains(&c[k]));
                side.iter().all(|(at, _)| is_in(*at))
            })
        };
        for (what, from, to) in [
            ("rear wheel", [-0.1, -2.0, -0.1], [12.0, 2.0, 71.0]),
            ("front wheel", [163.0, -2.0, -0.1], [175.1, 2.0, 71.0]),
            ("saddle", [45.0, -8.0, 92.0], [74.0, 8.0, 97.0]),
            ("handlebar", [103.0, -29.0, 98.0], [124.0, 29.0, 104.0]),
        ] {
            assert!(has_body(Kind::Bicycle, [from, to]), "{what}");
        }
        // From the column to each leg.
        for degrees in [30.0_f64, 150.0, 270.0] {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let [x, y] = [cos, sin].map(|v| v * 15.0);
            let from = [x.min(0.0) - 2.0, y.min(0.0) - 2.0, 6.0];
            let to = [x.max(0.0) + 2.0, y.max(0.0) + 2.0, 16.0];
            assert!(has_body(Kind::Stand, [from, to]), "{degrees}");
        }
    }

    #[test]
    fn what_turns_on_a_bicycle_turns_where_it_is() {
        let ridden = |wheels: f64, cranks: f64, steering: f64| {
            let mut mesh = Mesh::new(0.0);
            let ridden = furniture::Ridden {
                wheels,
                cranks,
                steering,
            };
            furniture::bicycle(&mut mesh, ridden);
            mesh
        };
        let still = made(Kind::Bicycle, 0.0, 0);
        assert_is(ridden(0.0, 0.0, 0.0).extent(), still.extent(), "still");
        // It stays on the floor, as long as it is: a wheel has 24 corners.
        assert_is(ridden(75.0, 90.0, 0.0).extent(), still.extent(), "going");
        // A spoke that's level goes down ahead: the first is 15 degrees up from there.
        let spoke = |mesh: &Mesh| {
            let end = mesh.wires().iter().flatten();
            let is_front = |s: &&Spot| (s[0] - 140.0).hypot(s[2] - 35.0) > 30.0 && s[0] > 105.0;
            end.filter(is_front)
                .map(|s| (s[2] - 35.0).atan2(s[0] - 140.0).to_degrees())
                .map(|a| a.rem_euclid(30.0))
                .fold(f64::MAX, f64::min)
        };
        let gone = (spoke(&still) - spoke(&ridden(10.0, 0.0, 0.0))).rem_euclid(30.0);
        assert!((gone - 10.0).abs() < 0.1, "{gone}");
        // Steered toward the near side, its front wheel is there; its axle stays where it is.
        let steered = ridden(0.0, 0.0, 40.0);
        let front = |mesh: &Mesh| {
            let sides = mesh.triangles();
            let spots = sides.iter().flat_map(|side| side.map(|(at, _)| at));
            let ahead = spots.max_by(|a, b| a[0].total_cmp(&b[0]));
            ahead.unwrap()
        };
        assert!(front(&still)[1].abs() < 2.0);
        assert!(front(&steered)[1] > 15.0, "{:?}", front(&steered));
    }

    #[test]
    fn a_wheel_has_its_outline_all_round_from_everywhere() {
        // At 30 degrees some sides of its tire are seen right from their edge.
        for turn in [-60.0_f64, -30.0, 0.0, 15.0, 30.0, 45.0, 60.0] {
            let mut mesh = Mesh::new(turn);
            furniture::bicycle(&mut mesh, furniture::Ridden::default());
            let (sin, cos) = turn.to_radians().sin_cos();
            mesh.map(|[x, y, z]| [x * cos - y * sin, x * sin + y * cos, z], false);
            let (lines, _) = mesh.seen(View::Front);
            // Ahead of the front axle nothing's before it.
            for degrees in -70..=70 {
                let (up, ahead) = f64::from(degrees).to_radians().sin_cos();
                let p = crate::geom::pt((140.0 + 34.7 * ahead) * cos, -35.0 - 34.7 * up);
                let parts = lines.iter().flat_map(|line| line.windows(2));
                let far = parts.map(|w| crate::geom::segment_distance(p, w[0], w[1]));
                assert!(far.fold(f64::MAX, f64::min) < 1.7, "{turn} {degrees}");
            }
        }
    }

    /// `play/fans.rs` counts on these.
    #[test]
    fn the_fan_turns_as_it_did_in_code() {
        // It has three blades, so a third of the way round it looks the same, and halfway to
        // there it doesn't.
        let long = |degrees: f64| {
            let (lines, _) = fan(degrees).seen(View::Front);
            let parts = lines.iter().flat_map(|line| line.windows(2));
            parts.map(|w| w[0].dist(w[1])).sum::<f64>()
        };
        assert!((long(0.0) - long(120.0)).abs() < 0.5);
        assert!((long(0.0) - long(480.0)).abs() < 0.5);
        assert!((long(0.0) - long(60.0)).abs() > 5.0);
        // The hoop shows from the side as well.
        assert!(!fan(0.0).rims().is_empty());
    }

    #[test]
    fn the_wheels_of_the_car_turn_about_their_axles() {
        // A whole turn on it looks the same, and halfway to there it doesn't.
        let lines = |degrees: f64| made(Kind::Car, degrees, 0).wires().to_vec();
        let is_same = |a: &[Vec<Spot>], b: &[Vec<Spot>]| {
            let both = a.iter().flatten().zip(b.iter().flatten());
            let mut off = both.flat_map(|(p, q)| p.iter().zip(q).map(|(p, q)| (p - q).abs()));
            off.all(|off| off < 0.02)
        };
        assert!(is_same(&lines(0.0), &lines(360.0)));
        assert!(!is_same(&lines(0.0), &lines(180.0)));
        // They stay on the floor and within the car.
        let still = made(Kind::Car, 0.0, 0).extent();
        for degrees in [5.0, 90.0, 200.0] {
            let turned = made(Kind::Car, degrees, 0).extent();
            for (a, b) in still.iter().flatten().zip(turned.iter().flatten()) {
                assert!((a - b).abs() < 0.3, "{degrees}: {turned:?}, not {still:?}");
            }
        }
        // The front's at the left, so going ahead what's on top of them goes there.
        let top = |mesh: &Mesh| {
            let spots = mesh.wires().iter().flatten();
            let on_wheel = spots.filter(|[x, y, z]| {
                (x - 74.0).abs() < 18.0 && (*y - 72.2).abs() < 0.1 && *z < 46.0
            });
            on_wheel.fold([0.0; 3], |a, b| if b[2] > a[2] { *b } else { a })[0]
        };
        assert!(top(&made(Kind::Car, 15.0, 0)) < top(&made(Kind::Car, 0.0, 0)) - 1.0);
    }

    /// Whether a thing has a line from one spot to another.
    fn has_line(mesh: &Mesh, [a, b]: [Spot; 2]) -> bool {
        let is_at = |p: Spot, q: Spot| p.iter().zip(q).all(|(p, q)| (p - q).abs() < 0.02);
        let mut lines = mesh.wires().iter().flat_map(|wire| wire.windows(2));
        lines.any(|w| is_at(w[0], a) && is_at(w[1], b) || is_at(w[0], b) && is_at(w[1], a))
    }

    #[test]
    fn each_screen_is_where_seraphim_shows_its_picture() {
        for kind in [Kind::Monitor, Kind::WallMonitor] {
            for (number, lift, portrait) in [
                (0, 0.0, false),
                (1, 0.0, false),
                (0, 0.5, false),
                (0, 0.0, true),
                (1, 0.7, true),
                (0, 1.0, true),
            ] {
                let mut mesh = Mesh::new(0.0);
                if portrait {
                    furniture::upright(&mut mesh, kind, lift, number);
                } else {
                    furniture::build(&mut mesh, kind, lift, number);
                }
                let glass = furniture::glass(kind, portrait, lift, number);
                for i in 0..4 {
                    let edge = [glass[i], glass[(i + 1) % 4]];
                    assert!(has_line(&mesh, edge), "{kind:?} {number} {lift} {portrait}");
                }
                // Only the one that's shown is there.
                assert_eq!(mesh.wires().len(), 1, "{kind:?} {number}");
            }
        }
    }

    #[test]
    fn what_has_a_lift_goes_up_with_its_foot_on_the_floor() {
        let ends = |lift: f64| made(Kind::Stand, lift, 0).extent().map(|spot| spot[2]);
        let [[foot, low], [still, high]] = [ends(0.0), ends(1.0)];
        assert!((foot - still).abs() < 0.01);
        assert!((high - low - furniture::STAND_LIFTS).abs() < 0.01);
    }

    #[test]
    fn what_stands_or_sits_on_them_finds_a_side_there() {
        // How high a level side is over a spot, the nearest to where it should be.
        let is_level_at = |kind: Kind, [x, y, z]: Spot| {
            made(kind, 0.0, 0).triangles().iter().any(|side| {
                let corners = side.map(|(at, _)| at);
                let is_level = corners.iter().all(|c| (c[2] - z).abs() < 0.02);
                let turn = |i: usize| {
                    let ([ax, ay, _], [bx, by, _]) = (corners[i], corners[(i + 1) % 3]);
                    (bx - ax) * (y - ay) - (by - ay) * (x - ax)
                };
                let turns = [0, 1, 2].map(turn);
                is_level && (turns.iter().all(|t| *t >= 0.0) || turns.iter().all(|t| *t <= 0.0))
            })
        };
        for ([from, to], high) in furniture::STEPS {
            for x in [from + 0.5, to - 0.5] {
                assert!(is_level_at(Kind::Steps, [x, 1.0, high]), "{x} {high}");
            }
        }
        for (kind, x) in [
            (Kind::InoxChair, 1.0),
            (Kind::Sofa, -50.0),
            (Kind::Sofa, 50.0),
        ] {
            assert!(
                is_level_at(kind, [x, 1.0, furniture::INOX_SEAT]),
                "{kind:?}"
            );
        }
        let [low, high] = furniture::CANVAS;
        for z in [low, high] {
            let ends = [-1.0, 1.0].map(|side| {
                let x = side * furniture::HALF_CANVAS;
                [x, furniture::canvas_face(z), z]
            });
            let easel = made(Kind::Easel, 0.0, 0);
            assert!(easel.has_edge(ends), "{z}");
        }
    }

    #[test]
    fn round_things_have_no_lines_along_them_and_glass_none_at_all() {
        // The balloon: its outline, the neck and the string, but none of the rings it's made of.
        let long = |lines: &[Vec<crate::geom::Pt>]| {
            let parts = lines.iter().flat_map(|line| line.windows(2));
            parts.map(|w| w[0].dist(w[1])).sum::<f64>()
        };
        let balloon = made(Kind::Balloon, 0.0, 0);
        assert!(long(&balloon.seen(View::Front).0) < 200.0);
        assert!(long(&balloon.net(View::Front).0) > 600.0);
        // Four side windows and two others on the car, and the table's top.
        assert_eq!(made(Kind::Car, 0.0, 0).glass().len(), 6);
        assert_eq!(made(Kind::CoffeeTable, 0.0, 0).glass().len(), 1);
        // A line that goes on is one, as it's a tube in Clay: two rods of the chair and the bar
        // between them.
        assert_eq!(made(Kind::StackingChair, 0.0, 0).wires().len(), 3);
    }
}
