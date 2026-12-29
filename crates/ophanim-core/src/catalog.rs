//! The things that come with Ophanim, at their real size.

use std::f64::consts::TAU;

use crate::drawing::{Motion, Shape, Traits};
use crate::geom::{Bounds, Pt, pt};
use crate::mesh::View;
use crate::model::{Kind, Model};
use crate::size::further;

/// Where a thing belongs, and how the tray groups it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Stands on the floor.
    Room,
    /// Moves while the drawing plays.
    Play,
    /// How one of those to play with that's flat is seen from above.
    Above,
}

/// Things that are much alike, which stand together in the tray, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Alike {
    People,
    Animals,
    Seats,
    /// To put something on, or in.
    Tables,
    /// To show or hold something.
    Stands,
    Plants,
    /// Parts of the room itself, and what's stepped on.
    Built,
    Vehicles,
    Toys,
}

/// A piece of a flat drawing, in centimetres from the thing's bottom left, up.
#[derive(Debug, Clone, Copy)]
enum Part {
    Line(&'static [(f64, f64)]),
    /// Left, bottom, width, height.
    Frame(f64, f64, f64, f64),
    /// Middle and radius.
    Round(f64, f64, f64),
}

use Part::{Frame, Line, Round};

/// The text id of what things of this kind are called; `None` for one from a file.
pub fn name_of(kind: Kind) -> Option<&'static str> {
    let mut things = THINGS.iter();
    things.find(|t| t.kind() == Some(kind)).map(|t| t.id)
}

/// What it's made of.
#[derive(Debug, Clone, Copy)]
enum Made {
    /// In the room, from wherever it's seen.
    Model(Kind),
    /// Flat.
    Parts(&'static [Part]),
    /// Two flat parts that move on their own: a seesaw on its foot.
    Seesaw,
}

#[derive(Debug, Clone, Copy)]
pub struct Thing {
    /// Its name's text id.
    pub id: &'static str,
    /// What it can be asked for by; the first is its name.
    pub words: &'static [&'static str],
    pub group: Group,
    made: Made,
    /// How it moves, before it's placed anywhere.
    motion: Motion,
}

const fn room(id: &'static str, words: &'static [&'static str], kind: Kind) -> Thing {
    Thing {
        id,
        words,
        group: Group::Room,
        made: Made::Model(kind),
        motion: Motion::Fixed,
    }
}

const fn toy(
    id: &'static str,
    words: &'static [&'static str],
    kind: Kind,
    motion: Motion,
) -> Thing {
    Thing {
        id,
        words,
        group: Group::Play,
        made: Made::Model(kind),
        motion,
    }
}

const fn flat(
    id: &'static str,
    words: &'static [&'static str],
    group: Group,
    made: Made,
    motion: Motion,
) -> Thing {
    Thing {
        id,
        words,
        group,
        made,
        motion,
    }
}

/// Everything there is.
pub const THINGS: &[Thing] = &[
    room(
        "thing-person",
        &["person", "human", "man", "woman"],
        Kind::Person,
    ),
    room(
        "thing-sitting",
        &["sitting person", "sitter", "sitting"],
        Kind::Sitting,
    ),
    room("thing-child", &["child", "kid"], Kind::Child),
    room("thing-chair", &["chair", "seat"], Kind::Chair),
    room(
        "thing-stacking-chair",
        &["stacking chair", "stackable chair", "metal chair"],
        Kind::StackingChair,
    ),
    room(
        "thing-lounge",
        &["lounge chair", "armchair", "swan chair"],
        Kind::Lounge,
    ),
    room("thing-stool", &["stool"], Kind::Stool),
    room("thing-table", &["table", "desk"], Kind::Table),
    room("thing-sofa", &["sofa", "couch", "settee"], Kind::Sofa),
    room(
        "thing-inox-chair",
        &["inox chair", "steel chair"],
        Kind::InoxChair,
    ),
    room(
        "thing-coffee-table",
        &["coffee table", "glass table", "low table"],
        Kind::CoffeeTable,
    ),
    room("thing-bed", &["bed"], Kind::Bed),
    room(
        "thing-shelf",
        &["shelf", "bookcase", "shelves", "cupboard", "wardrobe"],
        Kind::Shelf,
    ),
    room(
        "thing-monitor",
        &["monitor", "television", "tv"],
        Kind::Monitor,
    ),
    room(
        "thing-wall-monitor",
        &["wall monitor", "video wall", "videowall"],
        Kind::WallMonitor,
    ),
    room(
        "thing-easel",
        &["easel", "flip chart", "flipchart"],
        Kind::Easel,
    ),
    room(
        "thing-stand",
        &[
            "stand",
            "tripod stand",
            "music stand",
            "laptop stand",
            "projector stand",
        ],
        Kind::Stand,
    ),
    room(
        "thing-strelitzia",
        &["strelitzia", "plant", "planter", "flower pot"],
        Kind::Strelitzia,
    ),
    room("thing-monstera", &["monstera"], Kind::Monstera),
    room("thing-fan", &["fan"], Kind::Fan),
    room(
        "thing-riser",
        &["stage riser", "riser", "stage", "podium"],
        Kind::Riser,
    ),
    room(
        "thing-steps",
        &["steps", "stairs", "stepladder", "library steps"],
        Kind::Steps,
    ),
    room("thing-door", &["door", "swing door"], Kind::Door),
    room(
        "thing-wall",
        &["movable wall", "wall", "partition"],
        Kind::Wall,
    ),
    room(
        "thing-movable-board",
        &["movable board", "board", "whiteboard", "pinboard"],
        Kind::MovableBoard,
    ),
    room("thing-car", &["car", "auto", "alfasud"], Kind::Car),
    room(
        "thing-bicycle",
        &["bicycle", "bike", "cycle"],
        Kind::Bicycle,
    ),
    room("thing-tree", &["tree"], Kind::Tree),
    room("thing-cat", &["cat", "kitten"], Kind::Cat),
    room("thing-dog", &["dog", "puppy"], Kind::Dog),
    toy(
        "thing-ball",
        &["ball", "football"],
        Kind::Ball,
        Motion::Loose,
    ),
    flat(
        "thing-seesaw",
        &["seesaw", "teeter"],
        Group::Play,
        Made::Seesaw,
        Motion::Fixed,
    ),
    toy(
        "thing-balloon",
        &["balloon"],
        Kind::Balloon,
        Motion::Propeller,
    ),
    flat(
        "thing-spring",
        &["spring"],
        Group::Play,
        Made::Parts(&[Line(&[
            (0.0, 0.0),
            (0.0, 10.0),
            (12.0, 16.0),
            (-12.0, 28.0),
            (12.0, 40.0),
            (-12.0, 52.0),
            (12.0, 64.0),
            (-12.0, 76.0),
            (0.0, 84.0),
            (0.0, 100.0),
        ])]),
        Motion::Spring,
    ),
    toy("thing-rocket", &["rocket"], Kind::Rocket, Motion::Propeller),
    flat(
        "thing-seesaw-plan",
        &["seesaw from above"],
        Group::Above,
        Made::Parts(&[
            Frame(0.0, 0.0, 300.0, 30.0),
            Frame(135.0, -5.0, 30.0, 40.0),
            Line(&[(150.0, -5.0), (150.0, 35.0)]),
        ]),
        Motion::Fixed,
    ),
    flat(
        "thing-spring-plan",
        &["spring from above"],
        Group::Above,
        Made::Parts(&[Round(12.0, 12.0, 12.0), Round(12.0, 12.0, 9.0)]),
        Motion::Fixed,
    ),
];

/// Straight pieces a full circle is drawn with.
const SIDES: u32 = 48;

impl Part {
    fn line(self) -> Vec<Pt> {
        match self {
            Line(points) => points.iter().map(|(x, y)| pt(*x, *y)).collect(),
            Frame(x, y, w, h) => vec![
                pt(x, y),
                pt(x + w, y),
                pt(x + w, y + h),
                pt(x, y + h),
                pt(x, y),
            ],
            Round(x, y, r) => {
                let corner = |i: u32| {
                    let (sin, cos) = (f64::from(i % SIDES) / f64::from(SIDES) * TAU).sin_cos();
                    pt(x + r * cos, y + r * sin)
                };
                (0..=SIDES).map(corner).collect()
            }
        }
    }
}

/// The number of the tree that's shown in the gallery.
const SHOWN: u64 = 3;

/// A width and maybe a height, millimetres, or its own size. From above the height is how
/// deep it is.
pub type Size = Option<(f64, Option<f64>)>;

impl Thing {
    /// Whether no two of it are the same.
    pub fn varies(&self) -> bool {
        self.kind().is_some_and(Kind::varies)
    }

    /// What it is in the room; `None` for one that's flat.
    pub fn kind(&self) -> Option<Kind> {
        match self.made {
            Made::Model(kind) => Some(kind),
            Made::Parts(_) | Made::Seesaw => None,
        }
    }

    /// The thing that shows this one from there: itself, or another flat drawing.
    pub fn seen_from(&'static self, view: View) -> &'static Self {
        if view != View::Above || self.kind().is_some() {
            return self;
        }
        let is_it = |t: &&Self| t.id.strip_suffix("-plan") == Some(self.id);
        THINGS.iter().find(is_it).unwrap_or(self)
    }

    /// Its shapes with their traits, as they're seen on a wall, standing at `at`: the middle
    /// of their bottom edge. A `size` in millimetres stretches it; without a height the
    /// proportions stay.
    pub fn placed(&self, at: Pt, size: Size) -> Vec<(Shape, Traits)> {
        self.placed_as(at, size, 0, View::Front)
    }

    /// The one with this number, of a thing that [is always another](Self::varies). From above
    /// `at` is the middle of all of it.
    pub fn placed_as(&self, at: Pt, size: Size, number: u64, view: View) -> Vec<(Shape, Traits)> {
        let traits = |shape: &Shape| Traits {
            motion: self.motion,
            role: shape.role(),
            ..Traits::default()
        };
        if let Made::Model(kind) = self.made {
            let model = Model::new(kind, view, at, number);
            let natural = model.size();
            let (across, up) = match view {
                View::Above => (natural[0], natural[1]),
                View::Left | View::Right => (natural[1], natural[2]),
                // At a slant all of it is scaled alike, by its width.
                View::Isometric => (natural[0], natural[0]),
                View::Front | View::Back => (natural[0], natural[2]),
            };
            let k = match size {
                None => pt(1.0, 1.0),
                Some((h, None)) if kind.is_known_by_height() => pt(1.0, 1.0) * (h / natural[2]),
                Some((w, None)) => pt(w / across, w / across),
                Some((w, Some(h))) if kind.keeps_proportions() => {
                    pt(1.0, 1.0) * further(w / across, h / up)
                }
                Some((w, Some(h))) => pt(w / across, h / up),
            };
            let model = model.map(|p| at + pt((p.x - at.x) * k.x, (p.y - at.y) * k.y));
            let shape = Shape::Model(model);
            let traits = traits(&shape);
            return vec![(shape, traits)];
        }
        let mut shapes = self.flat_shapes();
        let all = shapes.iter().map(|(s, _)| s.frame()).reduce(Bounds::union);
        let Some(all) = all else {
            return shapes;
        };
        let k = match size {
            None => pt(1.0, 1.0),
            Some((w, None)) => pt(w / all.width(), w / all.width()),
            Some((w, Some(h))) => pt(w / all.width(), h / all.height()),
        };
        let foot = match self.group {
            Group::Above => all.center(),
            Group::Room | Group::Play => pt(all.center().x, all.max.y),
        };
        for (shape, traits) in &mut shapes {
            let f = |p: Pt| at + pt((p.x - foot.x) * k.x, (p.y - foot.y) * k.y);
            *shape = shape.map(f);
            *traits = traits.map(f);
        }
        shapes
    }

    fn flat_shapes(&self) -> Vec<(Shape, Traits)> {
        let mm = |p: Pt| pt(p.x * 10.0, p.y * -10.0);
        match self.made {
            Made::Model(_) => Vec::new(),
            Made::Parts(parts) => {
                let lines = parts
                    .iter()
                    .map(|p| p.line().into_iter().map(mm).collect())
                    .collect();
                let traits = Traits {
                    motion: self.motion,
                    ..Traits::default()
                };
                vec![(Shape::Figure { lines }, traits)]
            }
            Made::Seesaw => {
                let foot = Shape::Polygon {
                    points: [(135.0, 0.0), (165.0, 0.0), (150.0, 45.0)]
                        .map(|(x, y)| mm(pt(x, y)))
                        .to_vec(),
                };
                let board = Shape::Rect {
                    a: mm(pt(0.0, 51.0)),
                    b: mm(pt(300.0, 45.0)),
                    turn: 0.0,
                };
                let hinge = Traits {
                    motion: Motion::Hinge(mm(pt(150.0, 48.0))),
                    ..Traits::default()
                };
                vec![(foot, Traits::default()), (board, hinge)]
            }
        }
    }

    /// What it's much alike to.
    pub fn alike(&self) -> Alike {
        let Some(kind) = self.kind() else {
            return Alike::Toys;
        };
        match kind {
            Kind::Person | Kind::Sitting | Kind::Child => Alike::People,
            Kind::Cat | Kind::Dog => Alike::Animals,
            Kind::Chair
            | Kind::StackingChair
            | Kind::InoxChair
            | Kind::Lounge
            | Kind::Stool
            | Kind::Sofa => Alike::Seats,
            Kind::Table | Kind::CoffeeTable | Kind::Bed | Kind::Shelf => Alike::Tables,
            Kind::Monitor | Kind::WallMonitor | Kind::Easel | Kind::Stand | Kind::Fan => {
                Alike::Stands
            }
            Kind::Strelitzia | Kind::Monstera | Kind::Tree => Alike::Plants,
            Kind::Riser | Kind::Steps | Kind::Door | Kind::Wall | Kind::MovableBoard => {
                Alike::Built
            }
            Kind::Car | Kind::Bicycle => Alike::Vehicles,
            _ => Alike::Toys,
        }
    }

    /// The things of a group as the tray has them: those that are alike together, each from
    /// the smallest to the largest.
    pub fn shelf(group: Group) -> Vec<&'static Self> {
        let mut things: Vec<_> = THINGS.iter().filter(|t| t.group == group).collect();
        things.sort_by_cached_key(|t| (t.alike(), t.longest().round() as u64));
        things
    }

    /// The longer of its sides, millimetres: how large it is among the others.
    pub fn longest(&self) -> f64 {
        let around = Bounds::around(self.lines(View::Front).into_iter().flatten());
        around.map_or(0.0, |b| b.width().max(b.height()))
    }

    /// Its lines, for a small picture of it.
    pub fn lines(&self, view: View) -> Vec<Vec<Pt>> {
        let shapes = self.placed_as(Pt::default(), None, SHOWN, view);
        shapes.iter().flat_map(|(s, _)| s.lines()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::{Drawing, Object, ObjectId, Rgb, Style};

    #[test]
    fn every_thing_stands_where_it_is_put_and_can_be_saved() {
        let mut words = std::collections::HashSet::new();
        for thing in THINGS {
            for word in thing.words {
                assert!(words.insert(word), "{word} twice");
                assert_eq!(word.to_lowercase(), *word);
            }
            let shapes = thing.placed(pt(5000.0, 0.0), None);
            let objects = shapes.iter().zip(0..).map(|((shape, traits), i)| Object {
                id: ObjectId(i),
                style: Style {
                    color: Rgb::WHITE,
                    width: 5.0,
                    dash: Default::default(),
                    heads: crate::heads::Heads::None,
                },
                shape: shape.clone(),
                traits: *traits,
                paint: None,
            });
            assert!(Drawing::from_objects(objects.collect()).is_some());
            let all = shapes.iter().map(|(s, _)| s.frame());
            let all = all.reduce(Bounds::union).unwrap();
            assert!((all.center().x - 5000.0).abs() < 1e-6, "{}", thing.id);
            let foot = if thing.group == Group::Above {
                all.center().y
            } else {
                all.max.y
            };
            assert!(foot.abs() < 1e-6, "{}", thing.id);
        }
    }

    #[test]
    fn in_the_tray_things_that_are_alike_are_together_by_size() {
        for group in [Group::Room, Group::Play] {
            let shelf = Thing::shelf(group);
            let is_in_order = |w: &[&Thing]| {
                let [a, b] = [w[0], w[1]].map(|t| (t.alike(), t.longest().round()));
                a.0 < b.0 || a.0 == b.0 && a.1 <= b.1
            };
            assert!(shelf.windows(2).all(is_in_order));
            // Only what's to play with may be of no other kind.
            let toys = shelf.iter().filter(|t| t.alike() == Alike::Toys);
            assert_eq!(toys.count() > 0, group == Group::Play);
        }
    }

    #[test]
    fn everything_is_there_from_the_front_and_from_above() {
        let is_flat = |t: &&Thing| t.kind().is_none() && t.group != Group::Above;
        for thing in THINGS.iter().filter(is_flat) {
            assert_ne!(thing.seen_from(View::Above).id, thing.id);
        }
        for kind in Kind::ALL {
            assert_eq!(THINGS.iter().filter(|t| t.kind() == Some(kind)).count(), 1);
        }
    }

    #[test]
    fn a_door_is_as_large_as_doors_are_or_as_asked() {
        let door = THINGS.iter().find(|t| t.id == "thing-door").unwrap();
        let size = |size| {
            let b = door.placed(Pt::default(), size)[0].0.frame();
            (b.width().round(), b.height().round())
        };
        assert_eq!(size(None), (900.0, 2100.0));
        assert_eq!(size(Some((800.0, Some(2000.0)))), (800.0, 2000.0));
        assert_eq!(size(Some((450.0, None))), (450.0, 1050.0));
    }
}
