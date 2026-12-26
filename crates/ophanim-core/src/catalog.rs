//! The things that come with Ophanim, as line drawings at their real size.

use crate::drawing::{Motion, Shape, Traits};
use crate::geom::{Bounds, Pt, pt};
use crate::symbol::{CHAIR, Symbol};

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

const CHAIR_PARTS: &[Part] = &[
    Line(CHAIR[0]),
    Line(CHAIR[1]),
    Line(CHAIR[2]),
    Line(CHAIR[3]),
    Line(CHAIR[4]),
    Line(CHAIR[5]),
    Line(CHAIR[6]),
    Line(CHAIR[7]),
];

/// Everything there is.
pub const THINGS: &[Thing] = &[
    person(
        "thing-person",
        &["person", "human", "man", "woman"],
        Symbol::Person,
    ),
    person(
        "thing-sitting",
        &["sitting person", "sitter", "sitting"],
        Symbol::Sitting,
    ),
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
        CHAIR_PARTS,
    ),
    still(
        "thing-table",
        &["table", "desk"],
        Group::Wall,
        // After Enzo Mari's Autoprogettazione (1974), of planks 20 and strips 5 wide: two
        // rails under the top make a truss with the strips between them.
        &[
            Frame(0.0, 72.0, 200.0, 2.5),
            Frame(18.0, 0.0, 5.0, 72.0),
            Frame(177.0, 0.0, 5.0, 72.0),
            Frame(23.0, 67.0, 154.0, 5.0),
            Frame(23.0, 47.0, 154.0, 5.0),
            Frame(36.0, 52.0, 5.0, 15.0),
            Frame(97.5, 52.0, 5.0, 15.0),
            Frame(159.0, 52.0, 5.0, 15.0),
            Line(&[(41.0, 67.0), (63.0, 52.0)]),
            Line(&[(49.0, 67.0), (69.2, 53.2), (89.5, 67.0)]),
            Line(&[(97.5, 67.0), (75.5, 52.0)]),
            Line(&[(102.5, 67.0), (124.5, 52.0)]),
            Line(&[(110.5, 67.0), (130.8, 53.2), (151.0, 67.0)]),
            Line(&[(159.0, 67.0), (137.0, 52.0)]),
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
        "thing-wall",
        &["movable wall", "wall", "partition"],
        Group::Wall,
        // On castors: 160 long, 300 high and 80 deep.
        &[
            Frame(0.0, 12.0, 160.0, 288.0),
            Round(14.0, 5.0, 5.0),
            Line(&[(8.0, 12.0), (14.0, 5.0), (20.0, 12.0)]),
            Round(146.0, 5.0, 5.0),
            Line(&[(140.0, 12.0), (146.0, 5.0), (152.0, 12.0)]),
        ],
    ),
    still(
        "thing-car",
        &["car", "auto"],
        Group::Wall,
        // As long, high and far between its wheels as an Alfa Romeo 2000 GT Veloce of 1971.
        &[
            // Nose, bonnet, windscreen, roof, tail.
            Line(&[
                (40.0, 24.0),
                (10.0, 27.0),
                (5.0, 38.0),
                (4.0, 58.0),
                (8.0, 69.0),
                (30.0, 76.0),
                (80.0, 83.0),
                (124.0, 87.5),
                (150.0, 109.0),
                (172.0, 124.0),
                (196.0, 130.5),
                (226.0, 131.5),
                (256.0, 127.5),
                (288.0, 113.0),
                (322.0, 93.5),
                (360.0, 89.0),
                (397.0, 82.0),
                (404.0, 74.0),
                (405.0, 58.0),
                (401.0, 38.0),
                (392.0, 28.0),
                (344.0, 24.0),
            ]),
            Line(&[(109.0, 24.0), (275.0, 24.0)]),
            // The wheels in their arches, 235 apart.
            Arc(74.5, 31.0, 35.5, -11.0, 191.0),
            Arc(309.5, 31.0, 35.5, -11.0, 191.0),
            Round(74.5, 31.0, 31.0),
            Round(74.5, 31.0, 19.0),
            Round(74.5, 31.0, 6.0),
            Round(309.5, 31.0, 31.0),
            Round(309.5, 31.0, 19.0),
            Round(309.5, 31.0, 6.0),
            // The windows, with the small one in front that swings open.
            Line(&[
                (135.0, 89.0),
                (157.0, 107.5),
                (178.0, 121.0),
                (198.0, 126.0),
                (226.0, 127.0),
                (226.0, 89.0),
                (135.0, 89.0),
            ]),
            Line(&[(160.0, 89.0), (160.0, 109.5)]),
            Line(&[
                (231.0, 89.0),
                (231.0, 126.5),
                (253.0, 123.0),
                (274.0, 112.5),
                (285.0, 100.0),
                (283.0, 89.0),
                (231.0, 89.0),
            ]),
            // The door and its handle.
            Line(&[
                (133.0, 87.0),
                (131.0, 60.0),
                (134.0, 29.0),
                (222.0, 29.0),
                (229.0, 45.0),
                (229.0, 87.0),
            ]),
            Line(&[(211.0, 78.0), (223.0, 78.0)]),
            // The crease along its side, the step over its nose.
            Line(&[(9.0, 66.0), (120.0, 74.0), (260.0, 76.0), (403.0, 70.0)]),
            Line(&[(24.0, 74.0), (22.0, 70.0), (9.0, 65.0)]),
            // Lamps and bumpers.
            Line(&[(5.0, 53.0), (11.0, 53.0), (11.0, 65.0), (7.0, 65.0)]),
            Line(&[(405.0, 55.0), (398.0, 55.0), (398.0, 68.0), (404.5, 68.0)]),
            Line(&[
                (36.0, 43.0),
                (3.0, 43.0),
                (0.0, 45.0),
                (0.0, 49.0),
                (3.0, 50.0),
                (36.0, 50.0),
            ]),
            Line(&[
                (366.0, 45.0),
                (407.0, 45.0),
                (410.0, 47.0),
                (410.0, 51.0),
                (407.0, 52.0),
                (366.0, 52.0),
            ]),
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
        &[
            Frame(0.0, 0.0, 200.0, 80.0),
            Line(&[(0.0, 20.0), (200.0, 20.0)]),
            Line(&[(0.0, 40.0), (200.0, 40.0)]),
            Line(&[(0.0, 60.0), (200.0, 60.0)]),
        ],
    ),
    still(
        "thing-chair-plan",
        &["chair from above"],
        Group::Plan,
        // The seat's two planks between the sides, and the back's across them.
        &[
            Frame(5.0, 0.0, 20.0, 40.8),
            Frame(25.0, 0.0, 20.0, 40.8),
            Line(&[(5.0, 0.0), (0.0, 0.0), (0.0, 40.8)]),
            Line(&[(45.0, 0.0), (50.0, 0.0), (50.0, 40.8)]),
            Line(&[(0.0, 2.5), (5.0, 2.5)]),
            Line(&[(45.0, 2.5), (50.0, 2.5)]),
            Line(&[(2.5, 2.5), (2.5, 40.8)]),
            Line(&[(47.5, 2.5), (47.5, 40.8)]),
            Frame(0.0, 40.8, 50.0, 5.9),
            Line(&[(0.0, 44.2), (50.0, 44.2)]),
            Line(&[(5.0, 46.7), (5.0, 52.0), (45.0, 52.0), (45.0, 46.7)]),
            Line(&[(25.0, 46.7), (25.0, 52.0)]),
        ],
    ),
    still(
        "thing-wall-plan",
        &["movable wall from above", "wall from above"],
        Group::Plan,
        &[
            Frame(0.0, 0.0, 160.0, 80.0),
            Frame(9.0, 8.0, 10.0, 4.0),
            Frame(141.0, 8.0, 10.0, 4.0),
            Frame(9.0, 68.0, 10.0, 4.0),
            Frame(141.0, 68.0, 10.0, 4.0),
        ],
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
                (0.0, 40.0),
                (3.0, 16.0),
                (14.0, 5.0),
                (50.0, 1.0),
                (120.0, 0.0),
                (330.0, 0.0),
                (385.0, 4.0),
                (404.0, 12.0),
                (410.0, 34.0),
                (410.0, 124.0),
                (404.0, 146.0),
                (385.0, 154.0),
                (330.0, 158.0),
                (120.0, 158.0),
                (50.0, 157.0),
                (14.0, 153.0),
                (3.0, 142.0),
                (0.0, 118.0),
                (0.0, 40.0),
            ]),
            // The windscreen, the roof, the rear window.
            Line(&[
                (128.0, 14.0),
                (118.0, 50.0),
                (116.0, 79.0),
                (118.0, 108.0),
                (128.0, 144.0),
                (178.0, 131.0),
                (172.0, 79.0),
                (178.0, 27.0),
                (128.0, 14.0),
            ]),
            Line(&[(178.0, 27.0), (262.0, 28.0)]),
            Line(&[(178.0, 131.0), (262.0, 130.0)]),
            Line(&[
                (262.0, 28.0),
                (320.0, 16.0),
                (328.0, 50.0),
                (330.0, 79.0),
                (328.0, 108.0),
                (320.0, 142.0),
                (262.0, 130.0),
                (266.0, 79.0),
                (262.0, 28.0),
            ]),
            // Bonnet and boot.
            Line(&[
                (118.0, 22.0),
                (20.0, 28.0),
                (16.0, 79.0),
                (20.0, 130.0),
                (118.0, 136.0),
            ]),
            Line(&[
                (328.0, 24.0),
                (396.0, 28.0),
                (398.0, 79.0),
                (396.0, 130.0),
                (328.0, 134.0),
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

    /// The longer of its sides, millimetres: how large it is among the others.
    pub fn longest(&self) -> f64 {
        let around = Bounds::around(self.lines().into_iter().flatten());
        around.map_or(0.0, |b| b.width().max(b.height()))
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
