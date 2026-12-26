//! Pictures placed in a drawing: the files' own bytes, each kept once however often it's
//! shown, by their SHA-256.

use std::collections::BTreeMap;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use serde::{Deserialize, Serialize};
use sha2::Digest as _;

/// The most a picture's bytes may be: larger ones are made smaller before they're placed.
pub const MAX_BYTES: usize = 64 << 20;

/// Names a picture by the SHA-256 of its bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct PictureId([u8; 32]);

impl PictureId {
    pub fn of(data: &[u8]) -> Self {
        Self(sha2::Sha256::digest(data).into())
    }
}

impl std::fmt::Display for PictureId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl std::fmt::Debug for PictureId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PictureId({self})")
    }
}

impl From<PictureId> for String {
    fn from(id: PictureId) -> Self {
        id.to_string()
    }
}

impl TryFrom<String> for PictureId {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        const WRONG: &str = "not a SHA-256";
        let text = text.as_bytes();
        let digits = |b: &u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        if text.len() != 64 || !text.iter().all(digits) {
            return Err(WRONG);
        }
        let mut id = [0; 32];
        for (byte, pair) in id.iter_mut().zip(text.chunks_exact(2)) {
            let value = |c: u8| {
                if c.is_ascii_digit() {
                    c - b'0'
                } else {
                    c - b'a' + 10
                }
            };
            *byte = value(pair[0]) << 4 | value(pair[1]);
        }
        Ok(Self(id))
    }
}

/// The pictures a drawing shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pictures {
    data: BTreeMap<PictureId, Arc<[u8]>>,
    /// The files of videos, by the still that stands for each: too large to be kept here.
    videos: Videos,
}

/// The videos' files, by their stills.
pub type Videos = BTreeMap<PictureId, String>;

/// The kinds of video files.
pub const VIDEOS: [&str; 3] = ["mp4", "m4v", "mov"];

/// Whether `path` is a video on this PC. A drawing may come from anyone: what it names is never
/// looked for on another computer, which would tell that one who's asking.
pub fn is_video(path: &str) -> bool {
    let kind = path
        .rsplit_once('.')
        .map(|(_, kind)| kind.to_ascii_lowercase());
    let bytes = path.as_bytes();
    let is_local = if cfg!(windows) {
        bytes.first().is_some_and(u8::is_ascii_alphabetic)
            && bytes.get(1) == Some(&b':')
            && matches!(bytes.get(2), Some(b'\\' | b'/'))
            && !path[2..].contains(':')
    } else {
        path.starts_with('/') && !path.starts_with("//")
    };
    let is_sound = path.len() < 1000 && !path.contains(|c: char| c.is_control());
    is_local && is_sound && kind.is_some_and(|k| VIDEOS.contains(&k.as_str()))
}

impl Pictures {
    pub fn add(&mut self, data: Arc<[u8]>) -> PictureId {
        let id = PictureId::of(&data);
        self.data.entry(id).or_insert(data);
        id
    }

    /// Says that a picture stands for the video in this file.
    pub fn add_video(&mut self, id: PictureId, path: &str) {
        if is_video(path) {
            self.videos.insert(id, path.to_owned());
        }
    }

    /// The file of the video that a picture stands for.
    pub fn video(&self, id: PictureId) -> Option<&str> {
        self.videos.get(&id).map(String::as_str)
    }

    pub fn videos(&self) -> &Videos {
        &self.videos
    }

    /// Takes all of `other` too.
    pub fn join(&mut self, other: &Self) {
        for (id, data) in other.iter() {
            self.data.entry(id).or_insert_with(|| Arc::clone(data));
        }
        for (id, path) in &other.videos {
            self.add_video(*id, path);
        }
    }

    /// Only what's to be known of the videos, for where the pictures are kept elsewhere.
    pub(crate) fn without_data(&self) -> Self {
        Self {
            data: BTreeMap::new(),
            videos: self.videos.clone(),
        }
    }

    pub fn get(&self, id: PictureId) -> Option<&Arc<[u8]>> {
        self.data.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (PictureId, &Arc<[u8]>)> {
        self.data.iter().map(|(id, data)| (*id, data))
    }

    /// Only the ones with these names.
    pub fn only(&self, ids: impl IntoIterator<Item = PictureId>) -> Self {
        let ids = ids.into_iter();
        let data: BTreeMap<_, _> = ids
            .filter_map(|id| Some((id, Arc::clone(self.get(id)?))))
            .collect();
        let videos = self.videos.iter().filter(|(id, _)| data.contains_key(id));
        let videos = videos.map(|(id, path)| (*id, path.clone())).collect();
        Self { data, videos }
    }
}

/// In a file: each as base64, by name.
impl Serialize for Pictures {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.data.iter().map(|(id, data)| (id, B64.encode(data))))
    }
}

/// Named by what they are, whatever the file calls them.
impl<'de> Deserialize<'de> for Pictures {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        let texts = BTreeMap::<String, String>::deserialize(deserializer)?;
        let mut pictures = Self::default();
        for text in texts.into_values() {
            let data = B64.decode(text).map_err(D::Error::custom)?;
            if data.len() > MAX_BYTES {
                return Err(D::Error::custom("a picture is too large"));
            }
            pictures.add(data.into());
        }
        Ok(pictures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_reads_back_and_nothing_else_does() {
        let id = PictureId::of(b"abc");
        let text = String::from(id);
        assert!(text.starts_with("ba7816bf"));
        assert_eq!(PictureId::try_from(text.clone()), Ok(id));
        for bad in ["", "../../x", &text[1..], &text.to_uppercase()] {
            PictureId::try_from(bad.to_owned()).unwrap_err();
        }
    }

    #[test]
    fn a_video_is_a_file_on_this_pc() {
        let here = if cfg!(windows) { "C:\\" } else { "/" };
        assert!(is_video(&format!("{here}films/a b.MP4")));
        for bad in [
            "film.mp4",
            "//pc/film.mp4",
            r"\\pc\film.mp4",
            "",
            "http://a/b.mp4",
        ] {
            assert!(!is_video(bad), "{bad}");
        }
        assert!(!is_video(&format!("{here}film.exe")));
        let mut pictures = Pictures::default();
        let id = pictures.add(b"still".as_slice().into());
        pictures.add_video(id, &format!("{here}film.mp4"));
        let mut others = Pictures::default();
        others.join(&pictures);
        assert_eq!(others, pictures);
        assert!(others.only([id]).video(id).is_some());
        assert!(others.only([]).videos().is_empty());
    }

    #[test]
    fn pictures_are_kept_once_and_read_back() {
        let mut pictures = Pictures::default();
        let a = pictures.add(b"one".as_slice().into());
        assert_eq!(pictures.add(b"one".as_slice().into()), a);
        let b = pictures.add(b"two".as_slice().into());
        let json = serde_json::to_string(&pictures).unwrap();
        assert_eq!(serde_json::from_str::<Pictures>(&json).unwrap(), pictures);
        assert_eq!(pictures.only([b, b]).iter().count(), 1);
    }
}
