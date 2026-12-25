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
pub struct Pictures(BTreeMap<PictureId, Arc<[u8]>>);

impl Pictures {
    pub fn add(&mut self, data: Arc<[u8]>) -> PictureId {
        let id = PictureId::of(&data);
        self.0.entry(id).or_insert(data);
        id
    }

    pub fn get(&self, id: PictureId) -> Option<&Arc<[u8]>> {
        self.0.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (PictureId, &Arc<[u8]>)> {
        self.0.iter().map(|(id, data)| (*id, data))
    }

    /// Only the ones with these names.
    pub fn only(&self, ids: impl IntoIterator<Item = PictureId>) -> Self {
        Self(
            ids.into_iter()
                .filter_map(|id| Some((id, Arc::clone(self.get(id)?))))
                .collect(),
        )
    }
}

/// In a file: each as base64, by name.
impl Serialize for Pictures {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(id, data)| (id, B64.encode(data))))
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
