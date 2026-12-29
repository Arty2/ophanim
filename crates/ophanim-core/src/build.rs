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
    /// From 0 to 1: hair down to the neck, and hair in a bun.
    pub long_hair: f64,
    pub bun: f64,
}

/// As the person is drawn.
pub const DRAWN: Build = Build {
    tall: 1.0,
    shoulders: 1.0,
    waist: 1.0,
    hips: 1.0,
    limbs: 1.0,
    thighs: 1.0,
    long_hair: 0.0,
    bun: 0.0,
};

/// A child of about seven.
pub(crate) const CHILD: Build = Build {
    tall: 0.667,
    shoulders: 0.92,
    waist: 1.1,
    hips: 0.96,
    limbs: 1.05,
    thighs: 0.84,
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
        waist: 2.15,
        hips: 1.3,
        limbs: 1.28,
        ..DRAWN
    },
    // A shorter, rounder woman with a bun.
    Build {
        tall: 0.87,
        shoulders: 0.98,
        waist: 1.75,
        hips: 1.3,
        limbs: 1.15,
        bun: 1.0,
        ..DRAWN
    },
    // A short man.
    Build {
        tall: 0.86,
        shoulders: 0.98,
        waist: 1.15,
        hips: 0.98,
        limbs: 1.02,
        ..DRAWN
    },
];

/// Whom a child can be, in the same way: all are as tall.
pub(crate) const KIDS: [Build; 4] = [
    CHILD,
    // With long hair.
    Build {
        shoulders: 0.85,
        limbs: 0.98,
        long_hair: 1.0,
        ..CHILD
    },
    // Rounder.
    Build {
        shoulders: 0.98,
        waist: 1.45,
        hips: 1.12,
        limbs: 1.2,
        ..CHILD
    },
    // Thinner, with a bun.
    Build {
        shoulders: 0.86,
        waist: 1.0,
        hips: 0.9,
        limbs: 0.92,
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
            long_hair: mix(self.long_hair, other.long_hair, part),
            bun: mix(self.bun, other.bun, part),
        }
    }

    /// How large the head is, of someone this tall: heads differ less than people do.
    pub(crate) fn head(&self) -> f64 {
        1.0 / self.tall.sqrt()
    }
}
