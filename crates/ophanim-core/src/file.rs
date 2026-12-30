//! Drawing files: JSON, `.ophanim`, in millimetres.

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::board::MAX_VERSIONS;
use crate::drawing::{Drawing, Object, ObjectId, Shape};
use crate::hand::Hand;
use crate::picture::{PictureId, Pictures, Videos};
use crate::solid::Shader;

/// The file format's version. Raise it when an older Ophanim would misread the file.
///
/// 1 had one drawing's `objects`; 2 has several `versions`; 3 adds ellipses
/// and polygons; 4 adds dashed and dotted lines; 5 adds turned shapes
/// and pictures; 6 adds figures, texts, screens, measurements, what objects do, lines by
/// hand, plans, backgrounds and paint; 7 adds models, which stand in the room; 8 adds notes;
/// 9 adds boxes and cylinders made of flat shapes, and arrowheads.
const SCHEMA_VERSION: u32 = 9;

/// The file name extension, without the dot.
pub const EXTENSION: &str = "ophanim";

/// Why a drawing couldn't be opened.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("reading the file: {0}")]
    Read(#[from] io::Error),
    #[error("not a drawing: {0}")]
    Format(#[from] serde_json::Error),
    #[error("made by a newer version (format {0})")]
    Newer(u32),
    #[error("no versions, a repeated id or impossible numbers")]
    Invalid,
}

#[derive(Deserialize)]
struct Header {
    schema_version: u32,
}

#[derive(Serialize, Deserialize)]
struct Contents<T> {
    schema_version: u32,
    versions: Vec<Objects<T>>,
    #[serde(default)]
    pictures: Pictures,
    /// The files of the videos some of them stand for.
    #[serde(default, skip_serializing_if = "Videos::is_empty")]
    videos: Videos,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    plan: bool,
    #[serde(default, skip_serializing_if = "Shader::is_line")]
    shader: Shader,
    #[serde(default, skip_serializing_if = "Hand::is_clean")]
    hand: Hand,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    background: Option<Background>,
}

/// How a background fills the projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    /// All of it shows, with black around it.
    Fit,
    /// It fills the projection, and the rest is cut off evenly.
    #[default]
    Cover,
    /// It fills the projection exactly, out of proportion if need be.
    Stretch,
    /// It repeats from the middle, at a real size.
    Tile,
}

impl Fit {
    /// The next one round.
    pub fn next(self) -> Self {
        match self {
            Self::Fit => Self::Cover,
            Self::Cover => Self::Stretch,
            Self::Stretch => Self::Tile,
            Self::Tile => Self::Fit,
        }
    }
}

/// A picture behind the whole drawing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Background {
    pub picture: PictureId,
    #[serde(default)]
    pub inverted: bool,
    #[serde(default)]
    pub fit: Fit,
    /// From faint to full: 0 to 1.
    pub brightness: f64,
    /// How wide one tile is, millimetres.
    pub tile_mm: f64,
}

/// Tiles this wide make sense, millimetres: smaller ones would be thousands.
pub const TILES: std::ops::RangeInclusive<f64> = 10.0..=100_000.0;

impl Background {
    fn is_valid(&self) -> bool {
        (0.0..=1.0).contains(&self.brightness) && TILES.contains(&self.tile_mm)
    }
}

/// The largest file opened: a few of the largest pictures.
const MAX_FILE: u64 = 1 << 30;

/// A drawing's versions, with the pictures they show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    pub versions: Vec<Drawing>,
    pub pictures: Pictures,
    /// Seen from above, as on a floor, rather than from the front.
    pub plan: bool,
    pub shader: Shader,
    pub hand: Hand,
    pub background: Option<Background>,
}

impl Document {
    /// Every picture it shows. One shown twice is there twice.
    pub fn shown(&self) -> impl Iterator<Item = PictureId> {
        let behind = self.background.map(|b| b.picture);
        self.versions
            .iter()
            .flat_map(Drawing::pictures)
            .chain(behind)
    }

    /// Gives what was read from 3D files what their bytes say. Gives the objects of each
    /// version it can't.
    pub(crate) fn link(&mut self) -> Vec<Vec<ObjectId>> {
        let mut known = std::collections::HashMap::new();
        let versions = self.versions.iter_mut();
        versions
            .map(|v| v.link(&self.pictures, &mut known))
            .collect()
    }
}

#[derive(Serialize, Deserialize)]
struct Objects<T> {
    objects: Vec<T>,
}

/// A drawing as a file's text.
///
/// # Errors
/// If it can't be written as JSON.
pub fn to_json(document: &Document) -> serde_json::Result<String> {
    serde_json::to_string(&Contents {
        schema_version: SCHEMA_VERSION,
        pictures: document.pictures.clone(),
        videos: document.pictures.videos().clone(),
        plan: document.plan,
        shader: document.shader,
        hand: document.hand,
        background: document.background,
        versions: document
            .versions
            .iter()
            .map(|d| Objects {
                objects: d.objects().iter().map(|o| &**o).collect(),
            })
            .collect(),
    })
}

/// Reads a file's text: the drawing, with at least one version.
///
/// # Errors
/// If it isn't a drawing this version understands.
pub fn from_json(text: &str) -> Result<Document, OpenError> {
    let mut document = read(text)?;
    let is_whole = document
        .shown()
        .all(|id| document.pictures.get(id).is_some());
    if !is_whole || document.link().iter().any(|lost| !lost.is_empty()) {
        return Err(OpenError::Invalid);
    }
    Ok(document)
}

/// As [`from_json`], but pictures may be missing.
pub(crate) fn read(text: &str) -> Result<Document, OpenError> {
    // The version first: a newer file's objects may not parse, and that's the better reason.
    let Header { schema_version } = serde_json::from_str(text)?;
    if schema_version > SCHEMA_VERSION {
        return Err(OpenError::Newer(schema_version));
    }
    let contents = if schema_version == 1 {
        Contents {
            schema_version,
            versions: vec![serde_json::from_str::<Objects<Object>>(text)?],
            pictures: Pictures::default(),
            videos: Videos::default(),
            plan: false,
            shader: Shader::Line,
            hand: Hand::Clean,
            background: None,
        }
    } else {
        serde_json::from_str::<Contents<Object>>(text)?
    };
    let versions = contents.versions;
    if !contents.background.is_none_or(|b| b.is_valid()) {
        return Err(OpenError::Invalid);
    }
    if versions.is_empty() || versions.len() > MAX_VERSIONS {
        return Err(OpenError::Invalid);
    }
    let versions = versions
        .into_iter()
        .map(|mut v| {
            for object in &mut v.objects {
                if let Shape::Model(model) = &mut object.shape {
                    model.without_gone();
                }
            }
            v
        })
        .map(|v| Drawing::from_objects(v.objects).ok_or(OpenError::Invalid))
        .collect::<Result<_, _>>()?;
    let mut pictures = contents.pictures;
    for (still, path) in &contents.videos {
        pictures.add_video(*still, path);
    }
    Ok(Document {
        versions,
        pictures,
        plan: contents.plan,
        shader: contents.shader,
        hand: if contents.hand.is_clean() {
            old_hand(text)
        } else {
            contents.hand
        },
        background: contents.background,
    })
}

/// Whose hand drew most of a drawing from when each object had its own, up to 0.4.0-beta.
fn old_hand(text: &str) -> Hand {
    #[derive(Deserialize)]
    struct Style {
        #[serde(default)]
        hand: Hand,
    }
    #[derive(Deserialize)]
    struct Styled {
        style: Style,
    }
    #[derive(Deserialize)]
    struct Old {
        versions: Vec<Objects<Styled>>,
    }
    // Later ones have none there, and needn't be read twice.
    if !text.contains("\"hand\"") {
        return Hand::Clean;
    }
    let Ok(old) = serde_json::from_str::<Old>(text) else {
        return Hand::Clean;
    };
    let objects = || old.versions.iter().flat_map(|v| &v.objects);
    let count = |hand| objects().filter(|o| o.style.hand == hand).count();
    let hands = [Hand::Wobbly, Hand::Jittery, Hand::Clean];
    hands
        .into_iter()
        .max_by_key(|h| count(*h))
        .unwrap_or_default()
}

/// Saves a drawing. A crash part-way leaves the file that was there.
///
/// # Errors
/// If the file can't be written, or is larger than one that's opened.
pub fn save(document: &Document, path: &Path) -> io::Result<()> {
    let text = to_json(document)?;
    if text.len() as u64 > MAX_FILE {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    write_atomic(path, text.as_bytes())
}

/// Opens a drawing.
///
/// # Errors
/// If the file can't be read or isn't a drawing.
pub fn open(path: &Path) -> Result<Document, OpenError> {
    let text = String::from_utf8(read_at_most(path, MAX_FILE)?);
    from_json(&text.map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?)
}

/// What's in a file that has no more than `most` bytes. One that grows meanwhile, or doesn't
/// tell its size, is read no further than that either.
///
/// # Errors
/// If the file can't be read or is larger.
pub fn read_at_most(path: &Path, most: u64) -> io::Result<Vec<u8>> {
    let too_large = || io::Error::from(io::ErrorKind::FileTooLarge);
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > most {
        return Err(too_large());
    }
    let mut data = Vec::new();
    file.take(most.saturating_add(1)).read_to_end(&mut data)?;
    if data.len() as u64 > most {
        return Err(too_large());
    }
    Ok(data)
}

/// Writes through a temporary file and a rename, so a crash never leaves half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let written = fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()
    });
    // `rename` replaces an existing file on Windows too.
    written
        .and_then(|()| fs::rename(&tmp, path))
        .inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dash::Dash;
    use crate::drawing::{Rgb, Style};
    use crate::geom::pt;
    use crate::symbol::Symbol;

    fn document(versions: Vec<Drawing>) -> Document {
        let mut pictures = Pictures::default();
        pictures.add(PICTURE.into());
        Document {
            versions,
            pictures,
            plan: true,
            shader: Shader::Clay,
            hand: Hand::Wobbly,
            background: None,
        }
    }

    const PICTURE: &[u8] = b"<svg/>";

    fn sample() -> Drawing {
        let mut d = Drawing::default();
        let style = Style {
            color: Rgb([1, 2, 3]),
            width: 0.1,
            dash: Dash::Dotted,
            heads: crate::heads::Heads::None,
        };
        let (a, b) = (pt(0.1, -7.25), pt(1.0 / 3.0, 11_130.0));
        d.add(
            style,
            Shape::Stroke {
                points: vec![a, b, a],
            },
        );
        d.add(style, Shape::Line { a, b });
        d.add(style, Shape::Rect { a, b, turn: 0.0 });
        d.add(style, Shape::Ellipse { a, b, turn: 0.0 });
        d.add(
            style,
            Shape::Polygon {
                points: vec![a, b, pt(3.0, 4.0)],
            },
        );
        d.add(
            style,
            Shape::Symbol {
                symbol: Symbol::Person,
                a,
                b,
                turn: 15.0,
                mirrored: true,
            },
        );
        d.add(
            style,
            Shape::Picture {
                picture: PictureId::of(PICTURE),
                a,
                b,
                turn: 0.0,
                mirrored: false,
                inverted: true,
            },
        );
        d
    }

    #[test]
    fn lines_drawn_by_hand_in_an_earlier_version_stay_so() {
        let old = |hands: [&str; 3]| {
            let object = |(id, hand): (usize, &str)| {
                format!(
                    r#"{{"id":{id},"style":{{"color":[9,9,9],"width":5.0{hand}}},"shape":{{"line":{{"a":[0.0,0.0],"b":[5.0,0.0]}}}}}}"#
                )
            };
            let all: Vec<_> = hands.into_iter().enumerate().map(object).collect();
            let text = format!(
                r#"{{"schema_version":2,"versions":[{{"objects":[{}]}}]}}"#,
                all.join(",")
            );
            read(&text).unwrap().hand
        };
        let jittery = r#","hand":"jittery""#;
        assert_eq!(old([jittery, "", jittery]), Hand::Jittery);
        assert_eq!(old([jittery, "", ""]), Hand::Clean);
        assert_eq!(old(["", "", ""]), Hand::Clean);
    }

    #[test]
    fn a_saved_drawing_opens_the_same() {
        let dir = std::env::temp_dir().join(format!("ophanim-file-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.ophanim");
        // Twice: the second save replaces a file.
        save(&document(vec![Drawing::default()]), &path).unwrap();
        let saved = document(vec![sample(), Drawing::default(), sample()]);
        save(&saved, &path).unwrap();
        assert_eq!(open(&path).unwrap(), saved);
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            1,
            "temporary file left"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_more_is_read_than_is_allowed() {
        let path = std::env::temp_dir().join(format!("ophanim-most-{}", std::process::id()));
        fs::write(&path, b"12345").unwrap();
        assert_eq!(read_at_most(&path, 5).unwrap(), b"12345");
        let is_refused = |path: &Path, most: u64| {
            read_at_most(path, most).is_err_and(|e| e.kind() == io::ErrorKind::FileTooLarge)
        };
        assert!(is_refused(&path, 4));
        fs::remove_file(&path).unwrap();
        // It says that it has nothing, and never ends.
        #[cfg(unix)]
        assert!(is_refused(Path::new("/dev/zero"), 1000));
    }

    #[test]
    fn a_number_is_read_to_its_last_digit() {
        let mut drawing = Drawing::default();
        let style = sample().objects()[0].style;
        // Nearly 0, as a cosine is, and one with as many digits as there are.
        for x in [3.673_940_397_442_059e-14, 1_843.919_188_967_514_9] {
            let (a, b) = (pt(0.0, 0.0), pt(x, -600.0));
            drawing.add(style, Shape::Line { a, b });
        }
        let saved = document(vec![drawing]);
        assert_eq!(from_json(&to_json(&saved).unwrap()).unwrap(), saved);
    }

    #[test]
    fn refuses_what_it_would_misread() {
        let newer = r#"{"schema_version": 99, "objects": [{"hologram": 1}]}"#;
        assert!(matches!(from_json(newer), Err(OpenError::Newer(99))));
        assert!(matches!(from_json("{}"), Err(OpenError::Format(_))));
        let text = to_json(&document(vec![sample()])).unwrap();
        let gone = Document {
            pictures: Pictures::default(),
            ..document(vec![sample()])
        };
        let gone = to_json(&gone).unwrap();
        assert!(matches!(from_json(&gone), Err(OpenError::Invalid)));
        let repeated = text.replace("\"id\":1", "\"id\":0");
        assert!(matches!(from_json(&repeated), Err(OpenError::Invalid)));
        let no_points = r#"{"schema_version":1,"objects":[{"id":0,"style":{"color":[0,0,0],"width":1.0},"shape":{"stroke":{"points":[]}}}]}"#;
        assert!(matches!(from_json(no_points), Err(OpenError::Invalid)));
        let none = r#"{"schema_version":2,"versions":[]}"#;
        assert!(matches!(from_json(none), Err(OpenError::Invalid)));
    }

    #[test]
    fn opens_the_first_format() {
        let old = r#"{"schema_version":1,"objects":[{"id":0,"style":{"color":[255,255,255],"width":10.0},"shape":{"line":{"a":[0.0,0.0],"b":[5.0,0.0]}}}]}"#;
        let versions = from_json(old).unwrap().versions;
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].objects().len(), 1);
    }

    #[test]
    fn a_background_is_checked_and_needs_its_picture() {
        let mut document = Document {
            versions: vec![Drawing::default()],
            ..Document::default()
        };
        let mut background = Background {
            picture: document.pictures.add(b"p".as_slice().into()),
            inverted: false,
            fit: Fit::Tile,
            brightness: 0.4,
            tile_mm: 600.0,
        };
        document.background = Some(background);
        let text = to_json(&document).unwrap();
        assert_eq!(from_json(&text).unwrap(), document);
        document.pictures = Pictures::default();
        from_json(&to_json(&document).unwrap()).unwrap_err();
        document.pictures.add(b"p".as_slice().into());
        background.tile_mm = 0.0;
        document.background = Some(background);
        from_json(&to_json(&document).unwrap()).unwrap_err();
    }

    #[test]
    fn notes_are_saved_with_what_they_are_on() {
        let mut d = sample();
        let host = d.objects()[1].id;
        let note = |on| Shape::Note {
            text: "a\n\"b\"".to_owned(),
            at: pt(0.1, 0.2),
            on,
            side: crate::notes::Side(500.0),
        };
        let style = d.objects()[0].style;
        d.add(style, note(Some(host)));
        d.add(style, note(None));
        let text = to_json(&document(vec![d.clone()])).unwrap();
        assert!(!text.contains("side"));
        assert_eq!(from_json(&text).unwrap().versions[0], d);
        // What's gone from a file is nothing to be on.
        let lost = text.replace(&format!("\"on\":{}", host.0), "\"on\":4000");
        assert_ne!(lost, text);
        let opened = from_json(&lost).unwrap();
        let notes = crate::notes::all(&opened.versions[0]);
        assert_eq!((notes.len(), notes[0].on), (2, None));
    }

    #[test]
    fn a_3d_text_is_saved_as_what_it_says() {
        let mut d = sample();
        let style = d.objects()[0].style;
        let made =
            crate::model::Model::of_text("Κουζίνα", crate::mesh::View::Front, pt(0.0, 0.0), 300.0)
                .unwrap();
        let id = d.add(style, Shape::Model(made.clone()));
        let text = to_json(&document(vec![d])).unwrap();
        assert!(text.contains("\"text\":\"Κουζίνα\"") && !text.contains("spots"));
        let opened = from_json(&text).unwrap().versions.remove(0);
        let shape = &opened.get(id).unwrap().shape;
        let (is, was) = (shape.lines().concat(), Shape::Model(made).lines().concat());
        assert_eq!(is.len(), was.len());
        assert!(is.iter().zip(was).all(|(a, b)| a.dist(b) < 1e-6));
        // One that says nothing or no end of things isn't a text.
        for wrong in [String::new(), " ".to_owned(), "a".repeat(101)] {
            let text = text.replace("Κουζίνα", &wrong);
            let opened = from_json(&text);
            assert!(opened.is_err() || opened.unwrap().versions[0].get(id).is_none());
        }
    }
}
