//! FBX files, binary or text: the tree of nodes both are, and the meshes
//! in it where the scene puts them. Whatever other files it names stay closed.

use std::collections::HashMap;

use super::{MOST_READ, Raw, Wrong};
use crate::mesh::Spot;

const BINARY: &[u8] = b"Kaydara FBX Binary  \0";
/// From this version on lengths take eight bytes.
const LONG: u32 = 7500;
/// How deep nodes are read into each other, and how deep things hang on others.
const DEEPEST: usize = 32;
const MOST_NODES: usize = 1_000_000;

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Whole(i64),
    Number(f64),
    Text(String),
    Many(Vec<f64>),
}

impl Value {
    fn number(&self) -> Option<f64> {
        match self {
            Self::Whole(v) => Some(*v as f64),
            Self::Number(v) => Some(*v),
            _ => None,
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// What names an object: a number, or its name before version 7.
    fn key(&self) -> Option<String> {
        match self {
            Self::Whole(v) => Some(v.to_string()),
            Self::Text(text) => Some(text.clone()),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
struct Node {
    name: String,
    values: Vec<Value>,
    inside: Vec<Node>,
}

impl Node {
    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.inside.iter().filter(move |n| n.name == name)
    }

    fn numbers(&self, name: &str) -> Vec<f64> {
        let Some(node) = self.all(name).next() else {
            return Vec::new();
        };
        // In text, they may be in a node of their own.
        let node = node.all("a").next().unwrap_or(node);
        match &*node.values {
            [Value::Many(all)] => all.clone(),
            // What isn't a number keeps its place, so that those after it keep theirs.
            values => values
                .iter()
                .map(|v| v.number().unwrap_or(f64::NAN))
                .collect(),
        }
    }

    /// A property's numbers.
    fn property(&self, name: &str) -> Option<Vec<f64>> {
        // Before version 7 there's one word less before them.
        [("Properties70", "P", 4), ("Properties60", "Property", 3)]
            .iter()
            .flat_map(|(group, one, skip)| {
                let all = self.all(group).flat_map(|group| group.all(one));
                all.map(|p| (p, *skip))
            })
            .find(|(p, _)| p.values.first().and_then(Value::text) == Some(name))
            .map(|(p, skip)| {
                p.values
                    .iter()
                    .skip(skip)
                    .filter_map(Value::number)
                    .collect()
            })
    }

    fn spot(&self, name: &str, otherwise: f64) -> Spot {
        match self.property(name).as_deref() {
            Some([x, y, z, ..]) => [*x, *y, *z],
            _ => [otherwise; 3],
        }
    }

    fn one(&self, name: &str) -> Option<f64> {
        self.property(name)?.first().copied()
    }
}

/// Whether a node is needed: the rest may be large, as pictures in it are.
fn is_needed(name: &str) -> bool {
    matches!(
        name,
        "GlobalSettings"
            | "Objects"
            | "Geometry"
            | "Model"
            | "Vertices"
            | "PolygonVertexIndex"
            | "a"
            | "Properties70"
            | "P"
            | "Properties60"
            | "Property"
            | "Connections"
            | "C"
            | "Connect"
            | "Takes"
            | "Take"
            | "Channel"
            | "Default"
            | "Children"
    )
}

struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
    is_long: bool,
    /// How many more nodes and numbers are read.
    nodes: usize,
    numbers: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Wrong> {
        let end = self.at.checked_add(n).ok_or(Wrong::Unreadable)?;
        let taken = self.data.get(self.at..end).ok_or(Wrong::Unreadable)?;
        self.at = end;
        Ok(taken)
    }

    fn some<const N: usize>(&mut self) -> Result<[u8; N], Wrong> {
        self.take(N)?.try_into().map_err(|_short| Wrong::Unreadable)
    }

    fn whole(&mut self) -> Result<usize, Wrong> {
        Ok(u32::from_le_bytes(self.some()?) as usize)
    }

    fn length(&mut self) -> Result<usize, Wrong> {
        if self.is_long {
            usize::try_from(u64::from_le_bytes(self.some()?)).map_err(|_large| Wrong::Unreadable)
        } else {
            self.whole()
        }
    }

    /// The nodes up to `end`, or to the empty one after the last.
    fn nodes(&mut self, end: usize, deep: usize) -> Result<Vec<Node>, Wrong> {
        let mut nodes = Vec::new();
        while self.at < end {
            let [to, many, _long] = [self.length()?, self.length()?, self.length()?];
            let [n] = self.some()?;
            let name = String::from_utf8_lossy(self.take(n.into())?).into_owned();
            if to == 0 {
                break;
            }
            // It ends after it began, and inside what it's in.
            if to < self.at || to > end {
                return Err(Wrong::Unreadable);
            }
            if is_needed(&name) && deep < DEEPEST {
                self.nodes = self.nodes.checked_sub(1).ok_or(Wrong::TooLarge)?;
                let mut values = Vec::new();
                self.numbers = self.numbers.checked_sub(many).ok_or(Wrong::TooLarge)?;
                for _ in 0..many {
                    values.push(self.value()?);
                }
                let inside = self.nodes(to, deep + 1)?;
                nodes.push(Node {
                    name,
                    values,
                    inside,
                });
            }
            self.at = to;
        }
        Ok(nodes)
    }

    fn value(&mut self) -> Result<Value, Wrong> {
        let [kind] = self.some()?;
        Ok(match kind {
            b'Y' => Value::Whole(i16::from_le_bytes(self.some()?).into()),
            b'C' | b'B' => Value::Whole(self.some::<1>()?[0].into()),
            b'I' => Value::Whole(i32::from_le_bytes(self.some()?).into()),
            b'L' => Value::Whole(i64::from_le_bytes(self.some()?)),
            b'F' => Value::Number(f32::from_le_bytes(self.some()?).into()),
            b'D' => Value::Number(f64::from_le_bytes(self.some()?)),
            b'S' | b'R' => {
                let n = self.whole()?;
                Value::Text(String::from_utf8_lossy(self.take(n)?).into_owned())
            }
            b'f' | b'd' | b'l' | b'i' | b'b' | b'c' => self.many(kind)?,
            _ => return Err(Wrong::Unreadable),
        })
    }

    fn many(&mut self, kind: u8) -> Result<Value, Wrong> {
        let [n, is_packed, long] = [self.whole()?, self.whole()?, self.whole()?];
        self.numbers = self.numbers.checked_sub(n).ok_or(Wrong::TooLarge)?;
        let size = match kind {
            b'f' | b'i' => 4,
            b'd' | b'l' => 8,
            _ => 1,
        };
        let unpacked;
        let bytes = if is_packed == 0 {
            self.take(n * size)?
        } else {
            let packed = self.take(long)?;
            unpacked = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(packed, n * size)
                .map_err(|_broken| Wrong::Unreadable)?;
            &unpacked
        };
        if bytes.len() != n * size {
            return Err(Wrong::Unreadable);
        }
        let four = |b: &[u8]| -> [u8; 4] { std::array::from_fn(|i| b[i]) };
        let eight = |b: &[u8]| -> [u8; 8] { std::array::from_fn(|i| b[i]) };
        let one = |b: &[u8]| match kind {
            b'f' => f32::from_le_bytes(four(b)).into(),
            b'i' => i32::from_le_bytes(four(b)).into(),
            b'd' => f64::from_le_bytes(eight(b)),
            b'l' => i64::from_le_bytes(eight(b)) as f64,
            _ => b[0].into(),
        };
        Ok(Value::Many(bytes.chunks_exact(size).map(one).collect()))
    }
}

/// The text of one.
struct Text<'a> {
    rest: &'a [u8],
    nodes: usize,
    numbers: usize,
}

impl Text<'_> {
    /// To the next that isn't a gap or a remark; whether a line ended on the way.
    fn skip(&mut self) -> bool {
        let mut ends = false;
        loop {
            match self.rest.first() {
                Some(b';') => {
                    let line = self.rest.iter().position(|b| *b == b'\n');
                    self.rest = &self.rest[line.unwrap_or(self.rest.len())..];
                }
                Some(b) if b.is_ascii_whitespace() => {
                    ends |= *b == b'\n';
                    self.rest = &self.rest[1..];
                }
                _ => return ends,
            }
        }
    }

    fn word(&mut self) -> String {
        let is_end =
            |b: &u8| b.is_ascii_whitespace() || matches!(b, b',' | b':' | b'{' | b'}' | b'"');
        let n = self.rest.iter().position(is_end).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(n);
        self.rest = rest;
        String::from_utf8_lossy(word).into_owned()
    }

    fn nodes(&mut self, deep: usize) -> Result<Vec<Node>, Wrong> {
        if deep > DEEPEST {
            return Err(Wrong::Unreadable);
        }
        let mut nodes = Vec::new();
        loop {
            self.skip();
            match self.rest {
                [] => return Ok(nodes),
                [b'}', rest @ ..] => {
                    self.rest = rest;
                    return Ok(nodes);
                }
                _ => {}
            }
            self.nodes = self.nodes.checked_sub(1).ok_or(Wrong::TooLarge)?;
            // MotionBuilder also writes some in quotes.
            let name = if self.is_quoted_name() {
                self.value()?.key().unwrap_or_default()
            } else {
                self.word()
            };
            self.skip();
            self.rest = self.rest.strip_prefix(b":").ok_or(Wrong::Unreadable)?;
            let is_needed = is_needed(&name);
            let mut values = Vec::new();
            let mut is_first = true;
            loop {
                let ends = self.skip();
                match self.rest {
                    [b',', rest @ ..] => {
                        self.rest = rest;
                        self.skip();
                    }
                    _ if ends && !is_first => break,
                    _ => {}
                }
                match self.rest.first() {
                    None | Some(b'{' | b'}') => break,
                    // What follows is the next one's name.
                    _ if ends && is_first && (self.is_name() || self.is_quoted_name()) => break,
                    _ => {}
                }
                is_first = false;
                self.numbers = self.numbers.checked_sub(1).ok_or(Wrong::TooLarge)?;
                let value = self.value()?;
                if is_needed {
                    values.push(value);
                }
            }
            let mut inside = Vec::new();
            if let [b'{', rest @ ..] = self.rest {
                self.rest = rest;
                inside = self.nodes(deep + 1)?;
            }
            if is_needed {
                nodes.push(Node {
                    name,
                    values,
                    inside,
                });
            }
        }
    }

    /// Whether something in quotes is next with a colon after it, as only a name has. It looks
    /// no farther than that: this is asked at every node.
    fn is_quoted_name(&self) -> bool {
        let [b'"', rest @ ..] = self.rest else {
            return false;
        };
        let end = rest.iter().position(|b| *b == b'"');
        end.is_some_and(|end| rest[end + 1..].trim_ascii_start().starts_with(b":"))
    }

    fn is_name(&self) -> bool {
        let mut rest = self.rest.iter();
        rest.find(|b| !b.is_ascii_alphanumeric() && !matches!(b, b'_' | b'|')) == Some(&b':')
    }

    fn value(&mut self) -> Result<Value, Wrong> {
        if let [b'"', rest @ ..] = self.rest {
            let end = rest.iter().position(|b| *b == b'"');
            let (text, rest) = rest.split_at(end.ok_or(Wrong::Unreadable)?);
            self.rest = &rest[1..];
            return Ok(Value::Text(String::from_utf8_lossy(text).into_owned()));
        }
        let word = self.word();
        if word.is_empty() {
            return Err(Wrong::Unreadable);
        }
        Ok(if let Ok(whole) = word.parse() {
            Value::Whole(whole)
        } else if let Ok(number) = word.parse() {
            Value::Number(number)
        } else {
            Value::Text(word)
        })
    }
}

/// Turns and stretches, then moves.
#[derive(Debug, Clone, Copy)]
struct Move {
    by: [Spot; 3],
    to: Spot,
}

impl Move {
    const NONE: Self = Self {
        by: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        to: [0.0; 3],
    };

    fn to(to: Spot) -> Self {
        Self { to, ..Self::NONE }
    }

    fn back(to: Spot) -> Self {
        Self::to(to.map(|v| -v))
    }

    fn stretch([x, y, z]: Spot) -> Self {
        Self {
            by: [[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z]],
            ..Self::NONE
        }
    }

    /// Turned by degrees about each axis, in this order.
    fn turn(by: Spot, order: [usize; 3]) -> Self {
        order.into_iter().fold(Self::NONE, |all, axis| {
            let (sin, cos) = by[axis].to_radians().sin_cos();
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let mut one = Self::NONE;
            (one.by[a][a], one.by[a][b]) = (cos, -sin);
            (one.by[b][a], one.by[b][b]) = (sin, cos);
            one.after(all)
        })
    }

    /// The other way, of one that only turns.
    fn undone(self) -> Self {
        let by = std::array::from_fn(|i| std::array::from_fn(|k| self.by[k][i]));
        Self { by, ..self }
    }

    fn of(&self, spot: Spot) -> Spot {
        std::array::from_fn(|i| super::dot(self.by[i], spot) + self.to[i])
    }

    /// First the other, then this.
    fn after(self, first: Self) -> Self {
        let by = std::array::from_fn(|i| {
            std::array::from_fn(|k| (0..3).map(|n| self.by[i][n] * first.by[n][k]).sum())
        });
        Self {
            by,
            to: self.of(first.to),
        }
    }
}

/// Where a thing is in what it hangs on.
fn local(model: &Node) -> Move {
    let at = |name| Move::to(model.spot(name, 0.0));
    let back = |name| Move::back(model.spot(name, 0.0));
    [
        at("Lcl Translation"),
        at("RotationOffset"),
        at("RotationPivot"),
        turned(model),
        back("RotationPivot"),
        at("ScalingOffset"),
        at("ScalingPivot"),
        Move::stretch(model.spot("Lcl Scaling", 1.0)),
        back("ScalingPivot"),
    ]
    .into_iter()
    .fold(Move::NONE, Move::after)
}

/// How it's turned there.
fn turned(model: &Node) -> Move {
    let order = match model.one("RotationOrder").unwrap_or(0.0) as i64 {
        1 => [0, 2, 1],
        2 => [1, 2, 0],
        3 => [1, 0, 2],
        4 => [2, 0, 1],
        5 => [2, 1, 0],
        _ => [0, 1, 2],
    };
    let turn = |name, order| Move::turn(model.spot(name, 0.0), order);
    turn("PreRotation", [0, 1, 2])
        .after(turn("Lcl Rotation", order))
        .after(turn("PostRotation", [0, 1, 2]).undone())
}

/// Where something is in the scene, with how it's turned and stretched there apart: what hangs
/// on it may take on only some of it.
struct Hung {
    all: Move,
    turned: Move,
    stretched: Move,
    /// How it's stretched itself.
    own: Spot,
}

impl Hung {
    const NONE: Self = Self {
        all: Move::NONE,
        turned: Move::NONE,
        stretched: Move::NONE,
        own: [1.0; 3],
    };

    /// Where `model` is that hangs on it.
    fn then(self, model: &Node) -> Self {
        let own = model.spot("Lcl Scaling", 1.0);
        let stretch = Move::stretch(own);
        let turn = turned(model);
        let turned = self.turned.after(turn);
        let by = match model.one("InheritType").unwrap_or(1.0) as i64 {
            // It's stretched along its own axes.
            0 => turned.after(self.stretched).after(stretch),
            // The same, but for what it hangs on being stretched itself.
            2 => {
                let without = self.own.map(|v| if v == 0.0 { 1.0 } else { 1.0 / v });
                let stretched = self.stretched.after(Move::stretch(without));
                turned.after(stretched).after(stretch)
            }
            _ => self.turned.after(self.stretched).after(turn).after(stretch),
        };
        Self {
            all: Move {
                by: by.by,
                to: self.all.of(local(model).to),
            },
            turned,
            stretched: turned.undone().after(by),
            own,
        }
    }
}

/// Where its own mesh is in it, which what hangs on it doesn't follow.
fn own(model: &Node) -> Move {
    Move::to(model.spot("GeometricTranslation", 0.0))
        .after(Move::turn(model.spot("GeometricRotation", 0.0), [0, 1, 2]))
        .after(Move::stretch(model.spot("GeometricScaling", 1.0)))
}

pub(super) fn read(data: &[u8]) -> Result<Raw, Wrong> {
    let inside = if let Some(rest) = data.strip_prefix(BINARY) {
        let version = rest.get(2..6).ok_or(Wrong::Unreadable)?;
        let version = version.iter().rev().fold(0, |v, b| v << 8 | u32::from(*b));
        let mut bytes = Bytes {
            data,
            at: BINARY.len() + 6,
            is_long: version >= LONG,
            nodes: MOST_NODES,
            numbers: MOST_READ * 4,
        };
        bytes.nodes(data.len(), 0)?
    } else {
        let head = &data[..data.len().min(4096)];
        let is_text = |name: &[u8]| head.windows(name.len()).any(|w| w == name);
        if !is_text(b"FBX") {
            return Err(Wrong::Unreadable);
        }
        let mut text = Text {
            rest: data,
            nodes: MOST_NODES,
            numbers: MOST_READ * 4,
        };
        text.nodes(0)?
    };
    let mut file = Node {
        inside,
        ..Node::default()
    };
    if file.all("Model").next().is_some() {
        with_places(&mut file);
    }
    scene(&file)
}

/// Before version 6 where a model is, is in the first take, and still earlier in a channel of
/// its own. Gives each its place as later ones have it.
fn with_places(file: &mut Node) {
    let take = file.all("Takes").flat_map(|t| t.all("Take")).next();
    let named = |n: &Node, name: &str| n.values.first().and_then(Value::text) == Some(name);
    let mut places: HashMap<String, Node> = HashMap::new();
    let in_take = take.into_iter().flat_map(|t| t.all("Model"));
    for model in file.all("Model").chain(in_take) {
        let Some(name) = model.values.first().and_then(Value::key) else {
            continue;
        };
        let channels = model.all("Channel").filter(|c| named(c, "Transform"));
        let mut all = Vec::new();
        for channel in channels.flat_map(|c| c.all("Channel")) {
            let property = match channel.values.first().and_then(Value::text) {
                Some("T") => "Lcl Translation",
                Some("R") => "Lcl Rotation",
                Some("S") => "Lcl Scaling",
                _ => continue,
            };
            let along = |axis: &str| {
                let mut one = channel.all("Channel").filter(|c| named(c, axis));
                let one = one.next().and_then(|c| c.all("Default").next());
                one.and_then(|d| d.values.first()).and_then(Value::number)
            };
            let [Some(x), Some(y), Some(z)] = ["X", "Y", "Z"].map(along) else {
                continue;
            };
            let words = [property, property, "A"].map(|w| Value::Text(w.into()));
            all.push(Node {
                name: "Property".into(),
                values: words
                    .into_iter()
                    .chain([x, y, z].map(Value::Number))
                    .collect(),
                inside: Vec::new(),
            });
        }
        let place = Node {
            name: "Properties60".into(),
            values: Vec::new(),
            inside: all,
        };
        if !place.inside.is_empty() {
            places.insert(name, place);
        }
    }
    for model in file.inside.iter_mut().filter(|n| n.name == "Model") {
        let name = model.values.first().and_then(Value::key);
        let place = name.and_then(|name| places.remove(&name));
        model.inside.extend(place);
    }
}

/// Every mesh where the scene puts it.
fn scene(file: &Node) -> Result<Raw, Wrong> {
    // Before version 6 models were on their own.
    let objects = || {
        let of_old = file.inside.iter().filter(|n| n.name == "Model");
        file.all("Objects").flat_map(|o| &o.inside).chain(of_old)
    };
    let key = |n: &Node| n.values.first().and_then(Value::key);
    let models: HashMap<String, &Node> = objects()
        .filter(|n| n.name == "Model")
        .filter_map(|n| Some((key(n)?, n)))
        .collect();
    // What each hangs on: a mesh may on several.
    let mut on: HashMap<&str, Vec<&str>> = HashMap::new();
    let links = file
        .all("Connections")
        .flat_map(|c| &c.inside)
        .filter(|c| c.values.first().and_then(Value::text) == Some("OO"))
        .filter_map(|c| Some((c.values.get(1)?.key()?, c.values.get(2)?.key()?)));
    let of_old = file.all("Model").flat_map(|model| {
        let children = model.all("Children").flat_map(|c| &c.values);
        children.filter_map(move |c| Some((c.key()?, key(model)?)))
    });
    let links: Vec<(String, String)> = links.chain(of_old).collect();
    for (what, holder) in &links {
        on.entry(what).or_default().push(holder);
    }
    let place = |model: &str| {
        // From what it hangs on in the end to itself.
        let mut chain = Vec::new();
        let mut at = Some(model);
        while let Some(node) = at.and_then(|at| models.get(at))
            && chain.len() < DEEPEST
        {
            chain.push(*node);
            let holders = at.and_then(|at| on.get(at)).into_iter().flatten();
            at = holders.copied().find(|h| models.contains_key(*h));
        }
        chain.into_iter().rev().fold(Hung::NONE, Hung::then).all
    };
    let mut raw = Raw::default();
    let mut read = 0;
    for mesh in objects().filter(|n| matches!(n.name.as_str(), "Geometry" | "Model")) {
        let (spots, order) = (mesh.numbers("Vertices"), mesh.numbers("PolygonVertexIndex"));
        if spots.len() < 9 || order.len() < 3 {
            continue;
        }
        let Some(name) = key(mesh) else {
            continue;
        };
        let places: Vec<Move> = if mesh.name == "Model" {
            vec![place(&name).after(own(mesh))]
        } else {
            let holders = on.get(name.as_str()).into_iter().flatten();
            let holders = holders.filter_map(|h| Some((h, models.get(*h)?)));
            holders.map(|(h, node)| place(h).after(own(node))).collect()
        };
        for place in places {
            read += spots.len() / 3 + order.len();
            if read > MOST_READ {
                return Err(Wrong::TooLarge);
            }
            let from = raw.spots.len() as i64;
            let spots = spots.chunks_exact(3);
            raw.spots
                .extend(spots.map(|s| place.of([s[0], s[1], s[2]])));
            let mut side = Vec::new();
            for n in &order {
                // The last corner of each is written as what's below nothing.
                if n.is_nan() {
                    side.push(u32::MAX);
                    continue;
                }
                let n = *n as i64;
                let corner = if n < 0 { -(n + 1) } else { n };
                side.push(u32::try_from(from.saturating_add(corner)).unwrap_or(u32::MAX));
                if n < 0 {
                    let side = std::mem::take(&mut side);
                    if side.len() >= 3 {
                        raw.sides.push(side);
                    }
                }
            }
        }
    }
    if raw.sides.is_empty() {
        return Err(Wrong::Empty);
    }
    // Before version 7 it may be among the objects.
    let inside = file.all("Objects").flat_map(|o| o.all("GlobalSettings"));
    let settings = file.all("GlobalSettings").chain(inside).next();
    let one = |name: &str| settings.and_then(|s| s.one(name));
    // Which of its axes goes to the right, near and up, and whether it goes the other way.
    let axis = |name: &str, otherwise: usize| {
        let axis = one(name).map_or(otherwise, |v| (v.max(0.0) as usize).min(2));
        let sign = one(&format!("{name}Sign")).unwrap_or(1.0);
        (axis, if sign < 0.0 { -1.0 } else { 1.0 })
    };
    let axes = [
        axis("CoordAxis", 0),
        axis("FrontAxis", 2),
        axis("UpAxis", 1),
    ];
    let is_each = (0..3).all(|i| axes.iter().any(|(axis, _)| *axis == i));
    let axes = if is_each {
        axes
    } else {
        [(0, 1.0), (2, 1.0), (1, 1.0)]
    };
    for spot in &mut raw.spots {
        *spot = axes.map(|(axis, sign)| spot[axis] * sign);
    }
    raw.unit = one("UnitScaleFactor").filter(|u| *u > 0.0).or(Some(1.0));
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_go_about_x_then_y_then_z() {
        let turn = Move::turn([90.0, 0.0, 90.0], [0, 1, 2]);
        let [x, y, z] = turn.of([0.0, 1.0, 0.0]);
        // Up along z by the first, which the last leaves there.
        assert!(x.abs() < 1e-9 && y.abs() < 1e-9 && (z - 1.0).abs() < 1e-9);
        let back = turn.undone().of([x, y, z]);
        assert!((back[1] - 1.0).abs() < 1e-9);
    }
}
