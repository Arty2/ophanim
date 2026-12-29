//! How people differ: a few builds to choose from, as parts of the person who's drawn.

use crate::body::mix;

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
    /// From 0 to 1: standing at ease, with straighter legs, a hanging arm that's bent, and
    /// a narrower raised hand.
    pub ease: f64,
}

/// As the person is drawn.
pub const DRAWN: Build = Build {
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
    ease: 0.0,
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
    ..DRAWN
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
        ..DRAWN
    },
    // A tall and thin man.
    Build {
        tall: 1.07,
        shoulders: 0.93,
        waist: 0.9,
        hips: 0.86,
        limbs: 0.82,
        ..DRAWN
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
        ..DRAWN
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
        ..DRAWN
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
        ..CHILD
    },
    // Rounder.
    Build {
        shoulders: 1.02,
        waist: 2.1,
        hips: 1.25,
        limbs: 1.6,
        wedge: 1.0,
        ..CHILD
    },
    // Thinner, with a bun.
    Build {
        shoulders: 0.82,
        waist: 1.16,
        hips: 0.86,
        limbs: 1.1,
        bun: 1.0,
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
            ease: mix(self.ease, other.ease, part),
        }
    }

    /// How large the head is, of someone this tall: heads differ less than people do.
    pub(crate) fn head(&self) -> f64 {
        self.head / self.tall.sqrt()
    }
}
