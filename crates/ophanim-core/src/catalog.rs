//! The things that come with Ophanim, as line drawings at their real size.

use crate::drawing::{Motion, Role, Shape, Traits, Use};
use crate::geom::{Bounds, Pt, pt};
use crate::grown;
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
    /// Made by rule, in centimetres and up as the parts are; by the number a tree is another.
    Drawn(fn(u64) -> Vec<Vec<Pt>>),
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

const fn drawn(
    id: &'static str,
    words: &'static [&'static str],
    group: Group,
    draw: fn(u64) -> Vec<Vec<Pt>>,
) -> Thing {
    Thing {
        id,
        words,
        group,
        made: Made::Drawn(draw),
        moves: Moves::No,
    }
}

/// Something to play with, seen from above.
const fn above(
    id: &'static str,
    words: &'static [&'static str],
    made: Made,
    moves: Moves,
) -> Thing {
    Thing {
        id,
        words,
        group: Group::Plan,
        made,
        moves,
    }
}

const fn person(
    id: &'static str,
    words: &'static [&'static str],
    symbol: Symbol,
    group: Group,
) -> Thing {
    Thing {
        id,
        words,
        group,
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
    Line(CHAIR[8]),
    Line(CHAIR[9]),
];
// All of it.
const _: () = assert!(CHAIR_PARTS.len() == CHAIR.len());

/// Everything there is.
pub const THINGS: &[Thing] = &[
    person(
        "thing-person",
        &["person", "human", "man", "woman"],
        Symbol::Person,
        Group::Wall,
    ),
    person(
        "thing-sitting",
        &["sitting person", "sitter", "sitting"],
        Symbol::Sitting,
        Group::Wall,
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
    still("thing-chair", &["chair", "seat"], Group::Wall, CHAIR_PARTS),
    still(
        "thing-stool",
        &["stool"],
        Group::Wall,
        // As large as IKEA's MARIUS.
        &[
            Frame(0.0, 41.0, 40.0, 4.0),
            Frame(3.0, 0.0, 3.0, 41.0),
            Frame(34.0, 0.0, 3.0, 41.0),
        ],
    ),
    still(
        "thing-table",
        &["table", "desk"],
        Group::Wall,
        // Enzo Mari's Tavolo rettangolare, 1123 xF (1973): a top of planks on two frames, which
        // two rails join with the struts between them into a truss.
        &[
            Frame(0.0, 70.0, 200.0, 2.5),
            Frame(37.5, 0.0, 2.5, 70.0),
            Frame(160.0, 0.0, 2.5, 70.0),
            // The frames' cross pieces, from their ends.
            Frame(35.0, 65.0, 2.5, 5.0),
            Frame(40.0, 65.0, 2.5, 5.0),
            Frame(157.5, 65.0, 2.5, 5.0),
            Frame(162.5, 65.0, 2.5, 5.0),
            Frame(35.0, 30.0, 2.5, 5.0),
            Frame(40.0, 30.0, 2.5, 5.0),
            Frame(157.5, 30.0, 2.5, 5.0),
            Frame(162.5, 30.0, 2.5, 5.0),
            // The rails, and their ends behind the legs.
            Frame(40.0, 58.0, 120.0, 5.0),
            Frame(35.0, 58.0, 2.5, 5.0),
            Frame(162.5, 58.0, 2.5, 5.0),
            Frame(40.0, 35.0, 120.0, 5.0),
            Frame(35.0, 35.0, 2.5, 5.0),
            Frame(162.5, 35.0, 2.5, 5.0),
            Frame(67.5, 40.0, 2.5, 18.0),
            Frame(98.75, 40.0, 2.5, 18.0),
            Frame(130.0, 40.0, 2.5, 18.0),
            Line(&[(43.0, 40.0), (61.0, 58.0)]),
            Line(&[(46.5, 40.0), (64.5, 58.0)]),
            Line(&[(73.5, 58.0), (92.0, 40.0)]),
            Line(&[(77.0, 58.0), (95.5, 40.0)]),
            Line(&[(108.0, 40.0), (126.5, 58.0)]),
            Line(&[(104.5, 40.0), (123.0, 58.0)]),
            Line(&[(139.0, 58.0), (157.0, 40.0)]),
            Line(&[(135.5, 58.0), (153.5, 40.0)]),
        ],
    ),
    still(
        "thing-sofa",
        &["sofa", "couch", "settee"],
        Group::Wall,
        // Of the same planks and strips as the chair and the table.
        &[
            Frame(0.0, 57.5, 20.0, 2.5),
            Frame(190.0, 57.5, 20.0, 2.5),
            Frame(5.0, 0.0, 5.0, 57.5),
            Frame(200.0, 0.0, 5.0, 57.5),
            Frame(10.0, 15.0, 190.0, 20.0),
            Frame(10.0, 35.0, 95.0, 14.0),
            Frame(105.0, 35.0, 95.0, 14.0),
            Frame(10.0, 49.0, 190.0, 13.0),
            Frame(10.0, 65.0, 190.0, 20.0),
            Frame(30.0, 62.0, 5.0, 3.0),
            Frame(102.5, 62.0, 5.0, 3.0),
            Frame(175.0, 62.0, 5.0, 3.0),
            Frame(102.5, 0.0, 5.0, 15.0),
            Line(&[(10.0, 3.0), (22.0, 15.0)]),
            Line(&[(10.0, 9.0), (16.0, 15.0)]),
            Line(&[(200.0, 3.0), (188.0, 15.0)]),
            Line(&[(200.0, 9.0), (194.0, 15.0)]),
        ],
    ),
    still(
        "thing-bed",
        &["bed"],
        Group::Wall,
        // Enzo Mari's Letto, 1123 xL (1973), from its side: the mattress lies between the long
        // boards. The slanted ones brace the legs.
        &[
            Line(&[
                (10.0, 30.0),
                (10.0, 60.0),
                (0.0, 60.0),
                (0.0, 0.0),
                (10.0, 0.0),
            ]),
            Line(&[
                (200.0, 30.0),
                (200.0, 60.0),
                (210.0, 60.0),
                (210.0, 0.0),
                (200.0, 0.0),
            ]),
            Frame(0.0, 20.0, 210.0, 10.0),
            Line(&[
                (1.1, 9.8),
                (47.0, 19.7),
                (49.1, 9.9),
                (3.2, 0.0),
                (1.1, 9.8),
            ]),
            Line(&[
                (208.9, 9.8),
                (163.0, 19.7),
                (160.9, 9.9),
                (206.8, 0.0),
                (208.9, 9.8),
            ]),
            Line(&[(48.7, 12.0), (161.3, 12.0)]),
            Line(&[(30.0, 20.0), (30.0, 16.0)]),
            Line(&[(180.0, 20.0), (180.0, 16.0)]),
            Line(&[(10.0, 20.0), (10.0, 11.7)]),
            Line(&[(200.0, 20.0), (200.0, 11.7)]),
            Line(&[(10.0, 1.5), (10.0, 0.0)]),
            Line(&[(200.0, 1.5), (200.0, 0.0)]),
        ],
    ),
    still(
        "thing-shelf",
        &["shelf", "bookcase", "shelves", "cupboard", "wardrobe"],
        Group::Wall,
        // Enzo Mari's cupboard of the same series: two doors of strips, each braced by a slanted
        // one, between two sides.
        &[
            Frame(2.5, 0.0, 2.5, 175.0),
            Frame(105.0, 0.0, 2.5, 175.0),
            // The sides' cross pieces, from their ends.
            Frame(0.0, 170.0, 2.5, 5.0),
            Frame(107.5, 170.0, 2.5, 5.0),
            Frame(0.0, 95.0, 2.5, 5.0),
            Frame(107.5, 95.0, 2.5, 5.0),
            Frame(0.0, 20.0, 2.5, 5.0),
            Frame(107.5, 20.0, 2.5, 5.0),
            // What the floor of it lies on.
            Frame(5.0, 15.0, 2.5, 5.0),
            Frame(102.5, 15.0, 2.5, 5.0),
            // The doors.
            Frame(5.0, 170.0, 50.0, 5.0),
            Frame(55.0, 170.0, 50.0, 5.0),
            Frame(5.0, 95.0, 50.0, 5.0),
            Frame(55.0, 95.0, 50.0, 5.0),
            Frame(5.0, 20.0, 50.0, 5.0),
            Frame(55.0, 20.0, 50.0, 5.0),
            Line(&[(55.0, 20.0), (55.0, 175.0)]),
            Line(&[(10.0, 25.0), (10.0, 95.0)]),
            Line(&[(10.0, 100.0), (10.0, 170.0)]),
            Line(&[(50.0, 25.0), (50.0, 95.0)]),
            Line(&[(50.0, 100.0), (50.0, 170.0)]),
            Line(&[(60.0, 25.0), (60.0, 95.0)]),
            Line(&[(60.0, 100.0), (60.0, 170.0)]),
            Line(&[(100.0, 25.0), (100.0, 95.0)]),
            Line(&[(100.0, 100.0), (100.0, 170.0)]),
            Line(&[(11.0, 25.0), (26.8, 95.0)]),
            Line(&[(27.9, 100.0), (43.7, 170.0)]),
            Line(&[(16.7, 25.0), (32.5, 95.0)]),
            Line(&[(33.6, 100.0), (49.4, 170.0)]),
            Line(&[(99.0, 25.0), (83.2, 95.0)]),
            Line(&[(82.1, 100.0), (66.3, 170.0)]),
            Line(&[(93.3, 25.0), (77.5, 95.0)]),
            Line(&[(76.4, 100.0), (60.6, 170.0)]),
        ],
    ),
    still(
        "thing-door",
        &["door"],
        Group::Wall,
        &[
            Frame(0.0, 0.0, 90.0, 210.0),
            Line(&[(70.0, 102.0), (83.0, 102.0)]),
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
        &["car", "auto", "alfasud"],
        Group::Wall,
        // As long, high and far between its wheels as an Alfa Romeo Alfasud ti of 1983.
        &[
            // Nose, bonnet, windscreen, roof, tail.
            Line(&[(42.0, 22.0), (12.0, 24.0), (5.0, 33.0)]),
            Line(&[
                (3.0, 47.0),
                (5.0, 60.0),
                (13.0, 68.0),
                (50.0, 78.0),
                (100.0, 87.0),
                (108.0, 90.0),
                (136.0, 113.0),
                (160.0, 130.0),
                (182.0, 136.0),
                (206.0, 137.0),
                (238.0, 135.0),
                (268.0, 128.0),
                (312.0, 109.0),
                (350.0, 94.0),
                (368.0, 90.0),
                (374.0, 91.0),
                (376.0, 86.0),
                (385.0, 72.0),
                (388.0, 56.0),
                (389.0, 50.0),
            ]),
            Line(&[(388.0, 36.0), (380.0, 26.0), (354.0, 22.0)]),
            Line(&[(110.0, 22.0), (288.0, 22.0)]),
            // The wheels in their arches, 245.5 apart.
            Arc(74.0, 28.0, 32.5, -11.0, 191.0),
            Round(74.0, 28.0, 28.0),
            Round(74.0, 28.0, 17.5),
            Round(74.0, 28.0, 5.0),
            Arc(319.5, 28.0, 32.5, -11.0, 191.0),
            Round(319.5, 28.0, 28.0),
            Round(319.5, 28.0, 17.5),
            Round(319.5, 28.0, 5.0),
            // The windows.
            Line(&[
                (119.0, 90.0),
                (141.0, 109.0),
                (164.0, 126.0),
                (184.0, 131.0),
                (204.0, 132.0),
                (204.0, 90.0),
                (119.0, 90.0),
            ]),
            Line(&[(139.0, 90.0), (139.0, 107.5)]),
            Line(&[
                (210.0, 90.0),
                (210.0, 132.0),
                (236.0, 130.5),
                (263.0, 123.0),
                (298.0, 108.0),
                (318.0, 98.0),
                (312.0, 90.0),
                (210.0, 90.0),
            ]),
            // The door and its handle.
            Line(&[
                (118.0, 88.0),
                (114.0, 60.0),
                (118.0, 26.0),
                (199.0, 26.0),
                (207.0, 42.0),
                (207.0, 88.0),
            ]),
            Line(&[(190.0, 79.0), (202.0, 79.0)]),
            // Crease, sill, lamps, spoiler and the thick bumpers.
            Line(&[(6.0, 62.0), (120.0, 71.0), (270.0, 73.0), (387.0, 66.0)]),
            Line(&[(110.0, 33.0), (288.0, 33.0)]),
            Line(&[(5.0, 52.0), (16.0, 52.0), (16.0, 63.0), (7.0, 63.0)]),
            Line(&[(388.0, 54.0), (379.0, 54.0), (379.0, 69.0), (386.0, 69.0)]),
            Line(&[(330.0, 104.0), (360.0, 97.5), (374.0, 97.0), (374.0, 91.0)]),
            Line(&[
                (41.0, 35.0),
                (3.0, 35.0),
                (0.0, 38.0),
                (0.0, 45.0),
                (3.0, 48.0),
                (44.0, 48.0),
            ]),
            Line(&[
                (352.0, 37.0),
                (394.0, 37.0),
                (397.8, 40.0),
                (397.8, 47.0),
                (394.0, 50.0),
                (355.0, 50.0),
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
    drawn("thing-tree", &["tree"], Group::Wall, grown::tree),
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
            Arc(0.0, 0.0, 90.0, 0.0, 90.0),
            Line(&[(-10.0, 0.0), (0.0, 0.0)]),
            Line(&[(90.0, 0.0), (100.0, 0.0)]),
        ],
    ),
    still(
        "thing-table-plan",
        &["table from above"],
        Group::Plan,
        // As its sheet has it: the top's planks only begin at the ends, and what's under them
        // shows.
        &[
            Frame(0.0, 0.0, 200.0, 80.0),
            Line(&[(0.0, 20.0), (18.5, 20.0)]),
            Line(&[(0.0, 40.0), (22.5, 40.0)]),
            Line(&[(0.0, 60.0), (9.0, 60.0)]),
            Line(&[(200.0, 20.0), (181.5, 20.0)]),
            Line(&[(200.0, 40.0), (177.0, 40.0)]),
            Line(&[(200.0, 60.0), (173.5, 60.0)]),
            Frame(35.0, 0.0, 2.5, 80.0),
            Frame(40.0, 0.0, 2.5, 80.0),
            Frame(157.5, 0.0, 2.5, 80.0),
            Frame(162.5, 0.0, 2.5, 80.0),
            Frame(42.5, 35.0, 115.0, 2.5),
            Frame(42.5, 42.5, 115.0, 2.5),
            Frame(37.5, 0.0, 2.5, 5.0),
            Frame(37.5, 28.0, 2.5, 5.0),
            Frame(37.5, 37.5, 2.5, 5.0),
            Frame(37.5, 47.0, 2.5, 5.0),
            Frame(37.5, 75.0, 2.5, 5.0),
            Frame(160.0, 0.0, 2.5, 5.0),
            Frame(160.0, 28.0, 2.5, 5.0),
            Frame(160.0, 37.5, 2.5, 5.0),
            Frame(160.0, 47.0, 2.5, 5.0),
            Frame(160.0, 75.0, 2.5, 5.0),
            Frame(67.5, 37.5, 2.5, 5.0),
            Frame(98.75, 37.5, 2.5, 5.0),
            Frame(130.0, 37.5, 2.5, 5.0),
        ],
    ),
    still(
        "thing-chair-plan",
        &["chair from above"],
        Group::Plan,
        // The seat's two planks between the sides, the back's across them, and the legs.
        &[
            Frame(5.0, 0.0, 20.0, 40.8),
            Frame(25.0, 0.0, 20.0, 40.8),
            Line(&[(5.0, 0.0), (0.0, 0.0), (0.0, 40.8)]),
            Line(&[(45.0, 0.0), (50.0, 0.0), (50.0, 40.8)]),
            Line(&[(0.0, 2.5), (5.0, 2.5)]),
            Line(&[(45.0, 2.5), (50.0, 2.5)]),
            Line(&[(2.5, 2.5), (2.5, 40.8)]),
            Line(&[(47.5, 2.5), (47.5, 40.8)]),
            Line(&[(0.0, 7.5), (2.5, 7.5)]),
            Line(&[(47.5, 7.5), (50.0, 7.5)]),
            Line(&[(0.0, 35.5), (2.5, 35.5)]),
            Line(&[(47.5, 35.5), (50.0, 35.5)]),
            Frame(0.0, 40.8, 50.0, 5.9),
            Line(&[(0.0, 44.2), (50.0, 44.2)]),
            Line(&[(5.0, 46.7), (5.0, 52.0), (45.0, 52.0), (45.0, 46.7)]),
            Line(&[(25.0, 46.7), (25.0, 52.0)]),
            Line(&[(5.0, 52.0), (0.0, 52.0), (0.0, 46.7)]),
            Line(&[(45.0, 52.0), (50.0, 52.0), (50.0, 46.7)]),
            Line(&[(2.5, 46.7), (2.5, 52.0)]),
            Line(&[(47.5, 46.7), (47.5, 52.0)]),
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
            Frame(0.0, 0.0, 20.0, 80.0),
            Frame(190.0, 0.0, 20.0, 80.0),
            Frame(20.0, 2.5, 85.0, 66.0),
            Frame(105.0, 2.5, 85.0, 66.0),
            Frame(20.0, 0.0, 170.0, 2.5),
            Frame(10.0, 80.0, 190.0, 2.5),
            Line(&[(20.0, 68.5), (20.0, 80.0)]),
            Line(&[(190.0, 68.5), (190.0, 80.0)]),
            Line(&[(20.0, 74.0), (190.0, 74.0)]),
        ],
    ),
    still(
        "thing-bed-plan",
        &["bed from above"],
        Group::Plan,
        // The frame alone, as on its sheet: the mattress goes between the boards.
        &[
            Frame(0.0, 0.0, 210.0, 2.0),
            Frame(0.0, 92.0, 210.0, 2.0),
            Frame(30.0, 2.0, 150.0, 2.0),
            Frame(30.0, 90.0, 150.0, 2.0),
            Frame(0.0, 2.0, 10.0, 2.0),
            Frame(0.0, 90.0, 10.0, 2.0),
            Frame(200.0, 2.0, 10.0, 2.0),
            Frame(200.0, 90.0, 10.0, 2.0),
            Frame(6.0, 4.0, 2.0, 86.0),
            Frame(8.0, 4.0, 2.0, 86.0),
            Frame(200.0, 4.0, 2.0, 86.0),
            Frame(202.0, 4.0, 2.0, 86.0),
            Line(&[(6.0, 14.0), (8.0, 14.0)]),
            Line(&[(6.0, 22.0), (8.0, 22.0)]),
            Line(&[(6.0, 47.0), (8.0, 47.0)]),
            Line(&[(6.0, 72.0), (8.0, 72.0)]),
            Line(&[(6.0, 80.0), (8.0, 80.0)]),
            Line(&[(204.0, 14.0), (202.0, 14.0)]),
            Line(&[(204.0, 22.0), (202.0, 22.0)]),
            Line(&[(204.0, 47.0), (202.0, 47.0)]),
            Line(&[(204.0, 72.0), (202.0, 72.0)]),
            Line(&[(204.0, 80.0), (202.0, 80.0)]),
        ],
    ),
    still(
        "thing-car-plan",
        &["car from above"],
        Group::Plan,
        &[
            Line(&[
                (0.0, 52.0),
                (4.0, 18.0),
                (14.0, 7.0),
                (48.0, 2.0),
                (74.0, 0.0),
                (320.0, 0.0),
                (366.0, 4.0),
                (390.0, 12.0),
                (396.0, 28.0),
                (397.8, 52.0),
                (397.8, 109.6),
                (396.0, 133.6),
                (390.0, 149.6),
                (366.0, 157.6),
                (320.0, 161.6),
                (74.0, 161.6),
                (48.0, 159.6),
                (14.0, 154.6),
                (4.0, 143.6),
                (0.0, 109.6),
                (0.0, 52.0),
            ]),
            // The windscreen, the roof, the window at the back.
            Line(&[
                (108.0, 16.0),
                (99.0, 48.0),
                (97.0, 80.8),
                (99.0, 113.6),
                (108.0, 145.6),
                (162.0, 131.0),
                (156.0, 80.8),
                (162.0, 30.6),
                (108.0, 16.0),
            ]),
            Line(&[(162.0, 30.6), (262.0, 31.0)]),
            Line(&[(162.0, 131.0), (262.0, 130.6)]),
            Line(&[
                (262.0, 31.0),
                (346.0, 20.0),
                (354.0, 50.0),
                (355.0, 80.8),
                (354.0, 111.6),
                (346.0, 141.6),
                (262.0, 130.6),
                (267.0, 80.8),
                (262.0, 31.0),
            ]),
            // Bonnet, spoiler, mirrors.
            Line(&[
                (100.0, 21.0),
                (22.0, 27.0),
                (15.0, 80.8),
                (22.0, 134.6),
                (100.0, 140.6),
            ]),
            Line(&[
                (362.0, 18.0),
                (370.0, 20.0),
                (372.0, 80.8),
                (370.0, 141.6),
                (362.0, 143.6),
            ]),
            Line(&[(122.0, 2.0), (124.0, -6.0), (131.0, -6.0), (132.0, 0.0)]),
            Line(&[
                (122.0, 159.6),
                (124.0, 167.6),
                (131.0, 167.6),
                (132.0, 161.6),
            ]),
        ],
    ),
    drawn(
        "thing-person-plan",
        &["person from above"],
        Group::Plan,
        grown::person_above,
    ),
    drawn(
        "thing-sitting-plan",
        &["sitting person from above"],
        Group::Plan,
        grown::sitting_above,
    ),
    drawn(
        "thing-child-plan",
        &["child from above"],
        Group::Plan,
        grown::child_above,
    ),
    still(
        "thing-stool-plan",
        &["stool from above"],
        Group::Plan,
        &[Round(20.0, 20.0, 20.0)],
    ),
    still(
        "thing-shelf-plan",
        &["shelf from above"],
        Group::Plan,
        // The doors are at the bottom.
        &[
            Frame(0.0, 5.0, 2.5, 60.0),
            Frame(107.5, 5.0, 2.5, 60.0),
            Frame(2.5, 65.0, 105.0, 2.5),
            Frame(5.0, 0.0, 50.0, 2.5),
            Frame(55.0, 0.0, 50.0, 2.5),
            Frame(2.5, 5.0, 2.5, 60.0),
            Frame(105.0, 5.0, 2.5, 60.0),
            Frame(5.0, 62.5, 100.0, 2.5),
            Frame(5.0, 2.5, 50.0, 2.5),
            Frame(55.0, 2.5, 50.0, 2.5),
            Line(&[(2.5, 10.0), (5.0, 10.0)]),
            Line(&[(2.5, 53.5), (5.0, 53.5)]),
            Line(&[(2.5, 60.0), (5.0, 60.0)]),
            Line(&[(105.0, 10.0), (107.5, 10.0)]),
            Line(&[(105.0, 53.5), (107.5, 53.5)]),
            Line(&[(105.0, 60.0), (107.5, 60.0)]),
            Line(&[(10.0, 62.5), (10.0, 65.0)]),
            Line(&[(16.5, 62.5), (16.5, 65.0)]),
            Line(&[(52.5, 62.5), (52.5, 65.0)]),
            Line(&[(57.5, 62.5), (57.5, 65.0)]),
            Line(&[(93.5, 62.5), (93.5, 65.0)]),
            Line(&[(100.0, 62.5), (100.0, 65.0)]),
            Line(&[(10.0, 2.5), (10.0, 5.0)]),
            Line(&[(43.0, 2.5), (43.0, 5.0)]),
            Line(&[(50.0, 2.5), (50.0, 5.0)]),
            Line(&[(60.0, 2.5), (60.0, 5.0)]),
            Line(&[(67.0, 2.5), (67.0, 5.0)]),
            Line(&[(100.0, 2.5), (100.0, 5.0)]),
        ],
    ),
    still(
        "thing-bicycle-plan",
        &["bicycle from above"],
        Group::Plan,
        &[
            Frame(0.0, 26.0, 70.0, 4.0),
            Frame(105.0, 26.0, 70.0, 4.0),
            Line(&[(70.0, 28.0), (105.0, 28.0)]),
            Line(&[
                (128.0, 0.0),
                (138.0, 3.0),
                (140.0, 28.0),
                (138.0, 53.0),
                (128.0, 56.0),
            ]),
            Line(&[
                (44.0, 28.0),
                (46.0, 35.0),
                (54.0, 36.0),
                (62.0, 30.5),
                (74.0, 29.5),
                (74.0, 26.5),
                (62.0, 25.5),
                (54.0, 20.0),
                (46.0, 21.0),
                (44.0, 28.0),
            ]),
            Line(&[(80.0, 26.0), (80.0, 12.0)]),
            Frame(75.0, 8.0, 10.0, 4.0),
            Line(&[(80.0, 30.0), (80.0, 44.0)]),
            Frame(75.0, 44.0, 10.0, 4.0),
        ],
    ),
    drawn(
        "thing-tree-plan",
        &["tree from above"],
        Group::Plan,
        grown::tree_above,
    ),
    drawn(
        "thing-cat-plan",
        &["cat from above"],
        Group::Plan,
        grown::cat_above,
    ),
    drawn(
        "thing-dog-plan",
        &["dog from above"],
        Group::Plan,
        grown::dog_above,
    ),
    above(
        "thing-ball-plan",
        &["ball from above"],
        Made::Circle(22.0),
        Moves::Loose,
    ),
    above(
        "thing-box-plan",
        &["box from above"],
        Made::Rect(50.0, 50.0),
        Moves::Loose,
    ),
    above(
        "thing-domino-plan",
        &["domino from above"],
        Made::Rect(8.0, 30.0),
        Moves::Loose,
    ),
    above(
        "thing-ramp-plan",
        &["ramp from above"],
        Made::Parts(&[
            Frame(0.0, 0.0, 200.0, 60.0),
            Line(&[(40.0, 30.0), (160.0, 30.0)]),
            Line(&[(145.0, 20.0), (160.0, 30.0), (145.0, 40.0)]),
        ]),
        Moves::No,
    ),
    above(
        "thing-seesaw-plan",
        &["seesaw from above"],
        Made::Parts(&[
            Frame(0.0, 0.0, 300.0, 30.0),
            Frame(135.0, -5.0, 30.0, 40.0),
            Line(&[(150.0, -5.0), (150.0, 35.0)]),
        ]),
        Moves::No,
    ),
    above(
        "thing-balloon-plan",
        &["balloon from above"],
        Made::Parts(&[
            Round(15.0, 15.0, 15.0),
            Round(15.0, 15.0, 2.0),
            Line(&[(6.0, 17.0), (9.0, 23.0), (15.0, 25.0)]),
        ]),
        Moves::No,
    ),
    above(
        "thing-spring-plan",
        &["spring from above"],
        Made::Parts(&[Round(12.0, 12.0, 12.0), Round(12.0, 12.0, 9.0)]),
        Moves::No,
    ),
    above(
        "thing-fan-plan",
        &["fan from above"],
        Made::Parts(&[
            Frame(0.0, 0.0, 60.0, 60.0),
            Round(30.0, 30.0, 28.0),
            Round(30.0, 30.0, 5.0),
            Line(&[(35.0, 30.0), (55.2, 23.6), (55.2, 36.4), (34.4, 32.4)]),
            Line(&[(27.5, 34.3), (23.0, 55.0), (11.8, 48.6), (25.7, 32.6)]),
            Line(&[(27.5, 25.7), (11.8, 11.4), (23.0, 5.0), (29.9, 25.0)]),
        ]),
        Moves::No,
    ),
    above(
        "thing-rocket-plan",
        &["rocket from above"],
        Made::Parts(&[
            Round(30.0, 30.0, 15.0),
            Round(30.0, 30.0, 4.0),
            Frame(0.0, 28.5, 15.0, 3.0),
            Frame(45.0, 28.5, 15.0, 3.0),
            Frame(28.5, 0.0, 3.0, 15.0),
            Frame(28.5, 45.0, 3.0, 15.0),
        ]),
        Moves::No,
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

/// The number of the tree that's shown in the gallery.
const SHOWN: u64 = 3;

/// A width and maybe a height, millimetres, or its own size.
pub type Size = Option<(f64, Option<f64>)>;

impl Thing {
    /// Whether no two of it are the same.
    pub fn varies(&self) -> bool {
        matches!(self.id, "thing-tree" | "thing-tree-plan")
    }

    /// The same thing seen from above.
    pub fn from_above(&self) -> Option<&'static Self> {
        let is_it = |t: &&Self| t.id.strip_suffix("-plan") == Some(self.id);
        THINGS.iter().find(is_it)
    }

    /// Its shapes with their traits, standing at `at`: the middle of their bottom edge, or of
    /// all of it for one seen from above. A `size` in millimetres stretches it; without a
    /// height the proportions stay.
    pub fn placed(&self, at: Pt, size: Size) -> Vec<(Shape, Traits)> {
        self.placed_as(at, size, 0)
    }

    /// The one with this number, of a thing that [is always another](Self::varies).
    pub fn placed_as(&self, at: Pt, size: Size, number: u64) -> Vec<(Shape, Traits)> {
        let mut shapes = self.shapes(number);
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

    fn shapes(&self, number: u64) -> Vec<(Shape, Traits)> {
        let mm = |p: Pt| pt(p.x * 10.0, p.y * -10.0);
        let shape = match self.made {
            Made::Parts(parts) => Shape::Figure {
                lines: parts
                    .iter()
                    .map(|p| p.line().into_iter().map(mm).collect())
                    .collect(),
            },
            Made::Drawn(draw) => {
                let mut lines = draw(number);
                for p in lines.iter_mut().flatten() {
                    *p = mm(*p);
                }
                Shape::Figure { lines }
            }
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
            role: self.role(),
            ..Traits::default()
        };
        vec![(shape, traits)]
    }

    /// What it's for, and the line on it where that's done, as the parts are given.
    fn role(&self) -> Option<Role> {
        let (what, from, to) = match self.id {
            "thing-tree" => (Use::Tree, (0.0, 0.0), (0.0, 0.0)),
            // Its line only says that it's seen from above.
            "thing-tree-plan" => (Use::Tree, (0.0, 0.0), (10.0, 0.0)),
            // Of 72 by 27, looking down.
            "thing-person-plan" => (Use::Walk, (36.0, 20.0), (36.0, 0.0)),
            "thing-wall" => (Use::Push, (0.0, 0.0), (0.0, 0.0)),
            "thing-sitting" | "thing-child" | "thing-shelf" => {
                (Use::Behind, (0.0, 0.0), (0.0, 0.0))
            }
            "thing-door" => (Use::Open, (0.0, 0.0), (90.0, 0.0)),
            "thing-cat" | "thing-dog" => (Use::Stroke, (0.0, 0.0), (0.0, 0.0)),
            "thing-table" => (Use::Stand, (0.0, 72.5), (200.0, 72.5)),
            "thing-chair" => (Use::Sit, (5.0, 44.3), (52.0, 47.0)),
            "thing-stool" => (Use::Perch, (5.0, 45.0), (35.0, 45.0)),
            "thing-sofa" => (Use::SitFront, (25.0, 49.0), (185.0, 49.0)),
            // On the mattress, which is as high as the boards.
            "thing-bed" => (Use::Lie, (30.0, 30.0), (198.0, 30.0)),
            "thing-car" => (Use::Drive, (182.0, 90.0), (142.0, 90.0)),
            "thing-bicycle" => (Use::Ride, (58.0, 96.0), (106.0, 103.0)),
            _ => return None,
        };
        let mm = |(x, y): (f64, f64)| pt(x * 10.0, y * -10.0);
        Some(Role {
            what,
            from: mm(from),
            to: mm(to),
        })
    }

    /// The longer of its sides, millimetres: how large it is among the others.
    pub fn longest(&self) -> f64 {
        let around = Bounds::around(self.lines().into_iter().flatten());
        around.map_or(0.0, |b| b.width().max(b.height()))
    }

    /// Its lines, for a small picture of it.
    pub fn lines(&self) -> Vec<Vec<Pt>> {
        self.shapes(SHOWN)
            .iter()
            .flat_map(|(s, _)| s.lines())
            .collect()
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
                paint: None,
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
    fn everything_is_there_from_the_front_and_from_above() {
        let is_above = |t: &&Thing| t.group == Group::Plan;
        let front: Vec<_> = THINGS.iter().filter(|t| !is_above(t)).collect();
        assert_eq!(THINGS.iter().filter(is_above).count(), front.len());
        for thing in front {
            assert!(thing.from_above().is_some(), "{}", thing.id);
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
