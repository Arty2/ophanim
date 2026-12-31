use super::*;
use crate::drawing::{Drawing, Shape};
use crate::file::{self, Document};
use crate::geom::{Bounds, Pt};
use crate::mesh::View;
use crate::model::{Kind, Model};

/// A block with legs under it, y up, its front at z: `unit` of its units are a metre.
fn chair(unit: f64) -> String {
    let mut text = "mtllib ../../secret.mtl\n".to_owned();
    let mut block = |x: [f64; 2], y: [f64; 2], z: [f64; 2]| {
        for i in 0..8 {
            let [x, y, z] = [x[i & 1], y[i >> 1 & 1], z[i >> 2]].map(|v| v * unit);
            text += &format!("v {x} {y} {z}\n");
        }
        for side in [
            "0 1 3 2", "4 6 7 5", "0 4 5 1", "2 3 7 6", "0 2 6 4", "1 5 7 3",
        ] {
            let corners = side.split(' ').map(|c| c.parse::<i64>().unwrap() - 8);
            let corners: Vec<String> = corners.map(|c| format!("{c}//{c}")).collect();
            text += &format!("f {}\n", corners.join(" "));
        }
    };
    block([-0.25, 0.25], [0.42, 0.47], [-0.25, 0.25]);
    block([-0.25, 0.25], [0.47, 0.9], [-0.25, -0.2]);
    for (x, z) in [(-0.25, -0.25), (0.2, -0.25), (-0.25, 0.2), (0.2, 0.2)] {
        block([x, x + 0.05], [0.0, 0.42], [z, z + 0.05]);
    }
    text
}

fn placed(form: Form) -> (Model, Vec<u8>) {
    let bytes = form.to_bytes();
    let model = Model::of_form(
        PictureId::of(&bytes),
        Arc::new(form),
        View::Front,
        Pt::default(),
    );
    (model, bytes)
}

fn size(text: &str, kind: &str) -> [f64; 3] {
    placed(Form::read(text.as_bytes(), kind).unwrap()).0.size()
}

fn is_near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0)
}

#[test]
fn a_chair_has_its_size_whatever_its_unit_and_way_up() {
    for unit in [1.0, 100.0, 1000.0] {
        let is = size(&chair(unit), "obj");
        assert!(is_near(is, [500.0, 500.0, 900.0]), "{unit}: {is:?}");
    }
    // As a program for drawing houses writes it: z up, and the front at the other side.
    let turned: String = chair(1.0)
        .lines()
        .map(|line| match line.strip_prefix("v ") {
            Some(spot) => {
                let v: Vec<f64> = spot.split(' ').map(|v| v.parse().unwrap()).collect();
                format!("v {} {} {}\n", v[0], -v[2], v[1])
            }
            None => format!("{line}\n"),
        })
        .collect();
    let (one, other) = (
        Form::read(chair(1.0).as_bytes(), "obj").unwrap(),
        Form::read(turned.as_bytes(), "obj").unwrap(),
    );
    assert_eq!(one, other);
    // Lines that go on in the next, with the line ends of Windows.
    let long = chair(1.0).replace(' ', " \\\n").replace('\n', "\r\n");
    assert_eq!(Form::read(long.as_bytes(), "obj").unwrap(), one);
    let said = format!("# File units = millimeters\n{}", chair(3000.0));
    assert!(is_near(size(&said, "obj"), [1500.0, 1500.0, 2700.0]));
    // A remark that ends with a folder's name goes on in none.
    let folder = format!("# C:\\chairs\\\n{}", chair(1.0));
    assert_eq!(Form::read(folder.as_bytes(), "obj").unwrap(), one);
}

#[test]
fn only_the_outline_and_sharp_edges_are_drawn() {
    // A pipe of 24 sides, open at both ends, cut into triangles.
    let mut text = String::new();
    for i in 0..24 {
        let (sin, cos) = (f64::from(i) * 15.0).to_radians().sin_cos();
        for y in [0, 1] {
            text += &format!("v {cos} {y} {sin}\n");
        }
    }
    for i in 0..24 {
        let at = |n: i32| (i * 2 + n) % 48 + 1;
        text += &format!(
            "f {} {} {}\nf {} {} {}\n",
            at(0),
            at(1),
            at(3),
            at(0),
            at(3),
            at(2)
        );
    }
    let form = Form::read(text.as_bytes(), "obj").unwrap();
    assert!(form.sides().iter().all(|s| s.is_sheet));
    let (model, _) = placed(form);
    let lines = Shape::Model(model).lines();
    // Seen straight from the front: the two sides, and each end as a flat line.
    let around = Bounds::around(lines.iter().flatten().copied()).unwrap();
    let upright: f64 = lines
        .iter()
        .flat_map(|l| l.windows(2))
        .filter(|w| (w[0].x - w[1].x).abs() < 1.0)
        .map(|w| w[0].dist(w[1]))
        .sum();
    assert!((upright - around.height() * 2.0).abs() < 5.0, "{lines:?}");
}

#[test]
fn a_closed_thing_is_told_from_a_sheet_however_its_sides_go_round() {
    // Every other side the wrong way round.
    let mut is_other = false;
    let text: String = chair(1.0)
        .lines()
        .map(|line| {
            is_other = !is_other;
            match line.strip_prefix("f ") {
                Some(side) if is_other => {
                    let corners: Vec<&str> = side.split(' ').rev().collect();
                    format!("f {}\n", corners.join(" "))
                }
                _ => format!("{line}\n"),
            }
        })
        .collect();
    let form = Form::read(text.as_bytes(), "obj").unwrap();
    let spots: Vec<Spot> = form.spots(0).collect();
    let volume: f64 = form
        .sides()
        .iter()
        .map(|s| dot(normal(&spots, &s.corners), spots[s.corners[0] as usize]))
        .sum();
    assert!(volume > 0.0);
}

#[test]
fn a_side_with_a_hollow_is_cut_and_one_that_crosses_itself_is_no_trouble() {
    let text = "v 0 0 0\nv 2 0 0\nv 2 2 0\nv 1 0.5 0\nv 0 2 0\nf 1 2 3 4 5\n";
    let form = Form::read(text.as_bytes(), "obj").unwrap();
    assert_eq!(form.sides().len(), 3);
    let crossed = "v 0 0 0\nv 2 0 0\nv 0 2 0\nv 3 1 0\nf 1 2 3 4\n";
    Form::read(crossed.as_bytes(), "obj").unwrap();
}

#[test]
fn one_with_very_many_sides_is_made_coarser() {
    let n = 400;
    let mut text = String::new();
    for y in 0..=n {
        for x in 0..=n {
            let z = f64::from(x * y % 7) * 0.001;
            text += &format!("v {} {} {z}\n", f64::from(x) / 200.0, f64::from(y) / 200.0);
        }
    }
    for y in 0..n {
        for x in 0..n {
            let at = y * (n + 1) + x + 1;
            text += &format!("f {} {} {} {}\n", at, at + 1, at + n + 2, at + n + 1);
        }
    }
    let form = Form::read(text.as_bytes(), "obj").unwrap();
    assert!((5000..=MOST_SIDES * 2).contains(&form.sides().len()));
    let is = placed(form).0.size();
    assert!(
        (is[0] - 2000.0).abs() < 20.0 && (is[2] - 2000.0).abs() < 20.0,
        "{is:?}"
    );
}

#[test]
fn it_is_kept_in_the_drawing_and_stands_up_every_way() {
    let (model, bytes) = placed(Form::read(chair(1.0).as_bytes(), "obj").unwrap());
    let mut document = Document::default();
    document.pictures.add(bytes.into());
    let mut drawing = Drawing::default();
    let style = crate::board::Board::default().style;
    let id = drawing.add(style, Shape::Model(model.clone()));
    document.versions.push(drawing);
    let text = file::to_json(&document).unwrap();
    let read = file::from_json(&text).unwrap();
    assert_eq!(read, document);
    let shape = &read.versions[0].get(id).unwrap().shape;
    assert_eq!(shape.lines(), Shape::Model(model.clone()).lines());
    // Without what it is, it's no drawing.
    document.pictures = crate::picture::Pictures::default();
    file::from_json(&file::to_json(&document).unwrap()).unwrap_err();

    let mut way = model.clone();
    let mut highs = Vec::new();
    for _ in 0..WAYS {
        way = way.stood_up().unwrap();
        highs.push(way.size()[2].round());
    }
    assert_eq!(way, model);
    assert_eq!(highs.iter().filter(|h| **h == 900.0).count(), 2);
    assert_eq!(
        Model::new(Kind::Chair, View::Front, Pt::default(), 0).stood_up(),
        None
    );
}

/// A square leaf a metre wide that hangs on something ten to the right and is twice as large,
/// in centimetres, z up.
const TEXT: &str = r#"; FBX 7.4.0 project file
GlobalSettings:  {
    Version: 1000
    Properties70:  {
        P: "UpAxis", "int", "Integer", "",2
        P: "UpAxisSign", "int", "Integer", "",1
        P: "FrontAxis", "int", "Integer", "",1
        P: "FrontAxisSign", "int", "Integer", "",-1
        P: "CoordAxis", "int", "Integer", "",0
        P: "CoordAxisSign", "int", "Integer", "",1
        P: "UnitScaleFactor", "double", "Number", "",1
    }
}
Objects:  {
    Geometry: 9007199254740993, "Geometry::", "Mesh" {
        Vertices: *12 {
            a: -50,0,0,50,0,0,50,0,100,
-50,0,100
        }
        PolygonVertexIndex: *4 {
            a: 0,1,2,-4
        }
        Edges: *0 {
        }
    }
    Model: 2, "Model::Leaf", "Mesh" {
        Properties70:  {
            P: "Lcl Translation", "Lcl Translation", "", "A",0,0,10
            P: "Lcl Rotation", "Lcl Rotation", "", "A",0,0,90
        }
        Shading: T
        Culling: "CullingOff"
    }
    Model: 3, "Model::Holder", "Null" {
        Properties70:  {
            P: "Lcl Translation", "Lcl Translation", "", "A",10,0,0
            P: "Lcl Scaling", "Lcl Scaling", "", "A",2,2,2
        }
    }
}
Connections:  {
    ;Geometry::, Model::Leaf
    C: "OO",9007199254740993,2
    C: "OO",2,3
    C: "OO",3,0
}
"#;

#[test]
fn a_text_of_the_other_kind_is_read_where_its_scene_puts_it() {
    let is = size(TEXT, "fbx");
    // Turned a quarter, it's seen from its edge.
    assert!(is[0] < 1.0 && (is[1] - 2000.0).abs() < 1.0, "{is:?}");
    assert!((is[2] - 2000.0).abs() < 1.0, "{is:?}");
    // And as version 6 wrote it, with everything in one node.
    let old = r#"; FBX 6.1.0 project file
Objects:  {
    Model: "Model::Cube", "Mesh" {
        Properties60:  {
            Property: "Lcl Scaling", "Lcl Scaling", "A+",3,1,1
        }
        Vertices: 0,0,0,100,0,0,
            100,100,0,0,100,0
        PolygonVertexIndex: 0,1,2,-4
    }
}
Connections:  {
    Connect: "OO", "Model::Cube", "Model::Scene"
}
"#;
    let is = size(old, "fbx");
    assert!(
        (is[0] - 3000.0).abs() < 1.0 && (is[2] - 1000.0).abs() < 1.0,
        "{is:?}"
    );
}

#[test]
fn settings_among_the_objects_count_too_and_a_wrong_number_spoils_one_corner() {
    let from = TEXT.find("GlobalSettings").unwrap();
    let to = TEXT.find("Objects:").unwrap();
    let settings = &TEXT[from..to];
    let moved = TEXT.replace(settings, "");
    let moved = moved.replace("Objects:  {", &format!("Objects:  {{\n{settings}"));
    assert!(is_near(size(&moved, "fbx"), size(TEXT, "fbx")));
    // Two sides, one of them with a corner nobody can read.
    let more = TEXT
        .replace("-50,0,100\n", "-50,0,100,-1.#IND,0,0,90,0,0\n")
        .replace("a: 0,1,2,-4", "a: 0,1,4,-6,0,1,2,-4");
    assert_ne!(more, TEXT);
    assert!(is_near(size(&more, "fbx"), size(TEXT, "fbx")));
}

#[test]
fn a_sheet_that_lies_stands_up_as_large_as_it_was() {
    let sheet = "v 0 0 0\nv 1 0 0\nv 1 0 1\nv 0 0 1\nf 1 2 3 4\n";
    let (flat, _) = placed(Form::read(sheet.as_bytes(), "obj").unwrap());
    let long = |m: &Model| m.size().into_iter().fold(0.0, f64::max);
    let mut way = flat.clone();
    for _ in 0..6 {
        way = way.stood_up().unwrap();
        assert!((long(&way) / long(&flat) - 1.0).abs() < 1e-6 && way.is_valid());
    }
}

#[test]
fn what_hangs_on_something_stretched_takes_on_what_the_file_says() {
    // The leaf, which is turned by 90 degrees about z, hangs on what's three times as wide.
    let deep_and_high = |inherits: u32| {
        let text = TEXT.replace("\"A\",2,2,2", "\"A\",1,3,1").replace(
            "P: \"Lcl Rotation\"",
            &format!("P: \"InheritType\", \"enum\", \"\", \"\",{inherits}\n P: \"Lcl Rotation\""),
        );
        let is = size(&text, "fbx");
        assert!(is[0] < 1.0, "{is:?}");
        [is[1], is[2]].map(f64::round)
    };
    // Stretched along its own axes, those of the scene, or not at all.
    assert_eq!(deep_and_high(0), [1000.0, 1000.0]);
    assert_eq!(deep_and_high(1), [3000.0, 1000.0]);
    assert_eq!(deep_and_high(2), [1000.0, 1000.0]);
}

#[test]
fn before_version_6_the_first_take_says_where_things_are() {
    let channel = |name: &str, [x, y, z]: [f64; 3]| {
        let axes = [("X", x), ("Y", y), ("Z", z)].map(|(axis, v)| {
            format!("Channel: \"{axis}\" {{\n Default: {v}\n Color: 1,1,1\n }}\n")
        });
        format!("Channel: \"{name}\" {{\n{}}}\n", axes.concat())
    };
    let one = |name: &str, more: &str| {
        format!(
            "Model: \"Model::{name}\" {{\n Version: 194\n{more}\n Vertices: 0,0,0,100,0,0\n ,100,100,0,0,100,0
 PolygonVertexIndex: 0,1,2,-4\n}}\n"
        )
    };
    let take = |name: &str, to: [f64; 3], by: [f64; 3]| {
        format!(
            "Model: \"Model::{name}\" {{\n Channel: \"Transform\" {{\n{}{}}}\n}}\n",
            channel("T", to),
            channel("S", by)
        )
    };
    let text = format!(
        "; FBX 5.8.0 project file\n\"In quotes\": {{\n \"Also\": 1\n}}\n{}{}Takes: {{\n Take: \"One\" {{\n{}{}}}\n}}\n",
        one("A", "Children: \"Model::B\""),
        one("B", ""),
        take("A", [0.0; 3], [2.0; 3]),
        take("B", [150.0, 0.0, 0.0], [1.0; 3]),
    );
    // The second begins at 300 and is twice as large, as what it hangs on.
    let is = size(&text, "fbx");
    assert!((is[0] - 5000.0).abs() < 1.0, "{is:?}");
    assert!((is[2] - 2000.0).abs() < 1.0, "{is:?}");
}

#[test]
fn a_mark_of_the_encoding_is_no_trouble() {
    let marked = |text: &str| size(&format!("\u{feff}{text}"), "obj");
    let chair = chair(1.0);
    assert_eq!(marked(&chair), size(&chair, "obj"));
    // The first corner counts, too.
    let sheet = "v 0 0 0\nv 50 0 0\nv 50 100 0\nv 0 100 0\nf 1 2 3 4\n";
    assert_eq!(marked(sheet), size(sheet, "obj"));
    assert_eq!(size(&format!("\u{feff}{TEXT}"), "fbx"), size(TEXT, "fbx"));
}

#[test]
fn a_long_text_without_quotes_takes_no_longer_than_others() {
    let long = "; FBX\n".to_owned() + &"A: 1\n".repeat(400_000);
    let since = std::time::Instant::now();
    Form::read(long.as_bytes(), "fbx").unwrap_err();
    // Looking through all the rest at each would take minutes.
    assert!(since.elapsed().as_secs() < 10);
}

/// The same as a binary file, packed as programs do.
fn binary(version: u32) -> Vec<u8> {
    let is_long = version >= 7500;
    let length = |v: usize| {
        if is_long {
            (v as u64).to_le_bytes().to_vec()
        } else {
            (v as u32).to_le_bytes().to_vec()
        }
    };
    let head = if is_long { 25 } else { 13 };
    // Each gives its bytes for where it's put, as ends are counted from the start.
    fn node(
        at: usize,
        name: &str,
        values: &[Vec<u8>],
        inside: &dyn Fn(usize) -> Vec<u8>,
        length: &dyn Fn(usize) -> Vec<u8>,
        head: usize,
    ) -> Vec<u8> {
        let values_are = values.concat();
        let start = at + head + name.len() + values_are.len();
        let within = inside(start);
        let mut out = length(start + within.len());
        out.extend(length(values.len()));
        out.extend(length(values_are.len()));
        out.push(name.len() as u8);
        out.extend(name.bytes());
        out.extend(values_are);
        out.extend(within);
        out
    }
    let text = |t: &str| {
        let mut out = vec![b'S'];
        out.extend((t.len() as u32).to_le_bytes());
        out.extend(t.bytes());
        out
    };
    let many = |kind: u8, n: usize, bytes: Vec<u8>| {
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(&bytes, 6);
        let mut out = vec![kind];
        out.extend((n as u32).to_le_bytes());
        out.extend(1u32.to_le_bytes());
        out.extend((packed.len() as u32).to_le_bytes());
        out.extend(packed);
        out
    };
    let id = |v: i64| {
        let mut out = vec![b'L'];
        out.extend(v.to_le_bytes());
        out
    };
    let none = |_: usize| Vec::new();
    let spots: Vec<u8> = [
        0.0, 0.0, 0.0, 80.0, 0.0, 0.0, 80.0, 40.0, 0.0, 0.0, 40.0, 0.0,
    ]
    .iter()
    .flat_map(|v: &f64| v.to_le_bytes())
    .collect();
    let order: Vec<u8> = [0i32, 1, 2, -4]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let mut file = b"Kaydara FBX Binary  \0\x1a\0".to_vec();
    file.extend(version.to_le_bytes());
    let objects = node(
        file.len(),
        "Objects",
        &[],
        &|at| {
            let mut out = node(
                at,
                "Geometry",
                &[id(7), text("Leaf\0\x01Geometry"), text("Mesh")],
                &|at| {
                    let mut out = node(
                        at,
                        "Vertices",
                        &[many(b'd', 12, spots.clone())],
                        &none,
                        &length,
                        head,
                    );
                    let next = at + out.len();
                    out.extend(node(
                        next,
                        "PolygonVertexIndex",
                        &[many(b'i', 4, order.clone())],
                        &none,
                        &length,
                        head,
                    ));
                    out.extend(vec![0; head]);
                    out
                },
                &length,
                head,
            );
            let next = at + out.len();
            out.extend(node(
                next,
                "Model",
                &[id(8), text("Leaf\0\x01Model"), text("Mesh")],
                &none,
                &length,
                head,
            ));
            out.extend(vec![0; head]);
            out
        },
        &length,
        head,
    );
    file.extend(objects);
    let links = node(
        file.len(),
        "Connections",
        &[],
        &|at| {
            let mut out = node(at, "C", &[text("OO"), id(7), id(8)], &none, &length, head);
            out.extend(vec![0; head]);
            out
        },
        &length,
        head,
    );
    file.extend(links);
    file.extend(vec![0; head]);
    file
}

#[test]
fn a_binary_one_is_read_in_both_lengths() {
    for version in [7400, 7700] {
        let form = Form::read(&binary(version), "fbx").unwrap();
        let is = placed(form).0.size();
        assert!(
            (is[0] - 800.0).abs() < 1.0 && (is[2] - 400.0).abs() < 1.0,
            "{is:?}"
        );
    }
}

#[test]
fn a_broken_file_is_only_refused() {
    let whole: [(Vec<u8>, &str); 7] = [
        (chair(1.0).into_bytes(), "obj"),
        (TEXT.as_bytes().to_vec(), "fbx"),
        (binary(7400), "fbx"),
        (binary(7700), "fbx"),
        (block(r#"{"mesh": 0}"#, ""), "glb"),
        (on_bones(&[1.0, 0.0, 0.0, 0.0], 2), "glb"),
        (
            include_bytes!("../../../../assets/models/fan.glb").to_vec(),
            "glb",
        ),
    ];
    let kept = Form::read(chair(1.0).as_bytes(), "obj").unwrap().to_bytes();
    let mut dice = 7;
    let mut roll = |most: usize| {
        dice += 1;
        (crate::hand::hash(dice) * most as f64) as usize
    };
    for i in 0..9000 {
        let (data, kind) = &whole[i % whole.len()];
        let mut data = data.clone();
        for _ in 0..=roll(6) {
            let at = roll(data.len());
            match roll(4) {
                0 => data.truncate(at.max(1)),
                1 => data[at] = roll(256) as u8,
                2 => {
                    data.remove(at);
                }
                _ => data.insert(at, b"\0\xff{}-9,\""[roll(8)]),
            }
            if data.len() < 2 {
                break;
            }
        }
        // With its parts and how they move, as Ophanim's own are read.
        if let Ok((rig, _)) = glb::Rig::read(&data) {
            rig.at(0.4, &[]);
        }
        if let Ok(form) = Form::read(&data, kind) {
            let bytes = form.to_bytes();
            assert_eq!(Form::from_bytes(&bytes), Some(form));
        }
        let mut kept = kept.clone();
        let at = roll(kept.len());
        kept[at] = roll(256) as u8;
        if let Some(form) = Form::from_bytes(&kept) {
            let (model, _) = placed(form);
            let _ = Shape::Model(model).lines();
        }
    }
    for empty in ["", "v 1 2 3", "f 1 2 3", "f 1 1 1\nv 0 0 0"] {
        Form::read(empty.as_bytes(), "obj").unwrap_err();
        Form::read(empty.as_bytes(), "fbx").unwrap_err();
        Form::read(empty.as_bytes(), "glb").unwrap_err();
    }
}

#[test]
fn a_nearly_flat_wall_has_its_outline() {
    // Round, but so little that its ends are seen from their edge: 9 upright strips each way.
    let mut text = String::new();
    let ring: Vec<[f64; 2]> = (0..=8)
        .map(|i| f64::from(i) / 4.0 - 1.0)
        .map(|z| [1.0 + 0.01 * (1.0 - z * z), z])
        .collect();
    let round: Vec<[f64; 2]> = ring
        .iter()
        .map(|[x, z]| [-x, -z])
        .chain(ring.clone())
        .collect();
    for [x, z] in &round {
        text += &format!("v {x} 0 {z}\nv {x} 1 {z}\n");
    }
    let n = round.len();
    for i in 0..n {
        let (a, b) = (i * 2 + 1, (i + 1) % n * 2 + 1);
        text += &format!("f {a} {} {} {b}\n", a + 1, b + 1);
    }
    for i in [0, 1] {
        let around: Vec<String> = (0..n).map(|k| (k * 2 + 1 + i).to_string()).collect();
        text += &format!("f {}\n", around.join(" "));
    }
    let (model, _) = placed(Form::read(text.as_bytes(), "obj").unwrap());
    let lines = Shape::Model(model).lines();
    let around = Bounds::around(lines.iter().flatten().copied()).unwrap();
    for x in [around.min.x, around.max.x] {
        let there = lines.iter().flat_map(|l| l.windows(2));
        let long: f64 = there
            .filter(|w| w.iter().all(|p| (p.x - x).abs() < 1.0))
            .map(|w| w[0].dist(w[1]))
            .sum();
        assert!(long > around.height() * 0.99, "{lines:?}");
    }
}

/// A GLB file of this text and these bytes.
fn glb(text: &str, bytes: &[u8]) -> Vec<u8> {
    let mut file = b"glTF\x02\0\0\0\0\0\0\0".to_vec();
    for (name, inside) in [(b"JSON", text.as_bytes()), (b"BIN\0", bytes)] {
        file.extend((inside.len() as u32).to_le_bytes());
        file.extend(name);
        file.extend(inside);
    }
    let long = (file.len() as u32).to_le_bytes();
    file[8..12].copy_from_slice(&long);
    file
}

/// A block of a metre each way, on the floor, with these nodes.
fn block(nodes: &str, buffer: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    for i in 0..8 {
        for v in [i & 1, i >> 1 & 1, i >> 2] {
            bytes.extend((v as f32).to_le_bytes());
        }
    }
    let sides = [
        0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4,
        1, 5, 7, 1, 7, 3,
    ];
    bytes.extend(sides);
    let text = format!(
        r#"{{"asset": {{"version": "2.0"}}, "nodes": [{nodes}],
        "meshes": [{{"primitives": [{{"attributes": {{"POSITION": 0}}, "indices": 1}}]}}],
        "accessors": [
            {{"bufferView": 0, "componentType": 5126, "count": 8, "type": "VEC3"}},
            {{"bufferView": 1, "componentType": 5121, "count": 36, "type": "SCALAR"}}],
        "bufferViews": [
            {{"buffer": 0, "byteLength": 96}},
            {{"buffer": 0, "byteOffset": 96, "byteLength": 36}}],
        "buffers": [{{"byteLength": 132{buffer}}}]}}"#
    );
    glb(&text, &bytes)
}

#[test]
fn a_glb_is_read_with_its_parts_where_they_hang() {
    let (model, _) = placed(Form::read(&block(r#"{"mesh": 0}"#, ""), "glb").unwrap());
    assert!(is_near(model.size(), [1000.0; 3]), "{:?}", model.size());
    // Turned by a quarter about z, 2 up and twice as wide, and another on it 1 to the right:
    // up, once it's turned.
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let nodes = format!(
        r#"{{"mesh": 0, "children": [1], "translation": [0, 2, 0],
            "rotation": [0, 0, {half}, {half}], "scale": [1, 1, 2]}},
        {{"mesh": 0, "matrix": [1,0,0,0, 0,1,0,0, 0,0,1,0, 1,0,0,1]}}"#
    );
    let (model, _) = placed(Form::read(&block(&nodes, ""), "glb").unwrap());
    // Wide, deep and high.
    let is = model.size();
    assert!(is_near(is, [1000.0, 2000.0, 2000.0]), "{is:?}");
}

/// The same block on two bones, each a metre above the one it hangs on. It follows them so much
/// each, and its own node is far away and turned, which doesn't count. Of the bones its skin
/// has so many.
fn on_bones(weights: &[f32; 4], bones: usize) -> Vec<u8> {
    let nodes = r#"{"mesh": 0, "skin": 0, "translation": [9, 9, 9], "rotation": [1, 0, 0, 0]},
        {"children": [2], "translation": [0, 1, 0]}, {"translation": [0, 1, 0], "scale": [1, 3, 1]}"#;
    let block = block(nodes, "");
    let text = u32::from_le_bytes(block[12..16].try_into().unwrap()) as usize;
    let mut bytes = block[20 + text + 8..].to_vec();
    let text = std::str::from_utf8(&block[20..20 + text]).unwrap();
    for _ in 0..8 {
        bytes.extend([0, 1, 0, 0]);
    }
    for weight in [weights; 8].into_iter().flatten() {
        bytes.extend(weight.to_le_bytes());
    }
    // From a metre up, where both bones were.
    for _ in 0..2 {
        for i in 0..16 {
            let v: f32 = if i == 13 { -1.0 } else { f32::from(i % 5 == 0) };
            bytes.extend(v.to_le_bytes());
        }
    }
    let nodes: Vec<String> = (1..=bones).map(|n| n.to_string()).collect();
    let text = text
        .replace(
            r#""POSITION": 0"#,
            r#""POSITION": 0, "JOINTS_0": 2, "WEIGHTS_0": 3"#,
        )
        .replace(
            r#""accessors": ["#,
            &format!(
                r#""skins": [{{"joints": [{}], "inverseBindMatrices": 4}}], "accessors": ["#,
                nodes.join(",")
            ),
        )
        .replace(
            r#""count": 36, "type": "SCALAR"}"#,
            r#""count": 36, "type": "SCALAR"},
            {"bufferView": 2, "componentType": 5121, "count": 8, "type": "VEC4"},
            {"bufferView": 3, "componentType": 5126, "count": 8, "type": "VEC4"},
            {"bufferView": 4, "componentType": 5126, "count": 2, "type": "MAT4"}"#,
        )
        .replace(
            r#""byteLength": 36}"#,
            r#""byteLength": 36}, {"buffer": 0, "byteOffset": 132, "byteLength": 32},
            {"buffer": 0, "byteOffset": 164, "byteLength": 128},
            {"buffer": 0, "byteOffset": 292, "byteLength": 128}"#,
        );
    glb(&text, &bytes)
}

#[test]
fn what_is_on_bones_is_where_they_have_it() {
    // Wide, deep and high: on the first, on the other, which is three times as high, and between.
    for (weights, high) in [
        ([1.0, 0.0, 0.0, 0.0], 1000.0),
        ([0.0, 1.0, 0.0, 0.0], 3000.0),
        ([0.5, 0.5, 0.0, 0.0], 2000.0),
        // As much of each, but not one altogether, and none at all.
        ([2.0, 2.0, 0.0, 0.0], 2000.0),
        ([0.0; 4], 1000.0),
    ] {
        let (model, _) = placed(Form::read(&on_bones(&weights, 2), "glb").unwrap());
        let is = model.size();
        assert!(is_near(is, [1000.0, 1000.0, high]), "{weights:?}: {is:?}");
    }
    // One of its bones is missing, or isn't in the file.
    Form::read(&on_bones(&[0.0, 1.0, 0.0, 0.0], 1), "glb").unwrap_err();
    Form::read(&on_bones(&[1.0, 0.0, 0.0, 0.0], 3), "glb").unwrap_err();
    // Ophanim's own have none.
    glb::Rig::read(&on_bones(&[1.0, 0.0, 0.0, 0.0], 2)).unwrap_err();
}

#[test]
fn a_glb_that_needs_other_files_or_never_ends_is_refused() {
    let one = r#"{"mesh": 0}"#;
    Form::read(&block(one, ""), "glb").unwrap();
    for elsewhere in ["../../secret.bin", "https://example.com/a.bin", "data:,a"] {
        let buffer = format!(r#", "uri": "{elsewhere}""#);
        Form::read(&block(one, &buffer), "glb").unwrap_err();
    }
    // Nodes that hang on themselves, on each other, or on two others.
    for nodes in [
        r#"{"mesh": 0, "children": [0]}"#,
        r#"{"mesh": 0, "children": [1]}, {"mesh": 0, "children": [0]}"#,
        r#"{"children": [2]}, {"children": [2]}, {"mesh": 0}"#,
        r#"{"mesh": 0, "children": [7]}"#,
        r#"{"mesh": 7}"#,
    ] {
        Form::read(&block(nodes, ""), "glb").unwrap_err();
    }
    // A small file that says the same thing over and over.
    let many = vec![one; 100_000].join(",");
    let wrong = Form::read(&block(&many, ""), "glb").unwrap_err();
    assert_eq!(wrong, Wrong::TooLarge);
}

#[test]
fn one_of_ophanims_own_has_lines_where_it_isnt_smooth_and_its_sides_whole() {
    // Two squares that meet at 60°, of two triangles each, which all have corners of their own.
    let (far, up) = (0.5, 0.75_f64.sqrt());
    let first = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    let other = [
        [1.0, 0.0, 0.0],
        [1.0 + far, 0.0, up],
        [1.0 + far, 1.0, up],
        [1.0, 1.0, 0.0],
    ];
    let spots = [first, other]
        .concat()
        .iter()
        .map(|s| s.map(|v| v * 10.0))
        .collect::<Vec<_>>();
    let sides = || vec![vec![0, 1, 2], vec![0, 2, 3], vec![4, 5, 6], vec![4, 6, 7]];
    let lines = |faces: &[Spot]| {
        let form = Form::as_made(&spots, faces, sides());
        assert_eq!(form.sides().len(), 2);
        assert!(form.sides().iter().all(|s| s.corners.len() == 4));
        let sharp = form.sides().iter().map(|s| s.sharp.count_ones());
        sharp.sum::<u32>()
    };
    // Where they meet both have a line, or neither.
    let [flat, slope, half] = [[0.0, 0.0, 1.0], [-up, 0.0, far], [-far, 0.0, up]];
    assert_eq!(lines(&[[flat; 4], [slope; 4]].concat()), 8);
    let smooth = [flat, half, half, flat, half, slope, slope, half];
    assert_eq!(lines(&smooth), 6);
    // Of a file that doesn't say so it's told by the angle.
    assert_eq!(lines(&[]), 8);
}

#[test]
fn the_cat_is_a_skin_on_bones_that_stands_on_the_floor_and_looks_near() {
    let data = include_bytes!("../../../../assets/models/cat.glb");
    let cat = glb::Skinned::read(data).unwrap();
    let [skin] = cat.skins.as_slice() else {
        panic!("{} skins", cat.skins.len());
    };
    let at = |name: &str| cat.joints.iter().find(|(n, _)| n == name).unwrap().1;
    // Ahead is near, and so its left is to who looks' right.
    assert!(at("head")[2] > at("hips")[2]);
    for (leg, paw) in [("UpperArm", "Fingers"), ("UpperLeg", "Toes")] {
        assert!(at(&format!("left{leg}"))[0] > 0.0 && at(&format!("right{leg}"))[0] < 0.0);
        assert!(at(&format!("left{paw}"))[1] < 0.02);
    }
    for tail in 1..=9 {
        at(&format!("tail{tail}"));
    }
    let up = skin.spots.iter().map(|s| s[1]);
    let (low, high) = up.fold((f64::MAX, f64::MIN), |(l, h), y| (l.min(y), h.max(y)));
    assert!(
        low.abs() < 0.005 && (high - 0.464).abs() < 0.005,
        "{low} {high}"
    );
    for holds in &skin.holds {
        let all: f64 = holds.iter().map(|(_, much)| much).sum();
        assert!((all - 1.0).abs() < 1e-6);
    }
}
