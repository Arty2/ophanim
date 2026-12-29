//! How people differ: a few builds to choose from, as parts of the person who's drawn.

use crate::body::mix;

/// How a head differs from one that's round about its middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    /// How flat it is before it, from 1, which is round, to 0.
    pub flat: f64,
    /// The neck, the jaw, the brow and the top: how far ahead and how far back it goes, and how
    /// much lower it is at the front than where it's widest, each of half of how wide it is.
    pub slices: [[f64; 3]; 4],
}

impl Face {
    /// How far ahead a corner of a slice is, and how much lower, of half of how wide that is.
    /// `ahead` is the same around a ring: from -1, right behind, to 1.
    pub(crate) fn at(&self, slice: usize, ahead: f64) -> [f64; 2] {
        let [front, behind, lower] = self.slices[slice.min(self.slices.len() - 1)];
        let off = if ahead > 0.0 {
            front * ahead.powf(self.flat)
        } else {
            behind * ahead
        };
        [off, lower * ahead]
    }

    fn mixed(self, other: Self, part: f64) -> Self {
        let slices = std::array::from_fn(|i| {
            std::array::from_fn(|k| mix(self.slices[i][k], other.slices[i][k], part))
        });
        Self {
            flat: mix(self.flat, other.flat, part),
            slices,
        }
    }
}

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
    /// From 0 to 1: a breast under a blouse, as one shape.
    pub breast: f64,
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
    /// From 0 to 1: cropped hair, full above the ears and tousled, on a grown-up.
    pub cropped: f64,
    /// From 0 to 1: standing at ease, with straighter legs, a hanging arm that's bent, and
    /// a narrower raised hand.
    pub ease: f64,
    /// How far the corners of their head are from the drawn ones, hair and all, centimetres: the
    /// jaw, the temple and the top at the left of the drawing, and those at its right back down.
    pub skull: [[f64; 2]; 6],
    pub face: Face,
}

/// As the person is drawn, without their hair: what everyone differs from.
const PLAIN: Build = Build {
    tall: 1.0,
    shoulders: 1.0,
    waist: 1.0,
    hips: 1.0,
    limbs: 1.0,
    thighs: 1.0,
    breast: 0.0,
    head: 1.0,
    wedge: 0.0,
    round: 0.0,
    tails: 0.0,
    long_hair: 0.0,
    bun: 0.0,
    cropped: 0.0,
    ease: 0.0,
    skull: [[0.0; 2]; 6],
    // An even face, and a chin that's just there.
    face: Face {
        flat: 0.65,
        slices: [
            [0.8, 1.1, 0.05],
            [1.1, 0.65, 0.18],
            [0.98, 1.1, 0.05],
            [0.9, 1.3, 0.0],
        ],
    },
};

/// As the person is drawn, with cropped hair.
pub const DRAWN: Build = Build {
    cropped: 1.0,
    ..PLAIN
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
    // A small chin under a flat face, and much head behind.
    face: Face {
        flat: 0.5,
        slices: [
            [0.9, 1.1, 0.05],
            [1.05, 0.9, 0.12],
            [0.98, 1.02, 0.05],
            [0.95, 1.15, 0.0],
        ],
    },
    ..PLAIN
};

/// Whom one can be, in the order in which they're gone through.
pub const BUILDS: [Build; 6] = [
    DRAWN,
    // A woman with long hair.
    Build {
        tall: 0.93,
        shoulders: 0.84,
        waist: 0.94,
        hips: 1.04,
        limbs: 0.9,
        breast: 1.0,
        long_hair: 1.0,
        // It falls wide.
        skull: [
            [-0.8, 0.0],
            [-0.4, 0.0],
            [-1.2, -1.0],
            [0.0, 0.3],
            [0.4, 0.5],
            [0.3, 0.0],
        ],
        // A softer one.
        face: Face {
            flat: 0.8,
            slices: [
                [0.8, 1.0, 0.05],
                [1.08, 0.6, 0.14],
                [1.06, 1.05, 0.03],
                [1.0, 1.2, 0.0],
            ],
        },
        ..PLAIN
    },
    // A tall and thin man.
    Build {
        tall: 1.07,
        shoulders: 0.93,
        waist: 0.9,
        hips: 0.86,
        limbs: 0.82,
        // Long, with a narrow chin and crown.
        skull: [
            [1.0, -1.5],
            [0.2, 1.0],
            [1.2, 0.8],
            [-0.3, 0.6],
            [-0.2, 1.6],
            [-0.9, -1.5],
        ],
        // A long chin, and a forehead that goes back.
        face: Face {
            flat: 0.6,
            slices: [
                [0.75, 1.1, 0.05],
                [1.2, 0.8, 0.3],
                [0.96, 1.15, 0.05],
                [0.65, 1.5, 0.0],
            ],
        },
        ..PLAIN
    },
    // A heavy man.
    Build {
        tall: 0.98,
        shoulders: 1.14,
        waist: 2.0,
        hips: 1.3,
        limbs: 1.28,
        wedge: 1.0,
        ease: 1.0,
        // Broad and square.
        face: Face {
            flat: 0.5,
            slices: [
                [0.85, 1.05, 0.05],
                [1.05, 0.75, 0.12],
                [0.95, 1.0, 0.0],
                [0.9, 1.1, 0.0],
            ],
        },
        ..PLAIN
    },
    // A shorter, rounder woman with a bun.
    Build {
        tall: 0.87,
        shoulders: 0.98,
        waist: 1.6,
        hips: 1.3,
        limbs: 1.15,
        breast: 1.0,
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
        // Round cheeks.
        face: Face {
            flat: 0.75,
            slices: [
                [0.85, 1.05, 0.05],
                [1.0, 0.75, 0.08],
                [1.0, 1.0, 0.05],
                [1.0, 1.1, 0.0],
            ],
        },
        ..PLAIN
    },
    // A short person, with hair over the ears.
    Build {
        tall: 0.86,
        shoulders: 0.9,
        waist: 1.05,
        hips: 1.02,
        limbs: 0.95,
        breast: 0.4,
        long_hair: 0.5,
        // Round above, and straight below.
        skull: [
            [0.3, -1.5],
            [-1.6, -1.0],
            [-1.8, -1.0],
            [1.5, -0.5],
            [2.0, 0.0],
            [-0.2, -1.5],
        ],
        // A small chin under a high forehead.
        face: Face {
            flat: 0.7,
            slices: [
                [0.8, 1.05, 0.05],
                [0.98, 0.6, 0.18],
                [1.08, 1.05, 0.0],
                [1.1, 1.1, 0.0],
            ],
        },
        ..PLAIN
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
        // Smaller still.
        face: Face {
            flat: 0.8,
            slices: [
                [0.9, 1.05, 0.05],
                [0.9, 0.8, 0.14],
                [0.98, 1.0, 0.05],
                [1.0, 1.05, 0.0],
            ],
        },
        ..CHILD
    },
    // Rounder.
    Build {
        shoulders: 1.02,
        waist: 2.1,
        hips: 1.25,
        limbs: 1.6,
        wedge: 1.0,
        // A flat face with a jaw, that goes up to the ears.
        face: Face {
            flat: 0.45,
            slices: [
                [0.69, 0.92, 0.06],
                [0.96, 0.51, 0.19],
                [0.95, 1.11, 0.06],
                [0.8, 1.07, 0.0],
            ],
        },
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
        // A narrower face with a chin.
        face: Face {
            flat: 0.65,
            slices: [
                [0.85, 1.05, 0.05],
                [1.06, 0.82, 0.18],
                [0.9, 1.0, 0.05],
                [0.85, 1.1, 0.0],
            ],
        },
        ..CHILD
    },
];

/// The number of whoever's drawn after the one with this number.
pub(crate) fn next(is_child: bool, number: u64) -> u64 {
    let many = if is_child { KIDS.len() } else { BUILDS.len() } as u64;
    if number < many {
        (number + 1) % many
    } else {
        1
    }
}

impl Build {
    /// Of someone who's drawn, by the number of what's drawn. Any other number is the usual
    /// one: files have those for people who never were another.
    pub(crate) fn drawn(is_child: bool, number: u64) -> Self {
        let all: &[Self] = if is_child { &KIDS } else { &BUILDS };
        let own = usize::try_from(number).ok().and_then(|n| all.get(n));
        own.copied().unwrap_or(all[0])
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
            breast: mix(self.breast, other.breast, part),
            head: mix(self.head, other.head, part),
            wedge: mix(self.wedge, other.wedge, part),
            round: mix(self.round, other.round, part),
            tails: mix(self.tails, other.tails, part),
            long_hair: mix(self.long_hair, other.long_hair, part),
            bun: mix(self.bun, other.bun, part),
            cropped: mix(self.cropped, other.cropped, part),
            ease: mix(self.ease, other.ease, part),
            skull: std::array::from_fn(|i| {
                std::array::from_fn(|k| mix(self.skull[i][k], other.skull[i][k], part))
            }),
            face: self.face.mixed(other.face, part),
        }
    }

    /// How large the head is, of someone this tall: heads differ less than people do.
    pub(crate) fn head(&self) -> f64 {
        self.head / self.tall.sqrt()
    }
}
