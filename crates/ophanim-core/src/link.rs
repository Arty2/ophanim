//! Joining Seraphim as one of its devices: what's said to its server and what it answers
//! (its `docs/devices-protocol.md`), over a connection that's made elsewhere.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::Path;
use std::{fmt, fs};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use serde::{Deserialize, Serialize};
use sha2::Digest as _;

use crate::file::write_atomic;

/// Where Seraphim listens, unless it's told otherwise.
pub const PORT: u16 = 7420;
/// The file of the frames that joined.
pub const FILE: &str = "seraphim.json";
/// The most that are connected at once.
pub const MOST_FRAMES: usize = 8;
/// The most that are kept while disconnected, to connect again without the PIN.
pub const MOST_OFF: usize = 24;
/// After so long with nothing said, the connection is lost: three pings.
pub const QUIET_SECS: u64 = 15;
const SCHEMA_VERSION: u32 = 1;
/// The most an answer's head may be, and one event.
const MOST_HEAD: usize = 16 << 10;
const MOST_EVENT: usize = 4 << 20;

/// An address as typed, `192.168.1.5` or `192.168.1.5:7420`, with or without `https://`. Only
/// this PC and the networks it's on: Seraphim answers nobody else.
pub fn address(text: &str) -> Option<SocketAddrV4> {
    let text = text.trim();
    let text = text.strip_prefix("https://").unwrap_or(text);
    let text = text.split(['/', '#']).next()?;
    let text = text.replacen("localhost", "127.0.0.1", 1);
    let address = text
        .parse()
        .or_else(|_| text.parse().map(|ip| SocketAddrV4::new(ip, PORT)))
        .ok()?;
    (is_near(*address.ip()) && address.port() != 0).then_some(address)
}

fn is_near(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}

/// A certificate's SHA-256, by which a server is known again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Print([u8; 32]);

impl Print {
    pub fn of(certificate: &[u8]) -> Self {
        Self(sha2::Sha256::digest(certificate).into())
    }

    fn parse(text: &str) -> Option<Self> {
        let mut bytes = [0; 32];
        let mut pairs = text.split(':');
        for b in &mut bytes {
            *b = u8::from_str_radix(pairs.next()?, 16).ok()?;
        }
        pairs.next().is_none().then_some(Self(bytes))
    }
}

/// As Seraphim shows it: `AB:CD:…`.
impl fmt::Display for Print {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, b) in self.0.iter().enumerate() {
            let colon = if i == 0 { "" } else { ":" };
            write!(f, "{colon}{b:02X}")?;
        }
        Ok(())
    }
}

/// What lets a frame in again, as Seraphim gave it: a password.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// Only what can stand in a header.
    pub fn new(text: &str) -> Option<Self> {
        let is_fine = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        let is_token = (1..=256).contains(&text.len()) && text.bytes().all(is_fine);
        is_token.then(|| Self(text.to_owned()))
    }

    pub fn secret(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(…)")
    }
}

/// What's asked of the server.
#[derive(Debug, Clone, Copy)]
pub enum Ask<'a> {
    Join {
        pin: &'a str,
        name: &'a str,
    },
    Leave,
    /// To be listed as this from now on.
    Name(&'a str),
    /// To have a screen that's upright, or not, from now on.
    Stand(bool),
    /// Whether the token is still good.
    Me,
    /// The PC's clock.
    Time,
    Events,
    Picture(&'a str),
    /// A small still of a live desktop, unless it's the one with this tag.
    Desktop(&'a str, Option<&'a str>),
}

/// How often a live desktop is looked at, a second.
pub const DESKTOP_FPS: u32 = 2;

impl Ask<'_> {
    /// The request's bytes; `None` where a name can't be in one.
    fn bytes(&self, host: SocketAddrV4, token: Option<&Token>) -> Option<Vec<u8>> {
        let named = |kind: &str, id: &str| {
            let is_fine = |b: u8| b.is_ascii_alphanumeric() || b"-_.".contains(&b);
            let is_name = !id.is_empty() && id.len() <= 200 && id.bytes().all(is_fine);
            is_name.then(|| format!("/{kind}/{id}"))
        };
        let mut more = String::new();
        let (path, body) = match *self {
            Self::Join { pin, name } => {
                let body = serde_json::json!({ "pin": pin, "name": name });
                ("/join".to_owned(), Some(body.to_string()))
            }
            Self::Leave => ("/leave".to_owned(), Some("{}".to_owned())),
            Self::Name(name) => {
                let body = serde_json::json!({ "name": name });
                ("/name".to_owned(), Some(body.to_string()))
            }
            Self::Stand(portrait) => {
                let body = serde_json::json!({ "portrait": portrait });
                ("/stand".to_owned(), Some(body.to_string()))
            }
            Self::Me => ("/me".to_owned(), None),
            Self::Time => ("/time".to_owned(), None),
            Self::Events => ("/events".to_owned(), None),
            Self::Picture(id) => (named("picture", id)?, None),
            Self::Desktop(id, tag) => {
                if let Some(tag) = tag {
                    more = format!("If-None-Match: {tag}\r\n");
                }
                (format!("{}/{DESKTOP_FPS}", named("thumb", id)?), None)
            }
        };
        if let Some(token) = token {
            more += &format!("Cookie: seraphim={}\r\n", token.0);
        }
        if let Some(body) = &body {
            let long = body.len();
            more += &format!("Content-Type: application/json\r\nContent-Length: {long}\r\n");
        }
        let verb = if body.is_some() { "POST" } else { "GET" };
        let body = body.unwrap_or_default();
        let text = format!(
            "{verb} {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Ophanim/{}\r\n\
             Connection: close\r\n{more}\r\n{body}",
            crate::VERSION
        );
        Some(text.into_bytes())
    }
}

/// The start of an answer.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Head {
    pub status: u16,
    pub token: Option<Token>,
    /// The version of a picture.
    pub tag: Option<String>,
    long: Option<usize>,
}

impl Head {
    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.split("\r\n");
        let status = lines.next()?.strip_prefix("HTTP/1.1 ")?.get(..3)?;
        let mut head = Self {
            status: status.parse().ok()?,
            ..Self::default()
        };
        for (name, value) in lines.filter_map(|l| l.split_once(':')) {
            let value = value.trim();
            if name.eq_ignore_ascii_case("content-length") {
                head.long = Some(value.parse().ok()?);
            } else if name.eq_ignore_ascii_case("etag") {
                let is_plain = value.len() <= 200 && value.bytes().all(|b| b.is_ascii_graphic());
                head.tag = is_plain.then(|| value.to_owned());
            } else if name.eq_ignore_ascii_case("set-cookie") {
                let value = value.strip_prefix("seraphim=").unwrap_or_default();
                head.token = value.split(';').next().and_then(Token::new);
            }
        }
        Some(head)
    }
}

fn odd(why: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

/// Asks, and reads the start of the answer; what came after it is given too.
///
/// # Errors
/// The connection failed, or it isn't an answer.
pub fn ask(
    stream: &mut (impl Read + Write),
    host: SocketAddrV4,
    token: Option<&Token>,
    what: Ask<'_>,
) -> io::Result<(Head, Vec<u8>)> {
    let bytes = what.bytes(host, token).ok_or_else(|| odd("an odd name"))?;
    stream.write_all(&bytes)?;
    stream.flush()?;
    let mut came = Vec::new();
    let mut part = [0; 4096];
    loop {
        let n = stream.read(&mut part)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        came.extend_from_slice(&part[..n]);
        if let Some(end) = came.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = std::str::from_utf8(&came[..end]).ok().and_then(Head::parse);
            let rest = came.split_off(end + 4);
            return Ok((head.ok_or_else(|| odd("an odd answer"))?, rest));
        }
        if came.len() > MOST_HEAD {
            return Err(odd("a long head"));
        }
    }
}

/// Asks for something that's there at once; no more than `most` bytes of it.
///
/// # Errors
/// As [`ask`]; or it's longer than that, or was cut off.
pub fn fetch(
    stream: &mut (impl Read + Write),
    host: SocketAddrV4,
    token: Option<&Token>,
    what: Ask<'_>,
    most: usize,
) -> io::Result<(Head, Vec<u8>)> {
    let (head, mut body) = ask(stream, host, token, what)?;
    // These have none.
    let long = match head.status {
        204 | 304 => 0,
        _ => head.long.ok_or_else(|| odd("no length"))?,
    };
    if long > most {
        return Err(odd("too long"));
    }
    if body.len() < long {
        let left = (long - body.len()) as u64;
        stream.take(left).read_to_end(&mut body)?;
    }
    if body.len() < long {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    body.truncate(long);
    Ok((head, body))
}

/// What the server says by itself.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    State(Box<crate::show::Told>),
    /// Only that it's still there.
    Ping,
    /// No longer a device: kept out, or forgotten.
    Gone {
        blocked: bool,
    },
    /// Something this version doesn't know, or can't read.
    Other,
}

/// Puts the events together from what comes.
#[derive(Debug, Default)]
pub struct Events {
    came: Vec<u8>,
}

impl Events {
    pub fn add(&mut self, bytes: &[u8]) {
        self.came.extend_from_slice(bytes);
    }

    /// The next whole one.
    ///
    /// # Errors
    /// One is longer than any should be.
    pub fn take(&mut self) -> io::Result<Option<Event>> {
        let Some(end) = self.came.windows(2).position(|w| w == b"\n\n") else {
            if self.came.len() > MOST_EVENT {
                return Err(odd("a long event"));
            }
            return Ok(None);
        };
        let rest = self.came.split_off(end + 2);
        let event = std::mem::replace(&mut self.came, rest);
        let text = String::from_utf8_lossy(&event);
        let field = |name: &str| text.lines().find_map(|l| l.strip_prefix(name));
        let data = field("data: ").unwrap_or_default();
        #[derive(Deserialize)]
        struct Gone {
            blocked: bool,
        }
        Ok(Some(match field("event: ").unwrap_or_default() {
            "state" => serde_json::from_str(data).map_or(Event::Other, Event::State),
            "ping" => Event::Ping,
            "gone" => Event::Gone {
                blocked: serde_json::from_str::<Gone>(data).is_ok_and(|g| g.blocked),
            },
            _ => Event::Other,
        }))
    }
}

/// Why it wasn't let in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Pin,
    /// So many seconds have to pass first.
    Wait(u64),
    /// It's kept out on the PC.
    Blocked,
    Full,
    Other,
}

/// What joining came to.
///
/// # Errors
/// It wasn't let in.
pub fn joined(head: Head, body: &[u8]) -> Result<Token, Refused> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Why {
        blocked: bool,
        wait: Option<u64>,
        full: bool,
    }
    if head.status == 200 {
        return head.token.ok_or(Refused::Other);
    }
    let why: Why = serde_json::from_slice(body).unwrap_or_default();
    Err(match why {
        Why { blocked: true, .. } => Refused::Blocked,
        Why { full: true, .. } => Refused::Full,
        Why { wait: Some(0), .. } => Refused::Pin,
        Why { wait: Some(n), .. } => Refused::Wait(n),
        _ => Refused::Other,
    })
}

/// How far the PC's clock is ahead of ours, from its answer to [`Ask::Time`].
pub fn ahead_ms(body: &[u8], ours: i64) -> Option<i64> {
    #[derive(Deserialize)]
    struct Time {
        ms: i64,
    }
    let time: Time = serde_json::from_slice(body).ok()?;
    time.ms.checked_sub(ours)
}

/// A frame that joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// What the frame in a drawing names it by.
    pub id: u64,
    pub address: SocketAddrV4,
    pub print: Print,
    /// Its [`Token`], as Windows locked it for this user.
    pub locked: Vec<u8>,
    /// What Seraphim called it when it joined, or was disconnected.
    pub name: String,
    /// Disconnected here, until it's connected again.
    pub is_off: bool,
    /// It was named in Seraphim, which nothing here changes.
    pub is_named: bool,
}

/// The frames that joined, in Ophanim's folder. Never in a drawing, which may be given away.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frames(pub Vec<Frame>);

#[derive(Serialize, Deserialize)]
struct Kept {
    schema_version: u32,
    frames: Vec<KeptFrame>,
}

#[derive(Serialize, Deserialize)]
struct KeptFrame {
    id: u64,
    address: String,
    certificate: String,
    token: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    is_off: bool,
    #[serde(default)]
    is_named: bool,
}

impl Frames {
    /// # Errors
    /// The file can't be read, or a newer Ophanim wrote it: it mustn't be written over.
    pub fn load(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            other => other?,
        };
        let kept: Kept = serde_json::from_str(&text)?;
        if kept.schema_version > SCHEMA_VERSION {
            return Err(io::Error::other("made by a newer version"));
        }
        let frames = kept.frames.into_iter().filter_map(|f| {
            Some(Frame {
                id: f.id,
                address: address(&f.address)?,
                print: Print::parse(&f.certificate)?,
                locked: B64.decode(f.token).ok()?,
                name: f.name,
                is_off: f.is_off,
                is_named: f.is_named,
            })
        });
        Ok(Self(frames.collect()))
    }

    /// # Errors
    /// The file couldn't be written.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let frames = self.0.iter().map(|f| KeptFrame {
            id: f.id,
            address: f.address.to_string(),
            certificate: f.print.to_string(),
            token: B64.encode(&f.locked),
            name: f.name.clone(),
            is_off: f.is_off,
            is_named: f.is_named,
        });
        let kept = Kept {
            schema_version: SCHEMA_VERSION,
            frames: frames.collect(),
        };
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        write_atomic(path, &serde_json::to_vec_pretty(&kept)?)
    }

    pub fn get(&self, id: u64) -> Option<&Frame> {
        self.0.iter().find(|f| f.id == id)
    }

    pub fn take(&mut self, id: u64) -> Option<Frame> {
        let i = self.0.iter().position(|f| f.id == id)?;
        Some(self.0.remove(i))
    }

    /// Whether no more may be connected, but in place of `old`.
    pub fn is_full(&self, old: Option<u64>) -> bool {
        let on = self.0.iter().filter(|f| !f.is_off && Some(f.id) != old);
        on.count() >= MOST_FRAMES
    }

    /// Disconnects one, and keeps it. Gives those that had to make room: the ones that have
    /// been disconnected longest.
    pub fn turn_off(&mut self, id: u64) -> Vec<Frame> {
        if let Some(mut frame) = self.take(id) {
            frame.is_off = true;
            self.0.push(frame);
        }
        let off = self.0.iter().filter(|f| f.is_off).count();
        let mut over = off.saturating_sub(MOST_OFF);
        let goes = |f: &mut Frame| {
            let goes = f.is_off && over > 0;
            over -= usize::from(goes);
            goes
        };
        self.0.extract_if(.., goes).collect()
    }

    /// Connects one again; `false` if it isn't kept, or too many are connected.
    pub fn turn_on(&mut self, id: u64) -> bool {
        let is_full = self.is_full(Some(id));
        let frame = self.0.iter_mut().find(|f| f.id == id);
        frame.filter(|_| !is_full).is_some_and(|f| {
            f.is_off = false;
            true
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers with what it's given, a few bytes at a time.
    struct Server {
        asked: Vec<u8>,
        answer: io::Cursor<Vec<u8>>,
    }

    impl Server {
        fn new(answer: &str) -> Self {
            Self {
                asked: Vec::new(),
                answer: io::Cursor::new(answer.into()),
            }
        }
    }

    impl Read for Server {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(7);
            self.answer.read(&mut buf[..n])
        }
    }

    impl Write for Server {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.asked.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn here() -> SocketAddrV4 {
        address("localhost").unwrap()
    }

    #[test]
    fn only_near_addresses() {
        assert_eq!(here().to_string(), "127.0.0.1:7420");
        let typed = address(" https://192.168.1.5:8000/#1234 ").unwrap();
        assert_eq!(typed.to_string(), "192.168.1.5:8000");
        for far in [
            "8.8.8.8",
            "example.com",
            "",
            "192.168.1.5:0",
            "0.0.0.0",
            "::1",
        ] {
            assert_eq!(address(far), None, "{far}");
        }
    }

    #[test]
    fn joining_gives_a_token() {
        let answer = "HTTP/1.1 200 OK\r\nSet-Cookie: seraphim=ab12; Path=/\r\n\
                      Content-Length: 2\r\n\r\n{}";
        let mut server = Server::new(answer);
        let join = Ask::Join {
            pin: "0\"1",
            name: "Ophanim",
        };
        let (head, body) = fetch(&mut server, here(), None, join, 100).unwrap();
        assert_eq!(joined(head, &body), Ok(Token::new("ab12").unwrap()));
        let asked = String::from_utf8(server.asked).unwrap();
        assert!(asked.starts_with("POST /join HTTP/1.1\r\nHost: 127.0.0.1:7420\r\n"));
        assert!(asked.contains(r#""pin":"0\"1""#));
        // It's never written out.
        assert!(!format!("{:?}", Token::new("ab12")).contains("ab12"));
    }

    #[test]
    fn refusals_say_why() {
        let why = |status, body: &str| {
            let head = Head {
                status,
                ..Head::default()
            };
            joined(head, body.as_bytes()).unwrap_err()
        };
        assert_eq!(why(403, r#"{"blocked":true}"#), Refused::Blocked);
        assert_eq!(why(403, r#"{"wait":0}"#), Refused::Pin);
        assert_eq!(why(429, r#"{"wait":20}"#), Refused::Wait(20));
        assert_eq!(why(503, r#"{"full":true}"#), Refused::Full);
        assert_eq!(why(403, "no"), Refused::Other);
        assert_eq!(why(200, "{}"), Refused::Other);
    }

    #[test]
    fn odd_names_and_answers_are_refused() {
        for id in ["", "../me", "a b", "a\r\nX: y", "a?b"] {
            assert!(Ask::Picture(id).bytes(here(), None).is_none(), "{id:?}");
        }
        assert_eq!(Token::new("a\r\nX: y"), None);
        let long = "HTTP/1.1 200 OK\r\nContent-Length: 5000\r\n\r\n";
        let short = "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\n{}";
        for answer in [
            "",
            "SSH-2.0\r\n\r\n",
            long,
            short,
            "HTTP/1.1 200 OK\r\n\r\n{}",
        ] {
            let mut server = Server::new(answer);
            fetch(&mut server, here(), None, Ask::Time, 100).unwrap_err();
        }
    }

    #[test]
    fn events_come_in_parts() {
        let text = "event: state\ndata: {\"me\":{\"flash\":3,\"name\":\"Wall\"},\"show\":{\"version\":1}}\n\n\
                    event: ping\ndata: {}\n\nevent: gone\ndata: {\"blocked\":true}\n\nevent: x";
        let mut events = Events::default();
        let mut seen = Vec::new();
        for part in text.as_bytes().chunks(9) {
            events.add(part);
            while let Some(e) = events.take().unwrap() {
                seen.push(e);
            }
        }
        assert!(matches!(&seen[0], Event::State(t) if t.me.flash == 3 && t.show.version == 1));
        // A Seraphim that says nothing of it knows no way to change the name.
        assert!(matches!(&seen[0], Event::State(t) if t.me.name == "Wall" && !t.me.may_rename));
        assert_eq!(seen[1..], [Event::Ping, Event::Gone { blocked: true }]);
        events.add(&vec![b'a'; MOST_EVENT + 1]);
        events.take().unwrap_err();
    }

    fn frame(id: u64) -> Frame {
        Frame {
            id,
            address: here(),
            print: Print::of(b"certificate"),
            locked: vec![1, 2, 3],
            name: "Ophanim".to_owned(),
            is_off: false,
            is_named: false,
        }
    }

    #[test]
    fn a_disconnected_frame_is_kept_to_connect_again() {
        let most = MOST_FRAMES as u64;
        let mut frames = Frames((0..most).map(frame).collect());
        assert!(frames.is_full(None) && !frames.is_full(Some(3)));
        assert_eq!(frames.turn_off(3), []);
        assert!(!frames.is_full(None) && frames.get(3).unwrap().is_off);
        assert!(!frames.turn_on(99));
        assert!(frames.turn_on(3) && frames.is_full(None));

        // The one that was disconnected first makes room.
        assert_eq!(frames.turn_off(5), []);
        for id in 100..100 + MOST_OFF as u64 {
            frames.0.push(frame(id));
            let gone: Vec<_> = frames.turn_off(id).iter().map(|f| f.id).collect();
            let is_last = id == 99 + MOST_OFF as u64;
            assert_eq!(gone, if is_last { vec![5] } else { vec![] });
        }
        frames.0.push(frame(200));
        assert!(frames.is_full(None) && !frames.turn_on(100));
    }

    #[test]
    fn frames_from_before_are_connected() {
        let text = r#"{"id":1,"address":"127.0.0.1:7420","certificate":"","token":""}"#;
        let kept: KeptFrame = serde_json::from_str(text).unwrap();
        assert!(!kept.is_off && !kept.is_named);
    }

    #[test]
    fn frames_are_kept() {
        let folder = std::env::temp_dir().join(format!("ophanim-link-{}", std::process::id()));
        let file = folder.join(FILE);
        assert_eq!(Frames::load(&file).unwrap(), Frames::default());
        let frames = Frames(vec![Frame {
            is_off: true,
            is_named: true,
            ..frame(7)
        }]);
        frames.save(&file).unwrap();
        assert_eq!(Frames::load(&file).unwrap(), frames);
        fs::write(&file, r#"{"schema_version":9,"frames":[]}"#).unwrap();
        Frames::load(&file).unwrap_err();
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_clocks_are_compared() {
        assert_eq!(ahead_ms(br#"{"ms":1500}"#, 1000), Some(500));
        assert_eq!(ahead_ms(b"{}", 1000), None);
    }
}
