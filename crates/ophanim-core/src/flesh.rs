//! One smooth skin around the parts of a body, from no side in particular: how far every spot
//! around them is from the nearest part, and where that's nothing.

use crate::geom::{Pt, pt};

pub(crate) type Spot = [f64; 3];
/// A corner of a triangle, and which way the skin faces there.
pub(crate) type Corner = (Spot, Spot);

/// How far it is from one spot of the grid to the next, centimetres.
const CELL: f64 = 1.2;
/// How far around the parts it's looked at.
const AROUND: f64 = 6.0;
/// How far the skin goes over from a limb into the body.
const OVER: f64 = 5.0;
/// How deep in the drawing the skin is still fitted to it, and how much thicker that makes it
/// at most, centimetres.
const INSIDE: f64 = 8.0;
const THICKER: f64 = 3.0;
/// What differs by less isn't fitted: a grid is no finer, and corners would get spikes.
const NEARLY: f64 = 0.4;
/// How high the toes are.
const TOES: f64 = 4.5;

/// Something without hollows: which way each of its sides faces, and how far out that is.
pub(crate) struct Block {
    sides: Vec<(Spot, f64)>,
    from: Spot,
    to: Spot,
}

fn less(a: Spot, b: Spot) -> Spot {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: Spot, b: Spot) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Spot, b: Spot) -> Spot {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Block {
    /// Around two slices, as tight as something without hollows can be: so it's seen from
    /// everywhere as the drawing's lines go around those.
    pub(crate) fn between(a: &[Spot], b: &[Spot]) -> Self {
        /// What's no farther off a side is on it, centimetres.
        const ON: f64 = 1e-6;
        let all: Vec<Spot> = a.iter().chain(b).copied().collect();
        let mut sides: Vec<(Spot, f64)> = Vec::new();
        for (i, p) in all.iter().enumerate() {
            for (k, q) in all.iter().enumerate().skip(i + 1) {
                for r in &all[k + 1..] {
                    let across = cross(less(*q, *p), less(*r, *p));
                    let long = dot(across, across).sqrt();
                    if long < 1e-6 {
                        continue;
                    }
                    let faces = across.map(|v| v / long);
                    for faces in [faces, faces.map(|v| -v)] {
                        let at = dot(faces, *p);
                        // Many corners are on one side of a slice, which counts once.
                        if all.iter().all(|s| dot(faces, *s) <= at + ON)
                            && !sides.iter().any(|(f, _)| dot(*f, faces) > 1.0 - 1e-9)
                        {
                            sides.push((faces, at));
                        }
                    }
                }
            }
        }
        let end = |f: fn(f64, f64) -> f64, start: f64| {
            std::array::from_fn(|i| all.iter().map(|s| s[i]).fold(start, f))
        };
        Self {
            sides,
            from: end(f64::min, f64::MAX),
            to: end(f64::max, f64::MIN),
        }
    }

    /// How far outside it a spot is, less than 0 inside.
    fn far(&self, spot: Spot) -> f64 {
        let far = self.sides.iter().map(|(faces, at)| dot(*faces, spot) - at);
        far.fold(f64::MIN, f64::max)
    }
}

/// The less of the two, but round where they meet, the more so the more they face apart: two
/// that go on side by side get no thicker. Nor is it round where they face each other, as in an
/// armpit, which would be filled up past the lines of the drawing. `hollow` is how much of a
/// hollow there is between them, from 0 to 1.
fn joined(
    a: f64,
    b: f64,
    slopes: impl Fn() -> [Spot; 2],
    hollow: impl Fn([Spot; 2]) -> f64,
) -> f64 {
    let much = (OVER - (a - b).abs()).max(0.0) / OVER;
    if much == 0.0 {
        return a.min(b);
    }
    let [m, n] = slopes();
    let long = (dot(m, m) * dot(n, n)).sqrt().max(1e-9);
    let apart = (1.0 - dot(m, n) / long).clamp(0.0, 2.0);
    let round = apart.min(2.0 - apart);
    if round < 1e-6 {
        return a.min(b);
    }
    a.min(b) - round * hollow([m, n]) * much * much * OVER / 4.0
}

/// A value at each spot of a grid.
struct Field {
    from: Spot,
    size: [usize; 3],
    values: Vec<f64>,
}

impl Field {
    fn step(&self, axis: usize) -> usize {
        [1, self.size[0], self.size[0] * self.size[1]][axis]
    }

    fn spot(&self, at: [usize; 3]) -> Spot {
        std::array::from_fn(|i| self.from[i] + at[i] as f64 * CELL)
    }

    fn index(&self, at: [usize; 3]) -> usize {
        at[0] + self.size[0] * (at[1] + self.size[1] * at[2])
    }

    fn add(&mut self, block: &Block) {
        let end = |v: f64, i: usize| ((v - self.from[i]) / CELL).max(0.0) as usize;
        let low: [usize; 3] = std::array::from_fn(|i| end(block.from[i] - AROUND, i));
        let high: [usize; 3] =
            std::array::from_fn(|i| (end(block.to[i] + AROUND, i) + 1).min(self.size[i] - 1));
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    let far = block.far(self.spot([x, y, z]));
                    let i = self.index([x, y, z]);
                    self.values[i] = self.values[i].min(far);
                }
            }
        }
    }

    /// Makes what's seen of it from the front end where the lines do that it's drawn with.
    fn fit(&mut self, drawn: &[Vec<Pt>]) {
        let [wide, high, long] = self.size;
        let step = self.step(2);
        // Seen from the front it's as far off as its nearest spot behind there.
        let front: Vec<f64> = (0..step)
            .map(|i| {
                let column = self.values[i..].iter().step_by(step);
                column.copied().fold(AROUND, f64::min)
            })
            .collect();
        let own = self.outline(&front);
        for y in 0..high {
            for x in 0..wide {
                let i = self.index([x, y, 0]);
                let to = outside(drawn, self.flat(x, y));
                if to < -INSIDE || (to > AROUND && front[i] >= AROUND) {
                    continue;
                }
                // Both measured alike, or the skin would be uneven where they don't differ.
                // The toes are thin: made longer, they'd be a spike from aside.
                let more = if to < CELL && self.flat(x, y).y > TOES {
                    (outside(&own, self.flat(x, y)) - to - NEARLY).max(0.0)
                } else {
                    0.0
                };
                let more = more * ((to + INSIDE) / INSIDE).min(1.0);
                for z in 0..long {
                    let v = &mut self.values[i + z * step];
                    // It gets wider and not thicker. What's too much is cut off: moved inwards,
                    // it would come apart where two blocks only touch.
                    let part = (1.0 - (*v - front[i]) / THICKER).max(0.0);
                    *v = (*v - more * part).max(to);
                }
            }
        }
    }

    /// Where a spot of the grid is from the front.
    fn flat(&self, x: usize, y: usize) -> Pt {
        let [x, y, _] = self.spot([x, y, 0]);
        pt(x, y)
    }

    /// The sides of where it's less than 0 from the `front`, each on its own.
    fn outline(&self, front: &[f64]) -> Vec<Vec<Pt>> {
        let mut sides = Vec::new();
        for y in 1..self.size[1] {
            for x in 1..self.size[0] {
                let ends = [[x - 1, y - 1], [x, y - 1], [x, y], [x - 1, y]];
                let ends = ends.map(|[x, y]| (self.flat(x, y), front[self.index([x, y, 0])]));
                let crossed = (0..4).filter_map(|i| {
                    let ((p, a), (q, b)) = (ends[i], ends[(i + 1) % 4]);
                    ((a < 0.0) != (b < 0.0)).then(|| p.lerp(q, a / (a - b)))
                });
                let crossed: Vec<Pt> = crossed.collect();
                sides.extend(crossed.chunks_exact(2).map(<[Pt]>::to_vec));
            }
        }
        sides
    }

    /// Each value a little more like those beside it.
    fn smooth(&mut self) {
        for axis in 0..3 {
            let step = self.step(axis);
            let was = self.values.clone();
            for (i, v) in self.values.iter_mut().enumerate() {
                let before = i.checked_sub(step).map_or(*v, |i| was[i]);
                let after = was.get(i + step).copied().unwrap_or(*v);
                *v = (before + *v * 2.0 + after) / 4.0;
            }
        }
    }

    /// The value anywhere, between those of the spots around it.
    fn at(&self, spot: Spot) -> f64 {
        let on: Spot = std::array::from_fn(|i| {
            ((spot[i] - self.from[i]) / CELL).clamp(0.0, self.size[i] as f64 - 1.001)
        });
        let low = on.map(|v| v as usize);
        (0..8)
            .map(|n| {
                let end: [usize; 3] = std::array::from_fn(|i| low[i] + (n >> i & 1));
                let part = (0..3).map(|i| {
                    let part = on[i] - low[i] as f64;
                    if n >> i & 1 == 1 { part } else { 1.0 - part }
                });
                part.product::<f64>() * self.values[self.index(end)]
            })
            .sum()
    }

    /// How much deeper in it one gets from a spot, straight against its slope there, of how far
    /// that is. All of it where one of its sides is, and little where that's only an edge just
    /// under the side of something else, as the body's is in a shoulder.
    fn deepens(&self, spot: Spot, slope: Spot) -> f64 {
        /// Centimetres.
        const IN: f64 = 3.0;
        let long = dot(slope, slope).sqrt().max(1e-9);
        let inside = std::array::from_fn(|i| spot[i] - slope[i] / long * IN);
        ((self.at(spot) - self.at(inside)) / IN).clamp(0.0, 1.0)
    }

    /// Where in the grid a value is.
    fn spot_of(&self, i: usize) -> Spot {
        let [wide, high, _] = self.size;
        self.spot([i % wide, i / wide % high, i / (wide * high)])
    }

    /// Which way it grows most at a spot of the grid.
    fn slope(&self, i: usize) -> Spot {
        std::array::from_fn(|axis| {
            let step = self.step(axis);
            let before = i.checked_sub(step).map_or(AROUND, |i| self.values[i]);
            self.values.get(i + step).copied().unwrap_or(AROUND) - before
        })
    }
}

/// How far outside some closed lines a point is, less than 0 inside.
pub(crate) fn outside(lines: &[Vec<Pt>], p: Pt) -> f64 {
    let (mut far, mut is_in) = (f64::MAX, false);
    for w in lines.iter().flat_map(|line| line.windows(2)) {
        let [a, b] = [w[0], w[1]];
        let (side, off) = (b - a, p - a);
        let part = (off.dot(side) / side.dot(side).max(1e-12)).clamp(0.0, 1.0);
        let off = off - side * part;
        far = far.min(off.dot(off));
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + side.x * (p.y - a.y) / side.y {
            is_in = !is_in;
        }
    }
    let far = far.sqrt();
    if is_in { -far } else { far }
}

/// The skin around a body, the first, and its limbs, which go over into that, as wide from the
/// front as the closed lines it's `drawn` with, if there are any. Triangles.
pub(crate) fn skin(parts: &[Vec<Block>], drawn: &[Vec<Pt>]) -> Vec<[Corner; 3]> {
    let blocks = || parts.iter().flatten();
    let edge = AROUND + 2.0 * CELL;
    let from: Spot =
        std::array::from_fn(|i| blocks().map(|b| b.from[i]).fold(f64::MAX, f64::min) - edge);
    let to: Spot =
        std::array::from_fn(|i| blocks().map(|b| b.to[i]).fold(f64::MIN, f64::max) + edge);
    let size: [usize; 3] =
        std::array::from_fn(|i| ((to[i] - from[i]) / CELL).ceil().max(1.0) as usize + 1);
    let of = |blocks: &[Block]| {
        let mut field = Field {
            from,
            size,
            values: vec![AROUND; size.iter().product()],
        };
        blocks.iter().for_each(|block| field.add(block));
        field
    };
    let Some((body, limbs)) = parts.split_first() else {
        return Vec::new();
    };
    let body = of(body);
    let mut whole = of(&[]);
    whole.values.clone_from(&body.values);
    for limb in limbs {
        let limb = of(limb);
        let pairs = body.values.iter().zip(&limb.values);
        for (i, (v, (a, b))) in whole.values.iter_mut().zip(pairs).enumerate() {
            let slopes = || [body.slope(i), limb.slope(i)];
            let hollow = |[m, n]: [Spot; 2]| {
                let spot = body.spot_of(i);
                body.deepens(spot, m).min(limb.deepens(spot, n))
            };
            *v = v.min(joined(*a, *b, slopes, hollow));
        }
    }
    if !drawn.is_empty() {
        whole.fit(drawn);
    }
    // Only the ways it faces are smooth: smoothed itself, it would lose the drawing's corners.
    let mut soft = of(&[]);
    soft.values.clone_from(&whole.values);
    soft.smooth();
    around(&whole, &soft)
}

/// The triangles where a field is 0: a corner in each cell that has some of it, joined with
/// those beside it. They face as those of the `soft` one do.
fn around(field: &Field, soft: &Field) -> Vec<[Corner; 3]> {
    let [wide, high, long] = field.size;
    let steps: [usize; 3] = std::array::from_fn(|axis| field.step(axis));
    let mut corners: Vec<Option<Corner>> = vec![None; field.values.len()];
    for z in 0..long - 1 {
        for y in 0..high - 1 {
            for x in 0..wide - 1 {
                let i = field.index([x, y, z]);
                corners[i] = corner(field, soft, [x, y, z]);
            }
        }
    }
    let mut triangles = Vec::new();
    for z in 1..long - 1 {
        for y in 1..high - 1 {
            for x in 1..wide - 1 {
                let i = field.index([x, y, z]);
                for axis in 0..3 {
                    let is = field.values[i] < 0.0;
                    if is == (field.values[i + steps[axis]] < 0.0) {
                        continue;
                    }
                    let [u, v] = [steps[(axis + 1) % 3], steps[(axis + 2) % 3]];
                    let four = [i - u - v, i - v, i, i - u].map(|i| corners[i]);
                    let [Some(a), Some(b), Some(c), Some(d)] = four else {
                        continue;
                    };
                    triangles.extend(if is {
                        [[a, b, c], [a, c, d]]
                    } else {
                        [[a, c, b], [a, d, c]]
                    });
                }
            }
        }
    }
    triangles
}

/// The corner of the skin in a cell, in the middle of where it goes through that.
fn corner(field: &Field, soft: &Field, at: [usize; 3]) -> Option<Corner> {
    let ends: [[usize; 3]; 8] =
        std::array::from_fn(|n| std::array::from_fn(|axis| at[axis] + (n >> axis & 1)));
    let values = ends.map(|end| field.values[field.index(end)]);
    let (mut spot, mut faces, mut many) = ([0.0; 3], [0.0; 3], 0.0);
    for a in 0..8 {
        for axis in 0..3 {
            let b = a | 1 << axis;
            if a == b || (values[a] < 0.0) == (values[b] < 0.0) {
                continue;
            }
            let part = values[a] / (values[a] - values[b]);
            let [p, q] = [a, b].map(|n| field.spot(ends[n]));
            let [m, n] = [a, b].map(|n| soft.slope(soft.index(ends[n])));
            for k in 0..3 {
                spot[k] += p[k] + (q[k] - p[k]) * part;
                faces[k] += m[k] + (n[k] - m[k]) * part;
            }
            many += 1.0;
        }
    }
    let long = dot(faces, faces).sqrt().max(1e-9);
    (many > 0.0).then(|| (spot.map(|v| v / many), faces.map(|v| v / long)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skin_is_closed_and_faces_outwards() {
        let ring = |up: f64| -> Vec<Spot> {
            let corner = |i: usize| (i as f64 / 16.0 * std::f64::consts::TAU).sin_cos();
            let corners = (0..16).map(corner);
            corners.map(|(s, c)| [c * 8.0, up, s * 8.0]).collect()
        };
        let skin = skin(&[vec![Block::between(&ring(0.0), &ring(40.0))]], &[]);
        assert!(skin.len() > 500);
        let mut sides = std::collections::HashMap::new();
        let key = |s: Spot| s.map(|v| (v * 1e6).round() as i64);
        for triangle in &skin {
            for i in 0..3 {
                let ([a, _], [b, _]) = {
                    let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
                    ([a.0, a.1], [b.0, b.1])
                };
                *sides.entry((key(a), key(b))).or_insert(0) += 1;
                *sides.entry((key(b), key(a))).or_insert(0) -= 1;
            }
            for (at, faces) in triangle {
                assert!(dot(*faces, [at[0], at[1] - 20.0, at[2]]) > 0.0, "{at:?}");
                if (10.0..30.0).contains(&at[1]) {
                    assert!((at[0].hypot(at[2]) - 8.0).abs() < 0.5, "{at:?}");
                }
            }
        }
        // Every side has a triangle on both sides, which go round the same way.
        assert!(sides.values().all(|n| *n == 0));
    }
}
