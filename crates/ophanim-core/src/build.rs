//! How people differ: a few builds to choose from, as parts of the person who's drawn.

use crate::body::mix;
use crate::people;

/// How someone's built. All of it can be between two, while one becomes the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Build {
    /// Their height, of the drawn person's.
    pub tall: f64,
    /// How wide the shoulders are, the waist, and the hips.
    pub shoulders: f64,
    pub waist: f64,
    pub hips: f64,
    /// How thick the arms and legs are.
    pub limbs: f64,
    /// How thick the thighs are, besides that.
    pub thighs: f64,
    /// How large the head is, besides being larger on who's shorter.
    pub head: f64,
    /// From 0 to 1: a head like a wedge, flat above and widest at the jaw.
    pub wedge: f64,
    /// From 0 to 1: a child's round head.
    pub round: f64,
    /// From 0 to 1: hair in two tails, at the sides.
    pub tails: f64,
    /// From 0 to 1: hair down to the neck, and hair in a bun.
    pub long_hair: f64,
    pub bun: f64,
    /// From 0 to 1: standing at ease, with straighter legs, a hanging arm that's bent, and
    /// a narrower raised hand.
    pub ease: f64,
    /// How far the corners of their head are from the drawn ones, hair and all, centimetres: the
    /// jaw, the temple and the top at the left of the drawing, and those at its right back down.
    pub skull: [[f64; 2]; 6],
    /// How much they're each of those there's a body of, in the order of [`BUILDS`] and then
    /// [`KIDS`]: one altogether.
    pub(crate) who: [f64; people::MANY],
}

/// All of one of those there's a body of.
const fn only(which: usize) -> [f64; people::MANY] {
    let mut who = [0.0; people::MANY];
    who[which] = 1.0;
    who
}

/// As the person is drawn: what everyone differs from.
pub const DRAWN: Build = Build {
    tall: 1.0,
    shoulders: 1.0,
    waist: 1.0,
    hips: 1.0,
    limbs: 1.0,
    thighs: 1.0,
    head: 1.0,
    wedge: 0.0,
    round: 0.0,
    tails: 0.0,
    long_hair: 0.0,
    bun: 0.0,
    ease: 0.0,
    skull: [[0.0; 2]; 6],
    who: only(0),
};

/// A child of about seven: as straight, sturdy and large of head as the one that's drawn.
pub(crate) const CHILD: Build = Build {
    tall: 0.667,
    shoulders: 0.88,
    waist: 1.28,
    hips: 0.92,
    limbs: 1.25,
    thighs: 0.8,
    head: 1.25,
    round: 1.0,
    // Narrower than those two are drawn.
    skull: [
        [2.0, 0.0],
        [1.6, 0.0],
        [0.6, 0.0],
        [0.0, 0.0],
        [-2.8, 0.0],
        [-2.2, 0.0],
    ],
    who: only(4),
    ..DRAWN
};

/// Whom one can be, in the order in which they're gone through.
pub const BUILDS: [Build; 4] = [
    DRAWN,
    // A woman with long hair.
    Build {
        tall: 0.93,
        shoulders: 0.84,
        waist: 0.94,
        hips: 1.04,
        limbs: 0.9,
        long_hair: 1.0,
        who: only(1),
        ..DRAWN
    },
    // A heavy man.
    Build {
        tall: 0.98,
        shoulders: 1.22,
        waist: 2.0,
        hips: 1.3,
        limbs: 1.28,
        wedge: 1.0,
        ease: 1.0,
        // A little higher above.
        skull: [
            [0.0, 0.0],
            [0.0, 0.0],
            [0.0, 1.0],
            [0.0, 1.0],
            [0.0, 0.0],
            [0.0, 0.0],
        ],
        who: only(2),
        ..DRAWN
    },
    // A shorter, rounder woman with a bun.
    Build {
        tall: 0.87,
        shoulders: 0.98,
        waist: 1.6,
        hips: 1.3,
        limbs: 1.15,
        bun: 1.0,
        // Widest at the cheeks.
        skull: [
            [-1.4, 0.4],
            [-0.8, -3.0],
            [-1.2, -0.2],
            [1.0, -0.2],
            [1.2, -3.5],
            [1.4, 0.2],
        ],
        who: only(3),
        ..DRAWN
    },
];

/// Whom a child can be, in the same way: all are as tall.
pub(crate) const KIDS: [Build; 4] = [
    CHILD,
    // With tails.
    Build {
        shoulders: 0.81,
        limbs: 1.17,
        tails: 1.0,
        // Full cheeks.
        skull: [
            [-0.8, -0.2],
            [-0.3, -1.5],
            [-0.6, -0.6],
            [0.6, -0.3],
            [0.3, -1.2],
            [0.8, -0.2],
        ],
        who: only(5),
        ..CHILD
    },
    // Rounder.
    Build {
        shoulders: 1.02,
        waist: 2.1,
        hips: 1.25,
        limbs: 1.6,
        wedge: 1.0,
        // As wide above as at the jaw, on both sides.
        skull: [
            [1.5, 0.0],
            [0.0, 2.0],
            [1.0, 0.8],
            [-1.5, 0.0],
            [0.0, 1.5],
            [-1.5, 0.0],
        ],
        who: only(6),
        ..CHILD
    },
    // Thinner, with a bun.
    Build {
        shoulders: 0.82,
        waist: 1.16,
        hips: 0.86,
        limbs: 1.1,
        bun: 1.0,
        // A small chin.
        skull: [
            [1.6, -0.4],
            [0.4, 1.0],
            [0.5, 0.0],
            [0.0, 0.0],
            [-0.5, 1.0],
            [-1.6, -0.4],
        ],
        who: only(7),
        ..CHILD
    },
];

/// The numbers that files have for [`BUILDS`] and for [`KIDS`]. 2 and 5 were people there are no
/// more.
const NUMBERS: [&[u64]; 2] = [&[0, 1, 3, 4], &[0, 1, 2, 3]];
pub(crate) const GONE: [u64; 2] = [2, 5];

/// The numbers of everyone who's drawn.
pub(crate) fn numbers(is_child: bool) -> &'static [u64] {
    NUMBERS[usize::from(is_child)]
}

/// Which of them has a number. Any other number is the usual one's: files have those for people
/// who never were another.
pub(crate) fn place(is_child: bool, number: u64) -> usize {
    let mut all = numbers(is_child).iter();
    all.position(|n| *n == number).unwrap_or(0)
}

/// The number of whoever's drawn after the one with this number.
pub(crate) fn next(is_child: bool, number: u64) -> u64 {
    let all = numbers(is_child);
    all[(place(is_child, number) + 1) % all.len()]
}

impl Build {
    /// Of someone who's drawn, by the number of what's drawn.
    pub(crate) fn drawn(is_child: bool, number: u64) -> Self {
        let all: &[Self] = if is_child { &KIDS } else { &BUILDS };
        all[place(is_child, number)]
    }

    /// One of them by its number; past the last it starts again.
    pub fn number(n: usize) -> Self {
        BUILDS[n % BUILDS.len()]
    }

    /// Between this and another, by a part from 0 to 1.
    pub(crate) fn mixed(self, other: Self, part: f64) -> Self {
        if part >= 1.0 {
            // Rounding would leave someone nobody else is equal to.
            return other;
        }
        Self {
            tall: mix(self.tall, other.tall, part),
            shoulders: mix(self.shoulders, other.shoulders, part),
            waist: mix(self.waist, other.waist, part),
            hips: mix(self.hips, other.hips, part),
            limbs: mix(self.limbs, other.limbs, part),
            thighs: mix(self.thighs, other.thighs, part),
            head: mix(self.head, other.head, part),
            wedge: mix(self.wedge, other.wedge, part),
            round: mix(self.round, other.round, part),
            tails: mix(self.tails, other.tails, part),
            long_hair: mix(self.long_hair, other.long_hair, part),
            bun: mix(self.bun, other.bun, part),
            ease: mix(self.ease, other.ease, part),
            skull: std::array::from_fn(|i| {
                std::array::from_fn(|k| mix(self.skull[i][k], other.skull[i][k], part))
            }),
            who: std::array::from_fn(|i| mix(self.who[i], other.who[i], part)),
        }
    }

    /// How large the head is, of someone this tall: heads differ less than people do.
    pub(crate) fn head(&self) -> f64 {
        self.head / self.tall.sqrt()
    }
}
