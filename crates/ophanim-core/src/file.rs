//! Drawing files: JSON, `.ophanim`, in millimetres.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::board::MAX_VERSIONS;
use crate::drawing::{Drawing, Object};
use crate::picture::Pictures;

/// The file format's version. Raise it when an older Ophanim would misread the file.
///
/// 1 had one drawing's `objects`; 2 has several `versions`; 3 adds ellipses
/// and polygons; 4 adds dashed and dotted lines; 5 adds turned shapes
/// and pictures.
const SCHEMA_VERSION: u32 = 5;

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
}

/// The largest file opened: a few of the largest pictures.
const MAX_FILE: u64 = 1 << 30;

/// A drawing's versions, with the pictures they show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    pub versions: Vec<Drawing>,
    pub pictures: Pictures,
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
    let document = read(text)?;
    let is_there = |id| document.pictures.get(id).is_some();
    let mut shown = document.versions.iter().flat_map(Drawing::pictures);
    let is_whole = shown.all(is_there);
    drop(shown);
    if !is_whole {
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
    let (versions, pictures) = if schema_version == 1 {
        let only = serde_json::from_str::<Objects<Object>>(text)?;
        (vec![only], Pictures::default())
    } else {
        let contents = serde_json::from_str::<Contents<Object>>(text)?;
        (contents.versions, contents.pictures)
    };
    if versions.is_empty() || versions.len() > MAX_VERSIONS {
        return Err(OpenError::Invalid);
    }
    let versions = versions
        .into_iter()
        .map(|v| Drawing::from_objects(v.objects).ok_or(OpenError::Invalid))
        .collect::<Result<_, _>>()?;
    Ok(Document { versions, pictures })
}

/// Saves a drawing. A crash part-way leaves the file that was there.
///
/// # Errors
/// If the file can't be written.
pub fn save(document: &Document, path: &Path) -> io::Result<()> {
    write_atomic(path, to_json(document)?.as_bytes())
}

/// Opens a drawing.
///
/// # Errors
/// If the file can't be read or isn't a drawing.
pub fn open(path: &Path) -> Result<Document, OpenError> {
    if fs::metadata(path)?.len() > MAX_FILE {
        return Err(OpenError::Invalid);
    }
    from_json(&fs::read_to_string(path)?)
}

/// Writes through a temporary file and a rename, so a crash never leaves half a file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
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
    use crate::drawing::{Rgb, Shape, Style};
    use crate::geom::pt;
    use crate::picture::PictureId;
    use crate::symbol::Symbol;

    fn document(versions: Vec<Drawing>) -> Document {
        let mut pictures = Pictures::default();
        pictures.add(PICTURE.into());
        Document { versions, pictures }
    }

    const PICTURE: &[u8] = b"<svg/>";

    fn sample() -> Drawing {
        let mut d = Drawing::default();
        let style = Style {
            color: Rgb([1, 2, 3]),
            width: 0.1,
            dash: Dash::DashDot,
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
}
