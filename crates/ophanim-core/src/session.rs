//! What was on the canvas when Ophanim last ran, so that it's there again: kept in the data
//! folder, saved to a file of its own or not.

use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::drawing::Shape;
use crate::file::{self, Document, OpenError, write_atomic};
use crate::mesh::View as Side;
use crate::picture::{MAX_BYTES, PictureId};
use crate::view::Cameras;

/// The session file's name.
pub const FILE: &str = "session.json";
/// Beside it, a folder with its pictures: each is written once, not at every change.
const PICTURES: &str = "pictures";
/// The names of ones put aside, followed by a number: as a drawing, and as it was.
const ASIDE: &str = "recovered";
const UNREADABLE: &str = "session-unreadable";
/// Raise it when an older Ophanim would misread the file.
const SCHEMA_VERSION: u32 = 1;

/// A drawing being worked on.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    /// The file it was opened from or saved to.
    pub path: Option<PathBuf>,
    /// It has changes that aren't in that file.
    pub is_unsaved: bool,
    /// Which version was shown.
    pub shown: usize,
    pub document: Document,
    /// From where the room was looked at, and where each side was moved to.
    pub side: Side,
    pub cameras: Cameras,
}

#[derive(Serialize, Deserialize)]
struct Contents {
    schema_version: u32,
    path: Option<PathBuf>,
    is_unsaved: bool,
    shown: usize,
    /// A drawing file's text, without the pictures.
    drawing: String,
    #[serde(default)]
    side: Option<Side>,
    #[serde(default)]
    cameras: Cameras,
}

impl Session {
    /// The session kept at `path`; `None` if there's none yet.
    ///
    /// # Errors
    /// It couldn't be read, or isn't one this version understands.
    pub fn load(path: &Path) -> Result<Option<Self>, OpenError> {
        let text = match fs::read_to_string(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        let kept: Contents = serde_json::from_str(&text)?;
        if kept.schema_version > SCHEMA_VERSION {
            return Err(OpenError::Newer(kept.schema_version));
        }
        let mut document = file::read(&kept.drawing)?;
        let folder = path.with_file_name(PICTURES);
        for id in document.shown().collect::<std::collections::BTreeSet<_>>() {
            if let Some(data) = read_picture(&folder, id) {
                document.pictures.add(data.into());
            }
        }
        let shown: Vec<_> = document.shown().collect();
        document.pictures = document.pictures.only(shown);
        // One that's gone takes only itself along.
        let mut lost = 0;
        let is_there = |b: &file::Background| document.pictures.get(b.picture).is_some();
        if !document.background.is_none_or(|b| is_there(&b)) {
            document.background = None;
            lost += 1;
        }
        let unread = document.link();
        for (drawing, unread) in document.versions.iter_mut().zip(unread) {
            lost += unread.len();
            drawing.remove_only(&unread);
            let gone: Vec<_> = drawing
                .objects()
                .iter()
                .filter(|o| {
                    matches!(o.shape, Shape::Picture { picture, .. }
                        if document.pictures.get(picture).is_none())
                })
                .map(|o| o.id)
                .collect();
            lost += gone.len();
            drawing.remove_only(&gone);
        }
        Ok(Some(Self {
            path: kept.path,
            // Without them it isn't what's in the file.
            is_unsaved: kept.is_unsaved || lost > 0,
            shown: kept.shown,
            side: kept.side.unwrap_or(Side::of(document.plan)),
            cameras: kept.cameras,
            document,
        }))
    }

    /// Keeps it at `path`. A crash part-way leaves the one that was there.
    ///
    /// # Errors
    /// The file can't be written.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let folder = path.with_file_name(PICTURES);
        fs::create_dir_all(&folder)?;
        // The pictures first, so that what the session names is there.
        for (id, data) in self.document.pictures.iter() {
            let file = folder.join(id.to_string());
            if fs::metadata(&file).map_or(0, |m| m.len()) != data.len() as u64 {
                write_atomic(&file, data)?;
            }
        }
        let kept = Contents {
            schema_version: SCHEMA_VERSION,
            path: self.path.clone(),
            is_unsaved: self.is_unsaved,
            shown: self.shown,
            drawing: file::to_json(&Document {
                versions: self.document.versions.clone(),
                pictures: self.document.pictures.without_data(),
                plan: self.document.plan,
                shader: self.document.shader,
                hand: self.document.hand,
                background: self.document.background,
            })?,
            side: Some(self.side),
            cameras: self.cameras.clone(),
        };
        write_atomic(path, &serde_json::to_vec(&kept)?)?;
        self.tidy(&folder);
        Ok(())
    }

    /// Deletes the pictures it doesn't show. Any left behind go next time.
    fn tidy(&self, folder: &Path) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().into_string().unwrap_or_default();
            let id = PictureId::try_from(name);
            if id.is_ok_and(|id| self.document.pictures.get(id).is_none()) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// A picture as it was kept: `None` if it's gone or has changed.
fn read_picture(folder: &Path, id: PictureId) -> Option<Vec<u8>> {
    let data = file::read_at_most(&folder.join(id.to_string()), MAX_BYTES as u64).ok()?;
    (PictureId::of(&data) == id).then_some(data)
}

/// Moves a session that isn't to be used out of the way, so that it isn't written over: to a
/// drawing file if it can be read. Gives the file, or `None` if there was nothing in it.
///
/// # Errors
/// It can't be moved.
pub fn put_aside(path: &Path) -> io::Result<Option<PathBuf>> {
    let free = |stem: &str, extension: &str| {
        (1..)
            .map(|n| path.with_file_name(format!("{stem}-{n}.{extension}")))
            .find(|p| !p.exists())
            .ok_or_else(|| io::Error::other("no name is free"))
    };
    match Session::load(path) {
        Ok(None) => return Ok(None),
        Ok(Some(session)) => {
            let mut versions = session.document.versions.iter();
            let is_empty = versions.all(|d| d.objects().is_empty());
            if is_empty && session.document.background.is_none() {
                fs::remove_file(path)?;
                return Ok(None);
            }
            let aside = free(ASIDE, file::EXTENSION)?;
            if file::save(&session.document, &aside).is_ok() {
                fs::remove_file(path)?;
                return Ok(Some(aside));
            }
            // Too large for one file, say: as it is, then.
        }
        Err(_) => {}
    }
    let aside = free(UNREADABLE, "json")?;
    fs::rename(path, &aside)?;
    // Its pictures too, or keeping the next session would delete them.
    let pictures = path.with_file_name(PICTURES);
    if pictures.is_dir() {
        fs::rename(pictures, aside.with_extension(PICTURES))?;
    }
    Ok(Some(aside))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;
    use crate::geom::{Bounds, pt};

    #[test]
    fn a_session_comes_back_as_it_was() {
        let folder = std::env::temp_dir().join(format!("ophanim-session-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join(FILE);
        assert_eq!(Session::load(&path).unwrap(), None);
        let mut board = Board::default();
        board.add_version();
        let at = Bounds::of(pt(0.0, 0.0), pt(900.0, -2100.0));
        board.add_picture(b"<svg/>".as_slice().into(), at, false);
        board.add_picture(b"other".as_slice().into(), at, false);
        let session = Session {
            path: Some("room.ophanim".into()),
            is_unsaved: false,
            shown: 1,
            document: board.document(),
            side: Side::Left,
            cameras: Cameras::default(),
        };
        session.save(&path).unwrap();
        assert_eq!(Session::load(&path).unwrap(), Some(session.clone()));

        for is_unsaved in [true, false] {
            // A version that isn't there shows the last.
            let board = Board::restored(session.document.clone(), 7, is_unsaved);
            assert_eq!(board.is_unsaved(), is_unsaved);
            assert_eq!(board.shown(), (1, 2));
            assert_eq!(board.document(), session.document);
        }

        // A picture that's gone, or not what it was, leaves the rest.
        let picture = |data| folder.join(PICTURES).join(PictureId::of(data).to_string());
        fs::write(picture(b"other"), b"oops!").unwrap();
        let less = Session::load(&path).unwrap().unwrap();
        assert!(less.is_unsaved);
        assert_eq!(less.document.versions[1].objects().len(), 1);
        less.save(&path).unwrap();
        assert!(picture(b"<svg/>").is_file());
        assert!(!picture(b"other").exists(), "no longer shown");

        fs::write(&path, "{").unwrap();
        Session::load(&path).unwrap_err();
        let aside = put_aside(&path).unwrap().unwrap();
        assert_eq!(fs::read_to_string(&aside).unwrap(), "{");
        assert!(aside.with_extension(PICTURES).is_dir());
        assert_eq!(Session::load(&path).unwrap(), None);

        // One that can be read becomes a drawing, and an empty one doesn't replace it.
        session.save(&path).unwrap();
        let aside = put_aside(&path).unwrap().unwrap();
        assert_eq!(file::open(&aside).unwrap(), session.document);
        let empty = Session {
            document: Board::default().document(),
            ..session.clone()
        };
        empty.save(&path).unwrap();
        assert_eq!(put_aside(&path).unwrap(), None);
        assert!(!path.exists() && aside.is_file());
        session.save(&path).unwrap();
        assert_ne!(put_aside(&path).unwrap(), Some(aside));
        let _ = fs::remove_dir_all(folder);
    }
}
