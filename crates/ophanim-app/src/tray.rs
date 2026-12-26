//! The tray: ready-made objects, Ophanim's and the user's own, to place with a click.
//!
//! The user's are files in two folders, `assets\objects` beside the app and `objects` in the
//! data folder: drawings, SVGs and pictures. Their names are what they're called, and a
//! `.toml` file of the same name can say more ([`About`]).

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use egui::{Context, Label, ScrollArea, Sense, Shape as Paint, Stroke, Ui, vec2};
use ophanim_core::about::{About, LARGEST};
use ophanim_core::board::{Stamp, Tool};
use ophanim_core::catalog::{Group, THINGS, Thing};
use ophanim_core::drawing::Shape;
use ophanim_core::file;
use ophanim_core::geom::{Bounds, Pt, pt};
use ophanim_core::picture::Pictures;
use ophanim_core::units::Unit;

use crate::app::App;
use crate::dialog::{self, Buttons};
use crate::files::stem;
use crate::icons::Icon;
use crate::panels::Press;
use crate::pictures::{Read, is_drawing};
use crate::{theme, wordbox};

const FOLDER: &str = "objects";
/// How often the folders are looked into while the tray is open.
const EVERY: Duration = Duration::from_secs(2);
/// The most of the user's objects.
const MOST: usize = 500;
/// The kinds of files that are objects.
const KINDS: [&str; 8] = ["ophanim", "svg", "png", "jpg", "jpeg", "gif", "webp", "bmp"];
/// The height of a picture that doesn't say, millimetres.
const HEIGHT: f64 = 500.0;
/// Points for a millimetre: a car is some 140 wide, a cat can still be told.
const SCALE: f32 = 0.034;
/// Room around a thing, and under it for its name.
const AROUND: f32 = 8.0;
const UNDER: f32 = 20.0;
const NAME: f32 = 13.0;
/// Between the groups.
const BETWEEN: f32 = 24.0;
/// As many names of the user's own objects in a column: about as high as the pictures.
const NAMES_HIGH: usize = 5;

/// One of the user's objects.
#[derive(Debug, Clone, PartialEq)]
struct Own {
    name: String,
    /// The folder it's in, within the objects'.
    group: Option<String>,
    /// From its name, millimetres.
    height: Option<f64>,
    path: PathBuf,
    /// What the file beside it says.
    about: About,
}

/// Where one of the user's objects should appear, once it's read.
#[derive(Debug, Clone, Copy)]
pub struct Wanted {
    pub at: Pt,
    pub count: usize,
    pub size: Option<(f64, Option<f64>)>,
}

/// An object being read, to be held or to appear.
#[derive(Debug)]
pub struct Fetch {
    own: Own,
    wanted: Option<Wanted>,
    /// Another object was chosen in the meantime.
    is_late: bool,
    /// The tool in hand when it was chosen.
    tool: Tool,
    /// The drawing, for the ones that are. Pictures come from `pictures.rs`.
    drawing: Option<Receiver<Result<file::Document, file::OpenError>>>,
}

#[derive(Debug, Default)]
pub struct Tray {
    /// Whether it shows things from above; as the drawing does, until it's said.
    pub is_top: Option<bool>,
    own: Vec<Own>,
    job: Option<Receiver<Vec<Own>>>,
    looked: Option<Instant>,
    fetches: Vec<Fetch>,
    saving: Option<Receiver<std::io::Result<()>>>,
}

/// A size at the end of a name: `poster 700mm`.
fn split_name(name: &str) -> (String, Option<f64>) {
    let is_size = |text: &str| {
        // With its unit, or `chair 2` would be 2 mm high.
        let has_unit = text.ends_with(|c: char| c.is_ascii_alphabetic());
        let starts = text.starts_with(|c: char| c.is_ascii_digit());
        (has_unit && starts)
            .then(|| Unit::Mm.parse(text))
            .flatten()
            .filter(|mm| *mm > 0.0)
    };
    match name.rsplit_once(' ') {
        Some((rest, last)) if is_size(last).is_some() => (rest.trim().to_owned(), is_size(last)),
        _ => (name.to_owned(), None),
    }
}

/// What the file beside an object says, if there's one.
fn about(path: &Path) -> About {
    let path = path.with_extension("toml");
    let Ok(file) = std::fs::File::open(&path) else {
        return About::default();
    };
    let mut text = String::new();
    let read = file.take(LARGEST).read_to_string(&mut text);
    let about = read
        .map_err(|e| e.to_string())
        .and_then(|_| About::read(&text).map_err(|e| e.message().to_owned()));
    about.unwrap_or_else(|why| {
        tracing::warn!("a file beside an object: {why}");
        About::default()
    })
}

/// The objects in `folder` and the folders right in it.
fn find(folder: &Path) -> Vec<Own> {
    let files = |folder: &Path| -> Vec<PathBuf> {
        let entries = std::fs::read_dir(folder).into_iter().flatten();
        entries.flatten().map(|e| e.path()).take(MOST).collect()
    };
    let own = |path: PathBuf, group: Option<String>| {
        let kind = path.extension()?.to_str()?.to_ascii_lowercase();
        if !KINDS.contains(&kind.as_str()) {
            return None;
        }
        let (name, height) = split_name(&stem(&path));
        Some(Own {
            name,
            group,
            height,
            about: about(&path),
            path,
        })
    };
    let mut found = Vec::new();
    for path in files(folder) {
        if path.is_dir() {
            let group = stem(&path);
            let inside = files(&path).into_iter();
            found.extend(inside.filter_map(|p| own(p, Some(group.clone()))));
        } else {
            found.extend(own(path, None));
        }
    }
    found.sort_by(|a, b| (&a.group, &a.name).cmp(&(&b.group, &b.name)));
    found.truncate(MOST);
    found
}

impl Tray {
    /// What's still being read for the hand isn't wanted there any more.
    fn choose_another(&mut self) {
        let held = self.fetches.iter_mut().filter(|f| f.wanted.is_none());
        held.for_each(|f| f.is_late = true);
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    /// Every word for the user's objects: their names, then their other words.
    pub fn names(&self) -> Vec<String> {
        self.words().map(|(word, _)| word.to_owned()).collect()
    }

    fn words(&self) -> impl Iterator<Item = (&str, &Own)> {
        let names = self.own.iter().map(|o| (o.name.as_str(), o));
        let others = self.own.iter();
        let others = others.flat_map(|o| o.about.words.iter().map(move |w| (w.as_str(), o)));
        names.chain(others)
    }

    /// Looks into the folders, on a thread.
    pub fn look(&mut self, ctx: &Context, data: Option<PathBuf>) {
        if self.job.is_some() || self.looked.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        self.looked = Some(Instant::now());
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let beside = std::env::current_exe().ok();
            let beside = beside.and_then(|exe| Some(exe.parent()?.join("assets").join(FOLDER)));
            let mine = data.map(|d| d.join(FOLDER));
            let all = mine.into_iter().chain(beside);
            // Fails only if the app is gone.
            let _ = tx.send(all.flat_map(|folder| find(&folder)).collect());
            ctx.request_repaint();
        });
        self.job = Some(rx);
    }

    fn poll(&mut self) {
        let Some(job) = &self.job else {
            return;
        };
        match job.try_recv() {
            Ok(own) => self.own = own,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {}
        }
        self.job = None;
    }
}

/// Holds what was read, and tells how saving went. Call it each frame.
pub fn poll(app: &mut App, ctx: &Context) {
    app.tray.poll();
    if let Some(saving) = &app.tray.saving {
        match saving.try_recv() {
            Err(TryRecvError::Empty) => {}
            end => {
                app.tray.saving = None;
                // New ones show at once.
                app.tray.looked = None;
                app.tray.look(ctx, app.folder());
                if let Ok(Err(e)) = end {
                    tracing::warn!("keeping an object: {e}");
                    app.failed_writing("object-not-saved");
                }
            }
        }
    }
    // Not in the middle of a stroke.
    if app.board.is_dragging() {
        return;
    }
    let ready = |(i, f): (usize, &Fetch)| Some((i, f.drawing.as_ref()?.try_recv().ok()?));
    let Some((i, result)) = app.tray.fetches.iter().enumerate().find_map(ready) else {
        return;
    };
    let fetch = app.tray.fetches.remove(i);
    match result {
        Ok(document) => {
            let stamp = Stamp::of(document);
            let stamp = match fetch.own.height {
                Some(height) => stamp.tall(height),
                None => stamp,
            };
            hold(app, ctx, stamp, &fetch);
        }
        Err(e) => {
            tracing::warn!("reading an object: {e}");
            app.message = Some(app.open_message(&fetch.own.path, &e));
        }
    }
}

/// Reads one of the user's objects, on a thread.
fn fetch(app: &mut App, ctx: &Context, own: Own, wanted: Option<Wanted>) {
    let path = own.path.clone();
    let drawing = if is_drawing(&path) {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // Fails only if it's no longer wanted.
            let _ = tx.send(file::open(&path));
            ctx.request_repaint();
        });
        Some(rx)
    } else {
        app.pictures.read([path]);
        None
    };
    if wanted.is_none() {
        // The hand holds one.
        app.tray.choose_another();
    }
    app.tray.fetches.push(Fetch {
        own,
        wanted,
        is_late: false,
        tool: app.board.tool(),
        drawing,
    });
}

/// Has the user's object with the word `i` appear.
pub fn appear(app: &mut App, ctx: &Context, i: usize, wanted: Wanted) {
    let own = app.tray.words().nth(i).map(|(_, own)| own.clone());
    if let Some(own) = own {
        let mut wanted = wanted;
        if own.about.floor && !app.board.plan {
            wanted.at.y = 0.0;
        }
        fetch(app, ctx, own, Some(wanted));
    }
}

/// Forgets that a picture was being read for the tray, if it was.
pub fn forget(app: &mut App, path: &Path) -> Option<Fetch> {
    let fetches = &mut app.tray.fetches;
    let i = fetches
        .iter()
        .position(|f| f.drawing.is_none() && f.own.path == path)?;
    Some(fetches.remove(i))
}

/// Takes a picture that was read for the tray; gives it back if it wasn't.
pub fn take_picture(app: &mut App, ctx: &Context, path: &Path, read: Read) -> Option<Read> {
    let Some(fetch) = forget(app, path) else {
        return Some(read);
    };
    let [w, h] = read.about.size;
    let size = match (fetch.own.height, read.about.real) {
        (None, Some([w, h])) => pt(w, h),
        (height, _) => pt(w / h, 1.0) * height.unwrap_or(HEIGHT),
    };
    let mut pictures = Pictures::default();
    let picture = pictures.add(read.data);
    let shape = Shape::Picture {
        picture,
        a: pt(-size.x / 2.0, -size.y),
        b: pt(size.x / 2.0, 0.0),
        turn: 0.0,
        mirrored: false,
        inverted: read.about.inverted,
    };
    let stamp = Stamp::of_picture(shape, pictures);
    hold(app, ctx, stamp, &fetch);
    None
}

/// It's ready: in the hand, or where it was wanted.
fn hold(app: &mut App, ctx: &Context, stamp: Stamp, fetch: &Fetch) {
    let stamp = fetch.own.about.applied(stamp);
    let Some(wanted) = fetch.wanted else {
        if fetch.is_late || fetch.tool != app.board.tool() {
            return;
        }
        app.board.stamp = stamp;
        app.board.set_tool(Tool::Stamp);
        return;
    };
    let stamp = match wanted.size {
        Some((w, h)) => stamp.sized(w, h),
        None => stamp,
    };
    wordbox::put(app, ctx, stamp, wanted.at, wanted.count);
}

/// Keeps a drawing as an object with this name; `false` if there's nowhere to.
pub fn keep(app: &mut App, ctx: &Context, document: file::Document, name: &str) -> bool {
    let Some(data) = app.folder() else {
        return false;
    };
    let Some(name) = file_name(name) else {
        return false;
    };
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let save = || {
            let folder = data.join(FOLDER);
            std::fs::create_dir_all(&folder)?;
            // Never in place of another.
            let path = (1..)
                .map(|i| match i {
                    1 => name.clone(),
                    _ => format!("{name} {i}"),
                })
                .map(|name| folder.join(format!("{name}.{}", file::EXTENSION)))
                .find(|path| !path.exists());
            file::save(&document, &path.ok_or(std::io::ErrorKind::AlreadyExists)?)
        };
        // Fails only if the app is gone.
        let _ = tx.send(save());
        ctx.request_repaint();
    });
    app.tray.saving = Some(rx);
    true
}

/// A name that a file can have on Windows; `None` if nothing's left of it.
fn file_name(name: &str) -> Option<String> {
    let kept = |c: &char| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c);
    let name: String = name.chars().filter(kept).take(80).collect();
    let name = name.trim().trim_end_matches('.').trim().to_owned();
    // Windows' own names for devices, whatever follows the dot.
    let first = name.split('.').next().unwrap_or_default().trim_end();
    let first = first.to_ascii_lowercase();
    let numbered = |of: &str| {
        let rest = first.strip_prefix(of);
        rest.is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
    };
    let is_device = ["con", "prn", "aux", "nul"].contains(&first.as_str())
        || numbered("com")
        || numbered("lpt");
    (!name.is_empty() && !is_device).then_some(name)
}

/// Shows the folder of the user's objects in Windows' file manager.
pub fn open_folder(app: &mut App) {
    let Some(folder) = app.folder().map(|d| d.join(FOLDER)) else {
        return;
    };
    let shown = std::fs::create_dir_all(&folder).and_then(|()| {
        // By its full path: nothing else of that name is started.
        let program = match std::env::var_os("SystemRoot") {
            Some(windows) if cfg!(windows) => PathBuf::from(windows).join("explorer.exe"),
            _ => PathBuf::from("xdg-open"),
        };
        std::process::Command::new(program).arg(&folder).spawn()
    });
    if let Err(e) = shown {
        tracing::warn!("showing the objects' folder: {e}");
    }
}

/// A number that's another each time, to begin with.
pub fn any_number() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap_or_default().subsec_nanos().into()
}

/// What's in the panel.
pub fn panel(app: &mut App, ui: &mut Ui) -> Buttons<Press> {
    let ctx = ui.ctx().clone();
    app.tray.look(&ctx, app.folder());
    ctx.request_repaint_after(EVERY);
    let mut thing = None;
    let mut own = None;
    let is_top = app.tray.is_top.unwrap_or(app.board.plan);
    dialog::corner(ui, |ui| {
        let size = egui::Vec2::splat(dialog::CLOSE);
        if dialog::icon(ui, size, Icon::Close, theme::TEXT, &app.i18n.t("close")) {
            app.panel = None;
        }
    });
    let [front, toys] = [Group::Wall, Group::Play].map(|group| {
        let mut things: Vec<_> = THINGS.iter().filter(|t| t.group == group).collect();
        // From the smallest to the largest.
        things.sort_by_cached_key(|t| t.longest().round() as u64);
        things
    });
    // The same things from above are at the same places in the row.
    let above = |things: &[&'static Thing]| -> Vec<_> {
        things.iter().filter_map(|t| t.from_above()).collect()
    };
    let (top, toys_above) = (above(&front), above(&toys));
    let [front, toys, top, toys_above] =
        [front, toys, top, toys_above].map(|things| cells(app, ui, &things));
    // Of both views, so that the box keeps its size.
    let highest = front.iter().chain(&top).chain(&toys).chain(&toys_above);
    let highest = highest.map(|c| c.high).fold(0.0, f32::max);
    let shelves = if is_top {
        vec![(None, top), (Some("group-play"), toys_above)]
    } else {
        vec![(None, front), (Some("group-play"), toys)]
    };
    // The wheel goes along it, without Shift too.
    ui.style_mut().always_scroll_the_only_direction = true;
    ScrollArea::horizontal().id_salt(is_top).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = BETWEEN;
            if !app.tray.own.is_empty() {
                ui.vertical(|ui| {
                    ui.add(Label::new(app.i18n.t("group-own")).extend());
                    own = names(ui, &app.tray.own);
                });
            }
            for (id, cells) in &shelves {
                ui.vertical(|ui| {
                    // On one line, also where it starts beyond the edge.
                    let name = id.map_or_else(|| " ".to_owned(), |id| app.i18n.t(id));
                    ui.add(Label::new(name).extend());
                    thing = shelf(ui, cells, highest).or(thing);
                });
            }
        });
        // Room for the bar.
        ui.add_space(12.0);
    });
    if let Some(thing) = thing {
        app.tray.choose_another();
        app.board.stamp = Stamp::of_thing(thing, None, None, any_number());
        app.board.set_tool(Tool::Stamp);
        app.panel = None;
    }
    if let Some(own) = own {
        fetch(app, &ctx, own, None);
        app.panel = None;
    }
    Buttons::new()
        .apart(app.i18n.t("open-objects-folder"), Press::OpenFolder)
        .pick(
            app.i18n.t("group-wall"),
            Press::View { is_top: false },
            !is_top,
        )
        .pick(
            app.i18n.t("group-plan"),
            Press::View { is_top: true },
            is_top,
        )
}

/// The names of the user's own objects, in columns. Gives the one clicked.
fn names(ui: &mut Ui, own: &[Own]) -> Option<Own> {
    let mut clicked = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for column in own.chunks(NAMES_HIGH) {
            ui.vertical(|ui| {
                for o in column {
                    let name = match &o.group {
                        Some(group) => format!("{group} / {}", o.name),
                        None => o.name.clone(),
                    };
                    let name = egui::Button::new(name).wrap_mode(egui::TextWrapMode::Extend);
                    if ui.add(name).clicked() {
                        clicked = Some(o.clone());
                    }
                }
            });
        }
    });
    clicked
}

/// The things with their pictures' sizes, all at one scale, so that they show how large they
/// are beside each other.
fn cells(app: &App, ui: &Ui, things: &[&'static Thing]) -> Vec<Cell> {
    let font = egui::FontId::proportional(NAME);
    let cell = |thing: &&'static Thing| {
        let lines = thing.lines();
        let bounds = Bounds::around(lines.iter().flatten().copied())?;
        let name = app.i18n.t(thing.id);
        let name = ui
            .painter()
            .layout_no_wrap(name, font.clone(), egui::Color32::PLACEHOLDER);
        let size = vec2(bounds.width() as f32, bounds.height() as f32) * SCALE;
        let wide = size.x.max(name.size().x) + 2.0 * AROUND;
        Some(Cell {
            thing,
            lines,
            bounds,
            name,
            high: size.y,
            wide,
        })
    };
    things.iter().filter_map(cell).collect()
}

/// A row of things on the floor, as high as the `highest` of all. Gives the one clicked.
fn shelf(ui: &mut Ui, cells: &[Cell], highest: f32) -> Option<&'static Thing> {
    let high = highest + 2.0 * AROUND + UNDER;
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for c in cells {
            if cell(ui, c, high) {
                clicked = Some(c.thing);
            }
        }
    });
    clicked
}

/// A thing with its place in a row.
struct Cell {
    thing: &'static Thing,
    lines: Vec<Vec<Pt>>,
    bounds: Bounds,
    name: std::sync::Arc<egui::Galley>,
    /// The picture's height and the cell's width.
    high: f32,
    wide: f32,
}

fn cell(ui: &mut Ui, c: &Cell, high: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(c.wide, high), Sense::click());
    let painter = ui.painter();
    // The thing itself is lit, not the place around it.
    let (shape, name) = if resp.hovered() {
        (theme::ACCENT, theme::ACCENT)
    } else {
        (theme::DIAL, theme::TEXT2)
    };
    let floor = rect.center_bottom() - vec2(0.0, AROUND + UNDER);
    let foot = pt(c.bounds.center().x, c.bounds.max.y);
    let line = Stroke::new(1.0, shape);
    for points in &c.lines {
        let at = |p: &Pt| {
            let v = *p - foot;
            floor + vec2(v.x as f32, v.y as f32) * SCALE
        };
        painter.add(Paint::line(points.iter().map(at).collect(), line));
    }
    let left = floor + vec2(-c.name.size().x / 2.0, UNDER - c.name.size().y);
    painter.galley(left, std::sync::Arc::clone(&c.name), name);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, c.name.text()));
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_can_end_in_a_height() {
        for (name, read) in [
            ("poster 700mm", ("poster", Some(700.0))),
            ("wide poster 1.2m", ("wide poster", Some(1200.0))),
            ("chair 2", ("chair 2", None)),
            ("shelf", ("shelf", None)),
        ] {
            let (is, height) = split_name(name);
            assert_eq!((is.as_str(), height), read);
        }
    }

    #[test]
    fn names_are_ones_windows_takes() {
        assert_eq!(file_name(" my: shelf? ").as_deref(), Some("my shelf"));
        assert_eq!(file_name(r"..\..\x").as_deref(), Some("....x"));
        for bad in ["", "..", "???", "con", "COM1", "nul.txt"] {
            assert_eq!(file_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn objects_are_found_with_their_folders() {
        let folder = std::env::temp_dir().join(format!("ophanim-objects-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("mine")).unwrap();
        for name in ["door.svg", "readme.txt", "mine/poster 700mm.PNG"] {
            std::fs::write(folder.join(name), "x").unwrap();
        }
        let about = "words = [\"picture\"]\nplay = \"falls\"";
        std::fs::write(folder.join("mine/poster 700mm.toml"), about).unwrap();
        // One that makes no sense is as if it weren't there.
        std::fs::write(folder.join("door.toml"), "play = 3").unwrap();
        let found = find(&folder);
        let names: Vec<_> = found.iter().map(|o| (o.name.as_str(), o.height)).collect();
        assert_eq!(names, [("door", None), ("poster", Some(700.0))]);
        assert_eq!(found[1].group.as_deref(), Some("mine"));
        assert_eq!(found[0].about, About::default());
        let tray = Tray {
            own: found,
            ..Tray::default()
        };
        assert_eq!(tray.names(), ["door", "poster", "picture"]);
        let _ = std::fs::remove_dir_all(folder);
    }
}
