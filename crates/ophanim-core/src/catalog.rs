//! The things that come with Ophanim, as line drawings at their real size.

use crate::drawing::{Motion, Shape, Traits};
use crate::geom::{Bounds, Pt, pt};
use crate::symbol::Symbol;

/// Where a thing belongs, and how the tray groups it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Seen from the front, standing on the floor.
    Wall,
    /// Seen from above.
    Plan,
    /// Moves while the drawing plays.
    Play,
}

/// A piece of a drawing, in centimetres from the thing's bottom left, up.
#[derive(Debug, Clone, Copy)]
enum Part {
    Line(&'static [(f64, f64)]),
    /// Left, bottom, width, height.
    Frame(f64, f64, f64, f64),
    /// Middle and radius.
    Round(f64, f64, f64),
    /// Middle, radius, and from which to which angle: degrees, counterclockwise from the right.
    Arc(f64, f64, f64, f64, f64),
}

use Part::{Arc, Frame, Line, Round};

/// What it's made of.
#[derive(Debug, Clone, Copy)]
enum Made {
    Parts(&'static [Part]),
    Person(Symbol),
    /// One true shape of so many centimetres, which physics likes better than lines.
    Circle(f64),
    Rect(f64, f64),
    /// Two parts that are drawn as they are, but move on their own: a seesaw on its foot.
    Seesaw,
}

/// How it moves, before it's placed anywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moves {
    No,
    Loose,
    Propeller,
    /// A line that's a spring.
    Spring,
}

#[derive(Debug, Clone, Copy)]
pub struct Thing {
    /// Its name's text id.
    pub id: &'static str,
    /// What it can be asked for by; the first is its name.
    pub words: &'static [&'static str],
    pub group: Group,
    made: Made,
    moves: Moves,
}

const fn still(
    id: &'static str,
    words: &'static [&'static str],
    group: Group,
    parts: &'static [Part],
) -> Thing {
    Thing {
        id,
        words,
        group,
        made: Made::Parts(parts),
        moves: Moves::No,
    }
}

const fn toy(id: &'static str, words: &'static [&'static str], made: Made, moves: Moves) -> Thing {
    Thing {
        id,
        words,
        group: Group::Play,
        made,
        moves,
    }
}

const fn person(id: &'static str, words: &'static [&'static str], symbol: Symbol) -> Thing {
    Thing {
        id,
        words,
        group: Group::Wall,
        made: Made::Person(symbol),
        moves: Moves::No,
    }
}

/// Everything there is.
pub const THINGS: &[Thing] = &[
    person(
        "thing-person",
        &["person", "human", "man", "woman"],
        Symbol::Person,
    ),
    person("thing-desk", &["desk", "office", "workplace"], Symbol::Desk),
    still(
        "thing-child",
        &["child", "kid"],
        Group::Wall,
        &[
            Round(16.0, 111.0, 9.0),
            Line(&[
                (7.0, 0.0),
                (7.0, 50.0),
                (2.0, 50.0),
                (2.0, 88.0),
                (8.0, 98.0),
                (24.0, 98.0),
                (30.0, 88.0),
                (30.0, 50.0),
                (25.0, 50.0),
                (25.0, 0.0),
                (7.0, 0.0),
            ]),
            Line(&[(16.0, 0.0), (16.0, 48.0)]),
        ],
    ),
    still(
        "thing-chair",
        &["chair", "seat", "stool"],
        Group::Wall,
        &[
            Line(&[(3.0, 0.0), (3.0, 45.0), (0.0, 90.0)]),
            Line(&[(42.0, 0.0), (42.0, 45.0)]),
            Frame(0.0, 42.0, 45.0, 4.0),
            Line(&[(3.0, 20.0), (42.0, 20.0)]),
        ],
    ),
    still(
        "thing-table",
        &["table"],
        Group::Wall,
        &[
            Frame(0.0, 71.0, 160.0, 4.0),
            Frame(6.0, 0.0, 6.0, 71.0),
            Frame(148.0, 0.0, 6.0, 71.0),
        ],
    ),
    still(
        "thing-sofa",
        &["sofa", "couch", "settee"],
        Group::Wall,
        &[
            Line(&[(22.0, 60.0), (22.0, 82.0), (188.0, 82.0), (188.0, 60.0)]),
            Frame(0.0, 8.0, 22.0, 52.0),
            Frame(188.0, 8.0, 22.0, 52.0),
            Frame(22.0, 24.0, 83.0, 20.0),
            Frame(105.0, 24.0, 83.0, 20.0),
            Line(&[(22.0, 8.0), (188.0, 8.0)]),
            Line(&[(8.0, 8.0), (8.0, 0.0)]),
            Line(&[(202.0, 8.0), (202.0, 0.0)]),
        ],
    ),
    still(
        "thing-bed",
        &["bed"],
        Group::Wall,
        &[
            Frame(0.0, 0.0, 5.0, 100.0),
            Frame(5.0, 18.0, 200.0, 14.0),
            Frame(5.0, 32.0, 200.0, 20.0),
            Frame(12.0, 52.0, 48.0, 12.0),
            Line(&[(200.0, 0.0), (200.0, 18.0)]),
        ],
    ),
    still(
        "thing-shelf",
        &["shelf", "bookcase", "shelves"],
        Group::Wall,
        &[
            Frame(0.0, 0.0, 80.0, 202.0),
            Line(&[(0.0, 40.0), (80.0, 40.0)]),
            Line(&[(0.0, 80.0), (80.0, 80.0)]),
            Line(&[(0.0, 120.0), (80.0, 120.0)]),
            Line(&[(0.0, 160.0), (80.0, 160.0)]),
        ],
    ),
    still(
        "thing-door",
        &["door"],
        Group::Wall,
        &[
            Frame(0.0, 0.0, 90.0, 210.0),
            Frame(12.0, 115.0, 66.0, 80.0),
            Frame(12.0, 15.0, 66.0, 75.0),
            Round(81.0, 102.0, 3.0),
        ],
    ),
    still(
        "thing-window",
        &["window"],
        Group::Wall,
        &[
            Frame(0.0, 0.0, 120.0, 120.0),
            Frame(6.0, 6.0, 51.0, 108.0),
            Frame(63.0, 6.0, 51.0, 108.0),
        ],
    ),
    still(
        "thing-wall",
        &["wall"],
        Group::Wall,
        &[Frame(0.0, 0.0, 400.0, 260.0)],
    ),
    still(
        "thing-car",
        &["car", "auto"],
        Group::Wall,
        &[
            Line(&[
                (55.0, 22.0),
                (3.0, 25.0),
                (0.0, 62.0),
                (12.0, 84.0),
                (92.0, 96.0),
                (150.0, 143.0),
                (290.0, 146.0),
                (365.0, 100.0),
                (418.0, 88.0),
                (428.0, 60.0),
                (425.0, 25.0),
                (377.0, 22.0),
            ]),
            Line(&[(119.0, 22.0), (313.0, 22.0)]),
            Line(&[
                (112.0, 96.0),
                (157.0, 134.0),
                (212.0, 135.0),
                (212.0, 96.0),
                (112.0, 96.0),
            ]),
            Line(&[
                (222.0, 96.0),
                (222.0, 135.0),
                (286.0, 136.0),
                (344.0, 98.0),
                (222.0, 96.0),
            ]),
            Round(87.0, 32.0, 32.0),
            Round(345.0, 32.0, 32.0),
            Round(87.0, 32.0, 18.0),
            Round(345.0, 32.0, 18.0),
        ],
    ),
    still(
        "thing-bicycle",
        &["bicycle", "bike", "cycle"],
        Group::Wall,
        &[
            Round(35.0, 35.0, 35.0),
            Round(140.0, 35.0, 35.0),
            Line(&[
                (35.0, 35.0),
                (80.0, 30.0),
                (122.0, 80.0),
                (62.0, 80.0),
                (35.0, 35.0),
            ]),
            Line(&[(80.0, 30.0), (58.0, 95.0)]),
            Line(&[(46.0, 96.0), (72.0, 95.0)]),
            Line(&[(140.0, 35.0), (117.0, 100.0), (104.0, 103.0)]),
            Round(80.0, 30.0, 8.0),
        ],
    ),
    still(
        "thing-tree",
        &["tree"],
        Group::Wall,
        &[
            Line(&[(130.0, 0.0), (138.0, 130.0)]),
            Line(&[(170.0, 0.0), (162.0, 130.0)]),
            Line(&[
                (150.0, 100.0),
                (70.0, 105.0),
                (15.0, 160.0),
                (0.0, 240.0),
                (35.0, 310.0),
                (60.0, 370.0),
                (150.0, 400.0),
                (240.0, 370.0),
                (265.0, 310.0),
                (300.0, 240.0),
                (285.0, 160.0),
                (230.0, 105.0),
                (150.0, 100.0),
            ]),
            Line(&[(150.0, 130.0), (150.0, 260.0)]),
            Line(&[(150.0, 190.0), (105.0, 240.0)]),
            Line(&[(150.0, 220.0), (195.0, 270.0)]),
        ],
    ),
    still(
        "thing-cat",
        &["cat", "kitten"],
        Group::Wall,
        &[
            Line(&[
                (10.0, 0.0),
                (10.0, 16.0),
                (6.0, 25.0),
                (2.0, 46.0),
                (0.0, 46.0),
            ]),
            Line(&[(6.0, 25.0), (34.0, 25.0), (37.0, 30.0)]),
            Line(&[
                (37.0, 30.0),
                (36.0, 38.0),
                (39.0, 35.0),
                (43.0, 35.0),
                (46.0, 38.0),
                (46.0, 29.0),
                (42.0, 25.0),
                (37.0, 18.0),
                (37.0, 0.0),
            ]),
            Line(&[(15.0, 0.0), (15.0, 14.0), (32.0, 14.0), (32.0, 0.0)]),
        ],
    ),
    still(
        "thing-dog",
        &["dog", "puppy"],
        Group::Wall,
        &[
            Line(&[(12.0, 0.0), (12.0, 28.0), (8.0, 48.0), (0.0, 62.0)]),
            Line(&[(8.0, 48.0), (58.0, 50.0), (66.0, 66.0)]),
            Line(&[
                (66.0, 66.0),
                (62.0, 52.0),
                (70.0, 68.0),
                (80.0, 66.0),
                (92.0, 59.0),
                (90.0, 53.0),
                (76.0, 52.0),
                (68.0, 34.0),
                (66.0, 0.0),
            ]),
            Line(&[(20.0, 0.0), (22.0, 28.0), (58.0, 28.0), (58.0, 0.0)]),
        ],
    ),
    still(
        "thing-door-plan",
        &["door from above", "swing door"],
        Group::Plan,
        &[
            Line(&[(0.0, 0.0), (0.0, 90.0)]),
            Line(&[(4.0, 0.0), (4.0, 90.0), (0.0, 90.0)]),
            Arc(0.0, 0.0, 90.0, 0.0, 90.0),
            Line(&[(-10.0, 0.0), (0.0, 0.0)]),
            Line(&[(90.0, 0.0), (100.0, 0.0)]),
        ],
    ),
    still(
        "thing-table-plan",
        &["table from above"],
        Group::Plan,
        &[Frame(0.0, 0.0, 160.0, 80.0)],
    ),
    still(
        "thing-chair-plan",
        &["chair from above"],
        Group::Plan,
        &[Frame(0.0, 0.0, 45.0, 42.0), Frame(0.0, 42.0, 45.0, 5.0)],
    ),
    still(
        "thing-sofa-plan",
        &["sofa from above"],
        Group::Plan,
        &[
            Frame(0.0, 0.0, 210.0, 90.0),
            Frame(20.0, 0.0, 85.0, 68.0),
            Frame(105.0, 0.0, 85.0, 68.0),
        ],
    ),
    still(
        "thing-bed-plan",
        &["bed from above", "double bed"],
        Group::Plan,
        &[
            Frame(0.0, 0.0, 160.0, 205.0),
            Frame(8.0, 160.0, 66.0, 38.0),
            Frame(86.0, 160.0, 66.0, 38.0),
            Line(&[(0.0, 145.0), (160.0, 145.0)]),
        ],
    ),
    still(
        "thing-car-plan",
        &["car from above"],
        Group::Plan,
        &[
            Line(&[
                (0.0, 25.0),
                (12.0, 5.0),
                (45.0, 0.0),
                (390.0, 0.0),
                (420.0, 6.0),
                (430.0, 25.0),
                (430.0, 155.0),
                (420.0, 174.0),
                (390.0, 180.0),
                (45.0, 180.0),
                (12.0, 175.0),
                (0.0, 155.0),
                (0.0, 25.0),
            ]),
            Line(&[
                (120.0, 18.0),
                (155.0, 28.0),
                (155.0, 152.0),
                (120.0, 162.0),
                (120.0, 18.0),
            ]),
            Line(&[
                (340.0, 28.0),
                (370.0, 18.0),
                (370.0, 162.0),
                (340.0, 152.0),
                (340.0, 28.0),
            ]),
        ],
    ),
    toy(
        "thing-ball",
        &["ball", "football"],
        Made::Circle(22.0),
        Moves::Loose,
    ),
    toy(
        "thing-box",
        &["box", "crate", "cube"],
        Made::Rect(50.0, 50.0),
        Moves::Loose,
    ),
    toy(
        "thing-domino",
        &["domino", "brick"],
        Made::Rect(8.0, 60.0),
        Moves::Loose,
    ),
    toy(
        "thing-ramp",
        &["ramp", "slope"],
        Made::Parts(&[Line(&[(0.0, 0.0), (200.0, 0.0), (200.0, 80.0), (0.0, 0.0)])]),
        Moves::No,
    ),
    toy(
        "thing-seesaw",
        &["seesaw", "teeter"],
        Made::Seesaw,
        Moves::No,
    ),
    toy(
        "thing-balloon",
        &["balloon"],
        Made::Parts(&[
            Line(&[
                (15.0, 60.0),
                (4.0, 70.0),
                (0.0, 84.0),
                (4.0, 98.0),
                (15.0, 104.0),
                (26.0, 98.0),
                (30.0, 84.0),
                (26.0, 70.0),
                (15.0, 60.0),
            ]),
            Line(&[(15.0, 60.0), (17.0, 40.0), (13.0, 20.0), (15.0, 0.0)]),
        ]),
        Moves::Propeller,
    ),
    toy(
        "thing-spring",
        &["spring"],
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
        Moves::Spring,
    ),
    toy(
        "thing-fan",
        &["fan", "drone", "propeller"],
        Made::Parts(&[
            Frame(0.0, 0.0, 60.0, 12.0),
            Line(&[(30.0, 12.0), (30.0, 22.0)]),
            Line(&[(2.0, 24.0), (30.0, 22.0), (58.0, 24.0)]),
        ]),
        Moves::Propeller,
    ),
    toy(
        "thing-rocket",
        &["rocket"],
        Made::Parts(&[
            Line(&[
                (15.0, 10.0),
                (15.0, 90.0),
                (30.0, 125.0),
                (45.0, 90.0),
                (45.0, 10.0),
                (15.0, 10.0),
            ]),
            Line(&[(15.0, 45.0), (0.0, 15.0), (0.0, 0.0), (15.0, 10.0)]),
            Line(&[(45.0, 45.0), (60.0, 15.0), (60.0, 0.0), (45.0, 10.0)]),
            Round(30.0, 78.0, 8.0),
        ]),
        Moves::Propeller,
    ),
];

/// Straight pieces a full circle is drawn with.
const SIDES: f64 = 48.0;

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
                let mut line = Arc(x, y, r, 0.0, 360.0).line();
                // Exactly closed.
                line.pop();
                line.extend(line.first().copied());
                line
            }
            Arc(x, y, r, from, to) => {
                let n = ((to - from) / 360.0 * SIDES).ceil();
                (0..=n as u32)
                    .map(|i| (from + (to - from) * f64::from(i) / n).to_radians())
                    .map(|a| pt(x + r * a.cos(), y + r * a.sin()))
                    .collect()
            }
        }
    }
}

impl Thing {
    /// Its shapes with their traits, standing at `at`: the middle of their bottom edge, or of
    /// all of it for one seen from above. A `size` in millimetres stretches it; without a
    /// height the proportions stay.
    pub fn placed(&self, at: Pt, size: Option<(f64, Option<f64>)>) -> Vec<(Shape, Traits)> {
        let mut shapes = self.shapes();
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
            Group::Plan => all.center(),
            Group::Wall | Group::Play => pt(all.center().x, all.max.y),
        };
        for (shape, traits) in &mut shapes {
            let f = |p: Pt| at + pt((p.x - foot.x) * k.x, (p.y - foot.y) * k.y);
            *shape = shape.map(f);
            *traits = traits.map(f);
        }
        shapes
    }

    fn shapes(&self) -> Vec<(Shape, Traits)> {
        let mm = |p: Pt| pt(p.x * 10.0, p.y * -10.0);
        let shape = match self.made {
            Made::Parts(parts) => Shape::Figure {
                lines: parts
                    .iter()
                    .map(|p| p.line().into_iter().map(mm).collect())
                    .collect(),
            },
            Made::Person(symbol) => {
                let frame = symbol.standing_at(0.0);
                Shape::Symbol {
                    symbol,
                    a: frame.min,
                    b: frame.max,
                    turn: 0.0,
                    mirrored: false,
                }
            }
            Made::Circle(wide) => Shape::Ellipse {
                a: mm(pt(0.0, wide)),
                b: mm(pt(wide, 0.0)),
                turn: 0.0,
            },
            Made::Rect(wide, high) => Shape::Rect {
                a: mm(pt(0.0, high)),
                b: mm(pt(wide, 0.0)),
                turn: 0.0,
            },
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
                return vec![(foot, Traits::default()), (board, hinge)];
            }
        };
        let motion = match self.moves {
            Moves::No => Motion::Fixed,
            Moves::Loose => Motion::Loose,
            Moves::Propeller => Motion::Propeller,
            Moves::Spring => Motion::Spring,
        };
        let traits = Traits {
            motion,
            ..Traits::default()
        };
        vec![(shape, traits)]
    }

    /// Its lines, for a small picture of it.
    pub fn lines(&self) -> Vec<Vec<Pt>> {
        self.shapes().iter().flat_map(|(s, _)| s.lines()).collect()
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
                    hand: Default::default(),
                },
                shape: shape.clone(),
                traits: *traits,
            });
            assert!(Drawing::from_objects(objects.collect()).is_some());
            let all = shapes.iter().map(|(s, _)| s.frame());
            let all = all.reduce(Bounds::union).unwrap();
            assert!((all.center().x - 5000.0).abs() < 1e-6, "{}", thing.id);
            let foot = if thing.group == Group::Plan {
                all.center().y
            } else {
                all.max.y
            };
            assert!(foot.abs() < 1e-6, "{}", thing.id);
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
