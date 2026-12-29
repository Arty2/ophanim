//! One smooth skin around the parts of a body, from no side in particular: how far every spot
//! around them is from the nearest part, and where that's nothing.

pub(crate) type Spot = [f64; 3];
/// A corner of a triangle, and which way the skin faces there.
pub(crate) type Corner = (Spot, Spot);

/// How far it is from one spot of the grid to the next, centimetres.
const CELL: f64 = 1.2;
/// How far around the parts it's looked at.
const AROUND: f64 = 6.0;
/// How far the skin goes over from a limb into the body.
const OVER: f64 = 5.0;
/// How often it's smoothed, and how much of a thin limb that takes away.
const SMOOTHED: usize = 1;
const TAKEN: f64 = 0.15;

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
    /// Between two slices with as many corners.
    pub(crate) fn between(a: &[Spot], b: &[Spot]) -> Self {
        let all = || a.iter().chain(b);
        let many = (a.len() + b.len()).max(1) as f64;
        let middle = std::array::from_fn(|i| all().map(|s| s[i]).sum::<f64>() / many);
        let mut sides = Vec::new();
        let mut side = |p: Spot, q: Spot, r: Spot| {
            let across = cross(less(q, p), less(r, p));
            let long = dot(across, across).sqrt();
            if long < 1e-9 {
                return;
            }
            let out = if dot(across, less(p, middle)) < 0.0 {
                -long
            } else {
                long
            };
            let faces = across.map(|v| v / out);
            sides.push((faces, dot(faces, p)));
        };
        let third = a.len() / 3;
        for ring in [a, b] {
            if let [p, ..] = ring {
                side(*p, ring[third], ring[2 * third]);
            }
        }
        for i in 0..a.len() {
            let k = (i + 1) % a.len();
            side(a[i], a[k], b[i]);
            side(b[i], a[k], b[k]);
        }
        let end = |f: fn(f64, f64) -> f64, start: f64| {
            std::array::from_fn(|i| all().map(|s| s[i]).fold(start, f))
        };
        Self {
            sides,
            from: end(f64::min, f64::MAX),
            to: end(f64::max, f64::MIN),
        }
    }

    /// Makes it larger to all sides by so much.
    pub(crate) fn grow(&mut self, by: f64) {
        self.sides.iter_mut().for_each(|(_, at)| *at += by);
        self.from = self.from.map(|v| v - by);
        self.to = self.to.map(|v| v + by);
    }

    /// How far outside it a spot is, less than 0 inside.
    fn far(&self, spot: Spot) -> f64 {
        let far = self.sides.iter().map(|(faces, at)| dot(*faces, spot) - at);
        far.fold(f64::MIN, f64::max)
    }
}

/// The less of the two, but round where they meet, the more so the more they face apart: two
/// that go on side by side get no thicker.
fn joined(a: f64, b: f64, slopes: impl Fn() -> [Spot; 2]) -> f64 {
    let much = (OVER - (a - b).abs()).max(0.0) / OVER;
    if much == 0.0 {
        return a.min(b);
    }
    let [m, n] = slopes();
    let long = (dot(m, m) * dot(n, n)).sqrt().max(1e-9);
    let apart = (1.0 - dot(m, n) / long).clamp(0.0, 1.0);
    a.min(b) - apart * much * much * OVER / 4.0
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

    /// Which way it grows most at a spot of the grid.
    fn slope(&self, i: usize) -> Spot {
        std::array::from_fn(|axis| {
            let step = self.step(axis);
            let before = i.checked_sub(step).map_or(AROUND, |i| self.values[i]);
            self.values.get(i + step).copied().unwrap_or(AROUND) - before
        })
    }
}

/// The skin around a body, the first, and its limbs, which go over into that. Triangles.
pub(crate) fn skin(parts: &[Vec<Block>]) -> Vec<[Corner; 3]> {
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
            *v = v.min(joined(*a, *b, || [body.slope(i), limb.slope(i)]));
        }
    }
    (0..SMOOTHED).for_each(|_| whole.smooth());
    whole.values.iter_mut().for_each(|v| *v -= TAKEN);
    around(&whole)
}

/// The triangles where a field is 0: a corner in each cell that has some of it, joined with
/// those beside it.
fn around(field: &Field) -> Vec<[Corner; 3]> {
    let [wide, high, long] = field.size;
    let steps: [usize; 3] = std::array::from_fn(|axis| field.step(axis));
    let mut corners: Vec<Option<Corner>> = vec![None; field.values.len()];
    for z in 0..long - 1 {
        for y in 0..high - 1 {
            for x in 0..wide - 1 {
                let i = field.index([x, y, z]);
                corners[i] = corner(field, [x, y, z]);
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
fn corner(field: &Field, at: [usize; 3]) -> Option<Corner> {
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
            let [m, n] = [a, b].map(|n| field.slope(field.index(ends[n])));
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
        let skin = skin(&[vec![Block::between(&ring(0.0), &ring(40.0))]]);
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
