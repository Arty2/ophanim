//! Screens in the drawing that join Seraphim as its devices: the box that asks where it is and
//! for its PIN, a thread for each frame that listens, and what they show.
//!
//! Every frame is a device of its own there, so each can be given another screen. Two threads
//! work for one: one hears what's told, the other gets the pictures that are told of.

use std::collections::HashMap;
use std::hash::{BuildHasher as _, Hasher as _};
use std::io::{self, ErrorKind};
use std::net::SocketAddrV4;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SendError, TryRecvError, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use egui::{Context, TextEdit, TextureHandle};
use io::Read as _;
use ophanim_core::drawing::{Object, ObjectId};
use ophanim_core::geom::{Bounds, pt};
use ophanim_core::link::{self, Ask, Event, Events, Frame, Frames, Print, Refused, Token};
use ophanim_core::model::Glass;
use ophanim_core::monitors;
use ophanim_core::picture::{MAX_BYTES, PictureId};
use ophanim_core::show::{self, Now, Piece, Set, Source, Told};

use crate::app::App;
use crate::canvas::{Brush, Map};
use crate::dialog::{self, Buttons};
use crate::i18n::I18n;
use crate::icons::Icon;
use crate::pictures::Pictures;
use crate::theme;

/// How long connecting, and an answer, may take.
const WAIT: Duration = Duration::from_secs(8);
/// How often a listening thread looks whether it's still wanted.
const LOOK_UP: Duration = Duration::from_secs(1);
/// Before trying again: at first, and at most.
const RETRY: Duration = Duration::from_secs(1);
const RETRY_MOST: Duration = Duration::from_secs(20);
/// A frame not seen for this long is no longer listened for.
const KEEP: Duration = Duration::from_secs(10);
/// How long a frame says which one it is, when Seraphim asks.
const REVEALS: Duration = Duration::from_secs(4);
/// The most an answer to joining may be, bytes.
const MOST_WORDS: usize = 8 << 10;
/// What's written in a frame that shows nothing, for its height.
const WORDS: f64 = 0.08;
/// The name in Seraphim of a monitor that has none, with a number from the second on.
const NAME: &str = "Ophanim";

/// How it stands with a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stands {
    Connecting,
    Shown,
    /// No answer; it's tried again.
    Lost,
    /// Disconnected in Seraphim, until it's let in there.
    KeptOut,
    /// Seraphim no longer knows it.
    Forgotten,
    /// Another certificate answers.
    Stranger,
}

impl Stands {
    fn words(self) -> &'static str {
        match self {
            Self::Connecting => "link-connecting",
            Self::Shown => "link-waiting",
            Self::Lost => "link-lost",
            Self::KeptOut => "link-kept-out",
            Self::Forgotten => "link-forgotten",
            Self::Stranger => "link-stranger",
        }
    }

    /// Trying again won't help.
    fn is_final(self) -> bool {
        matches!(self, Self::Forgotten | Self::Stranger)
    }
}

type Still = (PictureId, Arc<[u8]>);

/// What a frame's threads know.
#[derive(Debug)]
struct Seen {
    stands: Stands,
    told: Told,
    /// How far the PC's clock is ahead.
    ahead_ms: i64,
    stills: HashMap<String, Still>,
    /// The live desktop's last picture, of which one, and its version.
    desktop: Option<(String, Option<String>, Still)>,
    revealed: Option<Instant>,
    /// The name it was given here, until Seraphim has it.
    wants: Option<String>,
    /// Whether it stands upright, and what Seraphim knows of that.
    portrait: Option<bool>,
    portrait_told: Option<bool>,
}

#[derive(Debug)]
struct Shared {
    frame: Frame,
    is_over: AtomicBool,
    seen: Mutex<Seen>,
    /// Something new was told.
    news: Condvar,
}

impl Shared {
    fn new(frame: Frame) -> Self {
        Self {
            frame,
            is_over: AtomicBool::new(false),
            seen: Mutex::new(Seen {
                stands: Stands::Connecting,
                told: Told::default(),
                ahead_ms: 0,
                stills: HashMap::new(),
                desktop: None,
                revealed: None,
                wants: None,
                portrait: None,
                portrait_told: None,
            }),
            news: Condvar::new(),
        }
    }

    /// What lets it in; `None` if another user of this PC joined, or the file was changed.
    fn token(&self) -> Option<Token> {
        let token = ophanim_win::link::unlock(&self.frame.locked).ok()?;
        Token::new(std::str::from_utf8(&token).ok()?)
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }

    fn stand(&self, stands: Stands, ctx: &Context) {
        self.seen().stands = stands;
        self.news.notify_all();
        ctx.request_repaint();
    }

    /// Waits, unless it's over before.
    fn rest(&self, long: Duration) {
        let until = Instant::now() + long;
        while !self.is_over() && Instant::now() < until {
            std::thread::sleep(LOOK_UP.min(until.saturating_duration_since(Instant::now())));
        }
    }

    /// A connection to the server that this frame joined, and no other.
    fn connect(&self) -> Result<ophanim_win::link::Stream, Stands> {
        match ophanim_win::link::connect(self.frame.address, WAIT) {
            // Before anything is sent.
            Ok((_, print)) if print != self.frame.print => Err(Stands::Stranger),
            Ok((stream, _)) => Ok(stream),
            Err(e) => {
                tracing::debug!("connecting to Seraphim: {e}");
                Err(Stands::Lost)
            }
        }
    }

    fn fetch(&self, token: &Token, what: Ask<'_>) -> Option<(link::Head, Vec<u8>)> {
        let mut stream = self.connect().ok()?;
        link::fetch(
            &mut stream,
            self.frame.address,
            Some(token),
            what,
            MAX_BYTES,
        )
        .inspect_err(|e| tracing::debug!("asking Seraphim: {e}"))
        .ok()
    }
}

/// A frame that's listened for.
struct Live {
    shared: Arc<Shared>,
    used: Instant,
    /// The live desktop as last drawn, until the next picture is.
    desktop: Option<TextureHandle>,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.shared.is_over.store(true, Ordering::Relaxed);
        self.shared.news.notify_all();
    }
}

impl Live {
    fn start(ctx: &Context, frame: &Frame) -> Self {
        let shared = Arc::new(Shared::new(frame.clone()));
        if let Some(token) = shared.token() {
            for work in [listen, look] {
                let (shared, token, ctx) = (Arc::clone(&shared), token.clone(), ctx.clone());
                let thread = std::thread::Builder::new().name("seraphim".to_owned());
                if let Err(e) = thread.spawn(move || work(&shared, &token, &ctx)) {
                    tracing::warn!("a thread for Seraphim: {e}");
                }
            }
        } else {
            shared.seen().stands = Stands::Forgotten;
        }
        Self {
            shared,
            used: Instant::now(),
            desktop: None,
        }
    }
}

/// Milliseconds since 1970, by this PC.
fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Hears what's told, and connects again when that ends.
fn listen(shared: &Shared, token: &Token, ctx: &Context) {
    let mut pause = RETRY;
    while !shared.is_over() {
        let since = Instant::now();
        let stands = hear(shared, token, ctx);
        if shared.is_over() {
            return;
        }
        shared.stand(stands, ctx);
        if stands.is_final() {
            return;
        }
        if since.elapsed() > RETRY_MOST {
            pause = RETRY;
        }
        shared.rest(pause);
        pause = (pause * 2).min(RETRY_MOST);
    }
}

/// Hears until the connection ends; gives how it stands then.
fn hear(shared: &Shared, token: &Token, ctx: &Context) -> Stands {
    let address = shared.frame.address;
    if let Some((_, body)) = shared.fetch(token, Ask::Time)
        && let Some(ahead) = link::ahead_ms(&body, now_ms())
    {
        shared.seen().ahead_ms = ahead;
    }
    let mut stream = match shared.connect() {
        Ok(stream) => stream,
        Err(stands) => return stands,
    };
    let (head, first) = match link::ask(&mut stream, address, Some(token), Ask::Events) {
        Ok(answer) => answer,
        Err(_) => return Stands::Lost,
    };
    match head.status {
        200 => {}
        // Kept out or forgotten: only this says which.
        401 | 403 => {
            return match shared.fetch(token, Ask::Me).map(|(head, _)| head.status) {
                Some(403) => Stands::KeptOut,
                Some(401) => Stands::Forgotten,
                _ => Stands::Lost,
            };
        }
        _ => return Stands::Lost,
    }
    if stream.set_wait(LOOK_UP).is_err() {
        return Stands::Lost;
    }
    // Another version may answer now, or one that was told something else.
    shared.seen().portrait_told = None;
    let mut events = Events::default();
    events.add(&first);
    let mut heard = Instant::now();
    let mut part = vec![0; 16 << 10];
    loop {
        loop {
            match events.take() {
                Ok(None) => break,
                Ok(Some(Event::State(told))) => {
                    let mut seen = shared.seen();
                    // The first one isn't news.
                    let was = std::mem::replace(&mut seen.told, *told);
                    if was != Told::default() && seen.told.me.flash > was.me.flash {
                        seen.revealed = Some(Instant::now());
                    }
                    drop(seen);
                    shared.stand(Stands::Shown, ctx);
                }
                Ok(Some(Event::Gone { blocked })) => {
                    return if blocked {
                        Stands::KeptOut
                    } else {
                        Stands::Forgotten
                    };
                }
                Ok(Some(Event::Ping | Event::Other)) => {}
                Err(_) => return Stands::Lost,
            }
        }
        match stream.read(&mut part) {
            Ok(0) => return Stands::Lost,
            Ok(n) => {
                heard = Instant::now();
                events.add(&part[..n]);
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Stands::Lost,
        }
        let is_quiet = heard.elapsed().as_secs() >= link::QUIET_SECS;
        if shared.is_over() || is_quiet {
            return Stands::Lost;
        }
    }
}

/// Gets the pictures that what's told needs, and looks at a live desktop again and again.
fn look(shared: &Shared, token: &Token, ctx: &Context) {
    let every = Duration::from_secs(1) / link::DESKTOP_FPS;
    // Those that can't be had, for a while.
    let mut failed: HashMap<String, Instant> = HashMap::new();
    while !shared.is_over() {
        failed.retain(|_, at| at.elapsed() < RETRY_MOST);
        let (wanted, desktop, tag) = {
            let mut seen = shared.seen();
            if seen.stands != Stands::Shown {
                let waited = shared.news.wait_timeout(seen, LOOK_UP);
                drop(waited);
                continue;
            }
            if let Some(name) = seen.wants.clone() {
                drop(seen);
                give_name(shared, token, &name, ctx);
                continue;
            }
            if let Some(portrait) = seen.portrait.filter(|p| seen.portrait_told != Some(*p)) {
                drop(seen);
                if shared.fetch(token, Ask::Stand(portrait)).is_some() {
                    // An older Seraphim answers too, that it doesn't know this.
                    shared.seen().portrait_told = Some(portrait);
                } else {
                    shared.rest(RETRY);
                }
                continue;
            }
            let screen = seen.told.show.watched().cloned().unwrap_or_default();
            let needed: Vec<String> = screen.stills().map(str::to_owned).collect();
            seen.stills.retain(|id, _| needed.contains(id));
            let missing = |id: &String| !seen.stills.contains_key(id) && !failed.contains_key(id);
            let wanted = needed.into_iter().find(missing);
            let has = screen.desktop.as_ref();
            let before = seen.desktop.take_if(|(id, ..)| Some(&*id) == has);
            let tag = before.as_ref().and_then(|(_, tag, _)| tag.clone());
            seen.desktop = before;
            if wanted.is_none() && has.is_none() {
                drop(shared.news.wait_timeout(seen, LOOK_UP));
                continue;
            }
            (wanted, screen.desktop, tag)
        };
        if let Some(id) = wanted {
            match shared.fetch(token, Ask::Picture(&id)) {
                Some((head, body)) if head.status == 200 => {
                    let still = (PictureId::of(&body), body.into());
                    shared.seen().stills.insert(id, still);
                    ctx.request_repaint();
                }
                _ => drop(failed.insert(id, Instant::now())),
            }
        }
        if let Some(id) = desktop {
            let since = Instant::now();
            if let Some((head, body)) = shared.fetch(token, Ask::Desktop(&id, tag.as_deref()))
                && head.status == 200
            {
                let still = (PictureId::of(&body), body.into());
                shared.seen().desktop = Some((id, head.tag, still));
                ctx.request_repaint();
            }
            shared.rest(every.saturating_sub(since.elapsed()));
        }
    }
}

/// Tells Seraphim what it's called now. One thread does so, so that the last name stays.
fn give_name(shared: &Shared, token: &Token, name: &str, ctx: &Context) {
    let is_free = shared.seen().told.me.may_rename;
    let status = if is_free {
        let answer = shared.fetch(token, Ask::Name(name));
        let Some((head, _)) = answer else {
            shared.rest(RETRY);
            return;
        };
        head.status
    } else {
        403
    };
    let mut seen = shared.seen();
    if status == 200 {
        // Until it says so itself.
        name.clone_into(&mut seen.told.me.name);
    } else {
        tracing::warn!(status, "Seraphim keeps the name it has");
    }
    seen.wants.take_if(|wants| wants == name);
    drop(seen);
    ctx.request_repaint();
}

/// What the box is at.
enum Step {
    /// Typing where it is and its PIN.
    Asks,
    /// Looking at what answers there.
    Meets(Receiver<Result<Print, &'static str>>),
    /// The person compares its certificate.
    Compares(Print),
    Joins(Receiver<Result<Frame, Failed>>),
}

type Failed = (&'static str, u64);

struct Joining {
    /// The rectangle or screen it's for.
    object: ObjectId,
    step: Step,
    address: Option<SocketAddrV4>,
    /// What went wrong, and a number in it.
    wrong: Option<Failed>,
}

/// How a monitor's connection stands, for the list of them.
#[derive(Debug, Clone, Copy)]
pub struct Standing {
    pub address: SocketAddrV4,
    /// What's wrong, unless it `is_shown`.
    pub words: &'static str,
    pub is_shown: bool,
    /// Connected, or trying to be.
    pub is_on: bool,
    /// Its name may be changed here: nobody named it in Seraphim, which is there if it's on.
    pub may_rename: bool,
}

/// The frames that joined, and those that are listened for.
pub struct Links {
    file: Option<PathBuf>,
    frames: Frames,
    live: HashMap<u64, Live>,
    joining: Option<Joining>,
    /// Those that are connected again, until it's known whether Seraphim still lets them in.
    returning: Vec<(ObjectId, u64)>,
    address: String,
    pin: String,
}

impl Links {
    pub fn new(folder: Option<PathBuf>) -> Self {
        let file = folder.map(|f| f.join(link::FILE));
        let mut links = Self {
            file,
            frames: Frames::default(),
            live: HashMap::new(),
            joining: None,
            returning: Vec::new(),
            address: "127.0.0.1".to_owned(),
            pin: String::new(),
        };
        links.load();
        if let Some(last) = links.frames.0.last() {
            links.address = last.address.to_string();
        }
        links
    }

    fn load(&mut self) {
        match self.file.as_deref().map(Frames::load) {
            Some(Ok(frames)) => self.frames = frames,
            Some(Err(e)) => {
                tracing::warn!("the frames can't be read, and stay as they are: {e}");
                self.file = None;
            }
            None => {}
        }
    }

    fn save(&self) {
        let saved = self.file.as_deref().map(|f| self.frames.save(f));
        if let Some(Err(e)) = saved {
            tracing::warn!("keeping the frames: {e}");
        }
    }

    pub fn is_asking(&self) -> bool {
        self.joining.is_some()
    }

    /// Whether this screen is connected, or tries to be.
    pub fn is_on(&self, o: &Object) -> bool {
        o.traits.joined.is_some_and(|id| {
            let has_ended = |live: &Live| live.shared.seen().stands.is_final();
            let is_kept = self.frames.get(id).is_some_and(|f| !f.is_off);
            is_kept && !self.live.get(&id).is_some_and(has_ended)
        })
    }

    /// What's heard for the frame `id`, from now on if it wasn't; `None` if it didn't join here
    /// or is disconnected.
    fn live(&mut self, ctx: &Context, id: u64) -> Option<&mut Live> {
        let frame = self.frames.get(id).filter(|f| !f.is_off)?;
        let live = self.live.entry(id);
        let live = live.or_insert_with(|| Live::start(ctx, frame));
        live.used = Instant::now();
        Some(live)
    }

    /// Whether Seraphim is there and tells `o` what to show. Listens for it from now on.
    pub fn is_shown(&mut self, ctx: &Context, o: &Object) -> bool {
        let live = o.traits.joined.and_then(|id| self.live(ctx, id));
        live.is_some_and(|live| live.shared.seen().stands == Stands::Shown)
    }

    /// How it stands with this monitor's connection, which is listened for from now on; `None`
    /// if it didn't join here.
    pub fn stands(&mut self, ctx: &Context, o: &Object) -> Option<Standing> {
        let id = o.traits.joined?;
        if let Some(off) = self.frames.get(id).filter(|f| f.is_off) {
            return Some(Standing {
                address: off.address,
                words: "link-forgotten",
                is_shown: false,
                is_on: false,
                may_rename: !off.is_named,
            });
        }
        let live = self.live(ctx, id)?;
        let seen = live.shared.seen();
        let is_shown = seen.stands == Stands::Shown;
        let is_on = !seen.stands.is_final();
        Some(Standing {
            address: live.shared.frame.address,
            words: seen.stands.words(),
            is_shown,
            is_on,
            may_rename: !is_on || (is_shown && seen.told.me.may_rename),
        })
    }

    /// What Seraphim says this monitor is called, while it's there, or what it's being told.
    pub fn name(&self, o: &Object) -> Option<String> {
        let seen = self.live.get(&o.traits.joined?)?.shared.seen();
        if seen.stands != Stands::Shown {
            return None;
        }
        let me = &seen.told.me;
        if let Some(wants) = seen.wants.as_ref().filter(|_| me.may_rename) {
            return monitors::tidy(wants);
        }
        let is_made_up = monitors::is_free_name(&me.name, NAME)
            && o.traits
                .joined
                .and_then(|id| self.frames.get(id))
                .is_some_and(|f| f.name == me.name);
        if o.nickname.is_none() && me.may_rename && is_made_up {
            // Only what it joined as, for want of a nickname.
            return None;
        }
        monitors::tidy(&me.name)
    }

    /// Has Seraphim know how this monitor stands, while it's listened for.
    pub fn stand(&self, o: &Object) {
        let live = o.traits.joined.and_then(|id| self.live.get(&id));
        if let Some(live) = live {
            let portrait = monitors::portrait(&o.shape);
            let mut seen = live.shared.seen();
            if seen.portrait != portrait {
                seen.portrait = portrait;
                live.shared.news.notify_all();
            }
        }
    }

    /// Asks Seraphim to call this monitor so. It says what it's called then.
    pub fn rename(&mut self, ctx: &Context, o: &Object, name: String) {
        if let Some(live) = o.traits.joined.and_then(|id| self.live(ctx, id)) {
            live.shared.seen().wants = Some(name);
            live.shared.news.notify_all();
        }
    }

    /// Opens the box for `object`, with where it was before.
    fn ask_for(&mut self, object: ObjectId, joined: Option<u64>, wrong: Option<Failed>) {
        if let Some(frame) = joined.and_then(|id| self.frames.get(id)) {
            self.address = frame.address.to_string();
        }
        self.joining = Some(Joining {
            object,
            step: Step::Asks,
            address: None,
            wrong,
        });
    }

    /// Whether some that joined are disconnected and can be connected again, and whether any
    /// are connected.
    pub fn standings<'a>(&self, monitors: impl IntoIterator<Item = &'a Object>) -> (bool, bool) {
        let mut found = (false, false);
        for o in monitors {
            let frame = o.traits.joined.and_then(|id| self.frames.get(id));
            found.0 |= frame.is_some_and(|f| f.is_off);
            found.1 |= self.is_on(o);
        }
        // With no room for more, what's left is to disconnect them.
        found.0 &= !(found.1 && self.frames.is_full(None));
        found
    }

    /// Connects one that joined before, without the PIN.
    fn come_back(&mut self, ctx: &Context, o: &Object, frame: u64) {
        if self.frames.turn_on(frame) {
            self.save();
            self.returning.push((o.id, frame));
            if let (Some(live), Some(name)) = (self.live(ctx, frame), &o.nickname) {
                // It may have been changed meanwhile.
                live.shared.seen().wants = Some(name.clone());
            }
        } else {
            let most = Some(("link-most", link::MOST_FRAMES as u64));
            self.ask_for(o.id, Some(frame), most);
        }
    }

    /// Opens the box after all for one that Seraphim doesn't let in again, or that nobody
    /// answers. Only what still holds is filled in.
    fn follow_returns(&mut self) {
        for (object, id) in std::mem::take(&mut self.returning) {
            let stands = self.live.get(&id).map(|live| live.shared.seen().stands);
            if stands == Some(Stands::Connecting) {
                self.returning.push((object, id));
            } else {
                self.follow_return(object, id, stands);
            }
        }
    }

    fn follow_return(&mut self, object: ObjectId, id: u64, stands: Option<Stands>) {
        let is_lost = stands == Some(Stands::Lost);
        if !is_lost && !stands.is_some_and(Stands::is_final) {
            return;
        }
        self.leave(id);
        if self.joining.is_none() {
            self.ask_for(object, Some(id), None);
            self.pin.clear();
            if is_lost {
                self.address.clear();
            }
        }
    }

    /// Another drawing is shown: nothing is asked for this one's monitors any more.
    pub fn forget_asking(&mut self) {
        self.joining = None;
        self.returning.clear();
    }

    /// Stops listening for those that are no longer seen.
    pub fn tidy(&mut self) {
        self.live.retain(|_, l| l.used.elapsed() < KEEP);
    }
}

/// Connects the selected rectangle, screen or monitor, or disconnects it.
pub fn toggle(app: &mut App, ctx: &Context) {
    if let Some(id) = app.board.only_selected().map(|o| o.id) {
        toggle_for(app, ctx, id);
    }
}

/// Connects this one, whatever is selected, or disconnects it. One that joined before needs no
/// PIN.
pub fn toggle_for(app: &mut App, ctx: &Context, id: ObjectId) {
    let Some(o) = app.board.drawing().get(id) else {
        return;
    };
    let links = &mut app.links;
    let is_on = links.is_on(o);
    // Another copy of Ophanim may have changed some.
    links.load();
    let joined = o.traits.joined.filter(|id| links.frames.get(*id).is_some());
    match joined {
        Some(id) if is_on => links.leave(id),
        Some(frame) if links.frames.get(frame).is_some_and(|f| f.is_off) => {
            links.come_back(ctx, o, frame);
        }
        _ => {
            links.ask_for(id, joined, None);
            if joined.is_some() {
                // It's no longer let in.
                links.pin.clear();
            }
        }
    }
    ctx.request_repaint();
}

/// Connects all monitors again that are disconnected, or disconnects all. Those that never
/// joined stay as they are.
pub fn connect_all(app: &mut App, ctx: &Context, connects: bool) {
    let links = &mut app.links;
    // Another copy of Ophanim may have changed some.
    links.load();
    for o in monitors::all(app.board.drawing()) {
        let Some(id) = o.traits.joined else {
            continue;
        };
        if !connects {
            if links.is_on(o) {
                links.leave(id);
            }
        } else if links.frames.get(id).is_some_and(|f| f.is_off) {
            links.come_back(ctx, o, id);
        }
    }
    ctx.request_repaint();
}

impl Links {
    /// Disconnects one. It's kept here and in Seraphim, which lists it as not connected.
    fn leave(&mut self, id: u64) {
        let live = self.live.remove(&id);
        if let Some(frame) = self.frames.0.iter_mut().find(|f| f.id == id)
            && let Some(live) = live
        {
            let seen = live.shared.seen();
            if seen.stands == Stands::Forgotten {
                frame.is_named = false;
            } else if seen.told != Told::default() {
                frame.name.clone_from(&seen.told.me.name);
                frame.is_named = !seen.told.me.may_rename;
            }
        }
        for gone in self.frames.turn_off(id) {
            forget(gone);
        }
        self.save();
    }
}

/// Tells Seraphim that this one never comes back.
fn forget(frame: Frame) {
    let frame = Shared::new(frame);
    let work = move || {
        if let Some(token) = frame.token() {
            // It may be gone already, and then lists the frame as not connected.
            let _ = frame.fetch(&token, Ask::Leave);
        }
    };
    if let Err(e) = std::thread::Builder::new().spawn(work) {
        tracing::warn!("a thread for Seraphim: {e}");
    }
}

/// What came of a job on a thread; `None` while it's at work.
fn done<T, E>(job: &Receiver<Result<T, E>>, gone: E) -> Option<Result<T, E>> {
    match job.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(gone)),
    }
}

fn start<T: Send + 'static>(
    ctx: &Context,
    work: impl FnOnce() -> T + Send + 'static,
    // What's done with it if the box was closed meanwhile.
    unwanted: fn(T),
) -> Receiver<T> {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    let thread = std::thread::Builder::new().name("seraphim".to_owned());
    let started = thread.spawn(move || {
        if let Err(SendError(made)) = tx.send(work()) {
            unwanted(made);
        }
        ctx.request_repaint();
    });
    if let Err(e) = started {
        tracing::warn!("a thread for Seraphim: {e}");
    }
    rx
}

fn meet(address: SocketAddrV4) -> Result<Print, &'static str> {
    let met = ophanim_win::link::connect(address, WAIT);
    let met = met.inspect_err(|e| tracing::warn!("connecting to Seraphim: {e}"));
    met.map(|(_, print)| print).map_err(|_e| "link-no-answer")
}

/// Joins the server that has this certificate, and keeps what lets it in again.
fn join(address: SocketAddrV4, print: Print, pin: &str, name: &str) -> Result<Frame, Failed> {
    let no_answer = |e: io::Error| {
        tracing::warn!("joining Seraphim: {e}");
        ("link-no-answer", 0)
    };
    let (mut stream, its) = ophanim_win::link::connect(address, WAIT).map_err(no_answer)?;
    if its != print {
        return Err(("link-stranger", 0));
    }
    let what = Ask::Join { pin, name };
    let answer = link::fetch(&mut stream, address, None, what, MOST_WORDS);
    let (head, body) = answer.map_err(no_answer)?;
    let token = link::joined(head, &body).map_err(|why| match why {
        Refused::Pin => ("link-wrong-pin", 0),
        Refused::Wait(secs) => ("link-wait", secs),
        Refused::Blocked => ("link-blocked", 0),
        Refused::Full => ("link-full", 0),
        Refused::Other => ("link-refused", 0),
    })?;
    let locked = ophanim_win::link::lock(token.secret().as_bytes()).map_err(no_answer)?;
    // Only told from the others by it.
    let id = std::hash::RandomState::new().build_hasher().finish() >> 1;
    Ok(Frame {
        id,
        address,
        print,
        locked,
        name: name.to_owned(),
        is_off: false,
        is_named: false,
    })
}

enum Answer {
    Go,
    Same,
    Cancel,
}

/// The box that asks where Seraphim is.
pub fn show(app: &mut App, ctx: &Context) {
    app.links.follow_returns();
    let Some(mut joining) = app.links.joining.take() else {
        return;
    };
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut met = None;
    match &joining.step {
        Step::Meets(job) => match done(job, "link-no-answer") {
            Some(Ok(print)) => met = Some(print),
            Some(Err(why)) => {
                app.links.address.clear();
                joining.wrong = Some((why, 0));
                joining.step = Step::Asks;
            }
            None => {}
        },
        Step::Joins(job) => match done(job, ("link-no-answer", 0)) {
            Some(Ok(frame)) => {
                let links = &mut app.links;
                // Another copy of Ophanim may have added some.
                links.load();
                links.address = frame.address.to_string();
                // In place of what it was before.
                let before = app.board.drawing().get(joining.object);
                let before = before.and_then(|o| o.traits.joined);
                if let Some(old) = before.and_then(|id| links.frames.take(id)) {
                    links.live.remove(&old.id);
                    forget(old);
                }
                app.board.join_screen(joining.object, frame.id);
                links.frames.0.push(frame);
                links.save();
                return;
            }
            Some(Err(why)) => {
                match why.0 {
                    "link-wrong-pin" => app.links.pin.clear(),
                    "link-no-answer" => app.links.address.clear(),
                    _ => {}
                }
                joining.wrong = Some(why);
                joining.step = Step::Asks;
            }
            None => {}
        },
        Step::Asks | Step::Compares(_) => {}
    }
    if let (Some(print), Some(address)) = (met, joining.address) {
        // On this PC, or met before: nobody is in between.
        let knows = |f: &Frame| f.address == address && f.print == print;
        if address.ip().is_loopback() || app.links.frames.0.iter().any(knows) {
            joining.step = joins(app, ctx, joining.object, address, print);
        } else {
            joining.step = Step::Compares(print);
        }
    }
    let Some(answer) = ask(app, ctx, &joining) else {
        if !escape {
            app.links.joining = Some(joining);
        }
        return;
    };
    match (answer, &joining.step) {
        (Answer::Cancel, _) => return,
        (Answer::Same, Step::Compares(print)) => {
            if let Some(address) = joining.address {
                joining.step = joins(app, ctx, joining.object, address, *print);
            }
        }
        _ => {
            joining.address = link::address(&app.links.address);
            joining.wrong = None;
            let old = app.board.drawing().get(joining.object);
            let old = old.and_then(|o| o.traits.joined);
            if app.links.frames.is_full(old) {
                joining.wrong = Some(("link-most", link::MOST_FRAMES as u64));
            } else if let Some(address) = joining.address {
                joining.step = Step::Meets(start(ctx, move || meet(address), drop));
            } else {
                joining.wrong = Some(("link-wrong-address", 0));
            }
        }
    }
    app.links.joining = Some(joining);
}

fn joins(app: &App, ctx: &Context, object: ObjectId, address: SocketAddrV4, print: Print) -> Step {
    let pin = app.links.pin.trim().to_owned();
    let drawing = app.board.drawing();
    let nickname = drawing.get(object).and_then(|o| o.nickname.clone());
    let others = app.links.frames.0.iter().map(|f| f.name.as_str());
    let others: Vec<&str> = others.collect();
    let name = nickname.unwrap_or_else(|| monitors::free_name(drawing, &others, NAME));
    // Nobody would come back as it.
    let unwanted = |made: Result<Frame, Failed>| made.map_or((), forget);
    Step::Joins(start(
        ctx,
        move || join(address, print, &pin, &name),
        unwanted,
    ))
}

fn ask(app: &mut App, ctx: &Context, joining: &Joining) -> Option<Answer> {
    let App { i18n, links, .. } = app;
    let t = |id: &str| i18n.t(id);
    dialog::show(ctx, "link", &t("link-title"), dialog::MEDIUM, |ui| {
        if let Step::Compares(print) = &joining.step {
            ui.label(t("link-compare"));
            dialog::tip(ui, 3, |ui| {
                let text = egui::RichText::new(print.to_string()).monospace();
                ui.label(text);
            });
            return Buttons::new(t("close"), Answer::Cancel)
                .main(t("link-same"), Answer::Same, true)
                .then(t("cancel"), Answer::Cancel);
        }
        let is_idle = matches!(joining.step, Step::Asks);
        let field = |ui: &mut egui::Ui, name: &str, text: &mut String, example: &str| {
            let mut resp = None;
            dialog::choice(ui, t(name), |ui| {
                let field = TextEdit::singleline(text)
                    .hint_text(example)
                    .desired_width(f32::INFINITY);
                resp = Some(ui.add_enabled(is_idle, field));
            });
            resp
        };
        let address = field(ui, "link-address", &mut links.address, "192.168.1.5");
        let pin = field(ui, "link-pin", &mut links.pin, "1234");
        let has_address = !links.address.trim().is_empty();
        let first = if has_address { pin } else { address };
        // Once: the other can be typed over too.
        if let Some(first) = first.filter(|_| ui.memory(|m| m.focused().is_none())) {
            first.request_focus();
        }
        // Room for it is kept, so the box doesn't grow.
        dialog::tip(ui, 1, |ui| match joining.wrong {
            Some((why, n)) => {
                let args = [("n", n.into())];
                ui.colored_label(theme::WARNING, i18n.t_args(why, &args));
            }
            None if !is_idle => {
                ui.colored_label(theme::TEXT2, t("link-connecting"));
            }
            None => {}
        });
        let has_pin = !links.pin.trim().is_empty();
        Buttons::new(t("close"), Answer::Cancel)
            .main(
                t("link-connect"),
                Answer::Go,
                is_idle && has_address && has_pin,
            )
            .then(t("cancel"), Answer::Cancel)
    })
}

/// Paints what Seraphim shows in the screen `o`, on its `glass`; `false` if it didn't join here.
pub fn paint(
    (links, pictures, i18n): (&mut Links, &mut Pictures, &I18n),
    painter: &egui::Painter,
    map: &Map,
    o: &Object,
    glass: Glass,
) -> bool {
    let Some(id) = o.traits.joined else {
        return false;
    };
    let ctx = painter.ctx();
    let Some(live) = links.live(ctx, id) else {
        return false;
    };
    let glass = glass.upright();
    let size = glass.size;
    let brush = Brush::new(painter, map, o, glass);
    let all = Bounds::of(pt(0.0, 0.0), size);
    let shared = Arc::clone(&live.shared);
    let seen = shared.seen();
    let place = show::corners;
    brush.fill(place(all), all, egui::Color32::BLACK);
    let show = &seen.told.show;
    let screen = show.watched();
    let is_known = (1..=show::VERSION).contains(&show.version);
    let screen = screen.filter(|_| seen.stands == Stands::Shown && is_known);
    let Some(screen) = screen else {
        let words = if show.version > show::VERSION {
            "link-newer"
        } else if seen.stands == Stands::Shown && is_known {
            "link-nothing"
        } else {
            seen.stands.words()
        };
        let high = size.x.min(size.y) * WORDS;
        let middle = Bounds::of(
            pt(0.0, (size.y - high) / 2.0),
            pt(size.x, (size.y + high) / 2.0),
        );
        brush.text(&i18n.t(words), place(middle), all, Set::Line, theme::TEXT2);
        return true;
    };
    let placed = screen.placed(size);
    let ms = now_ms().saturating_add(seen.ahead_ms);
    let now = Now::new(ms.div_euclid(1000), show.utc_offset_secs);
    if screen.ticks() {
        let left = 1000 - ms.rem_euclid(1000);
        ctx.request_repaint_after(Duration::from_millis(left.unsigned_abs() + 5));
    }
    let its = pt(f64::from(screen.width), f64::from(screen.height));
    let Some(shown) = Bounds::around([placed.at(pt(0.0, 0.0)), placed.at(its)]) else {
        return true;
    };
    let shown = Bounds::of(
        pt(shown.min.x.max(0.0), shown.min.y.max(0.0)),
        pt(shown.max.x.min(size.x), shown.max.y.min(size.y)),
    );
    for piece in screen.pieces(now, show.cues, &i18n.t("link-paused")) {
        match piece {
            Piece::Fill(b, color) => {
                brush.fill(place(b).map(|p| placed.at(p)), shown, theme::color(color));
            }
            Piece::Text {
                text,
                at,
                set,
                color,
            } => {
                let at = place(at).map(|p| placed.at(p));
                brush.text(&text, at, shown, set, theme::color(color));
            }
            Piece::Mark(mark, at, color) => {
                let icon = match mark {
                    show::Mark::Bell => Icon::Notification,
                    show::Mark::Bells => Icon::NotificationNew,
                };
                let at = place(at).map(|p| placed.at(p));
                brush.icon(icon, at, shown, theme::color(color));
            }
            Piece::Picture(source, quad) => {
                let quad = quad.map(|p| placed.at(p));
                let px = brush.px(quad);
                let texture = match &source {
                    Source::Still(name) => seen.stills.get(name).and_then(|(id, data)| {
                        pictures.texture(ctx, (*id, false), data, px, false)
                    }),
                    Source::Desktop(name) => {
                        let still = seen.desktop.as_ref().filter(|(of, ..)| of == name);
                        let texture = still.and_then(|(_, _, (id, data))| {
                            pictures.texture(ctx, (*id, false), data, px, false)
                        });
                        if texture.is_some() {
                            live.desktop = texture;
                        }
                        live.desktop.clone()
                    }
                };
                if let Some(texture) = texture {
                    brush.picture(texture.id(), quad, shown);
                }
            }
        }
    }
    if let Some(at) = seen.revealed.filter(|at| at.elapsed() < REVEALS) {
        ctx.request_repaint_after(REVEALS.saturating_sub(at.elapsed()));
        let half = pt(size.x.min(size.y), size.x.min(size.y)) * 0.25;
        let square = Bounds::of(size * 0.5 - half, size * 0.5 + half);
        brush.fill(place(square), all, theme::ACCENT);
        let inner = Bounds::of(size * 0.5 - half * 0.5, size * 0.5 + half * 0.5);
        let black = egui::Color32::BLACK;
        brush.text(&screen.letter(), place(inner), all, Set::Capitals, black);
    }
    true
}
