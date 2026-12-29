//! The box of words: write what should appear or happen, and it does.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use egui::Ui;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Align2, Area, Button, Context, FontId, Id, Key, Order, RichText, TextEdit};
use ophanim_core::catalog::{Group, THINGS};
use ophanim_core::drawing::Rgb;
use ophanim_core::events::Kind;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::speech;
use ophanim_core::words::{self, About, Deed, What, Wish};
use ophanim_win::speech::{Failed, listen};

use crate::app::{App, Command};
use crate::dialog::{self, Buttons};
use crate::icons::Icon;
use crate::keyboard::{self, Keyboard, Pressed};
use crate::{burning, canvas, happening, playing, puck, theme, tray};

const TEXT: f32 = 32.0;
const MATCH: f32 = 18.0;
/// The height of their line, points.
const OFFERS: f32 = 30.0;
/// How long an unknown word shakes the box, and how far, points.
const SHAKES: Duration = Duration::from_millis(400);
const SHAKE: f32 = 12.0;
/// The words used last that are offered.
const RECENT: usize = 8;
/// Several things stand this far apart, of their own width.
const APART: f64 = 1.15;

#[derive(Debug, Default)]
pub struct WordBox {
    text: String,
    /// When the last word wasn't known.
    shaken: Option<Instant>,
    /// The nearest one there is.
    offer: Option<String>,
    /// All words are listed, in place of the keys.
    lists: bool,
    keys: Keyboard,
    /// The text as the line of text left it.
    written: String,
    /// The microphone's on.
    hearing: Option<Hearing>,
    /// Why nothing was heard.
    trouble: Option<&'static str>,
    /// The pass it was opened in, whose click isn't one elsewhere.
    opened: u64,
}

type Heard = Result<Option<String>, Failed>;

/// Someone listening, on a thread of its own, until something's heard or this is dropped.
#[derive(Debug)]
struct Hearing {
    heard: Receiver<Heard>,
    stop: Arc<AtomicBool>,
}

impl Hearing {
    fn start(ctx: &Context, own: Vec<String>) -> Self {
        let (tx, heard) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (ctx, stopped) = (ctx.clone(), Arc::clone(&stop));
        std::thread::spawn(move || {
            let said = hear(&own, &stopped);
            // Gone if the box was closed.
            let _ = tx.send(said.map(|said| said.map(|s| speech::typed(&s, &own))));
            ctx.request_repaint();
        });
        Self { heard, stop }
    }
}

impl Drop for Hearing {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// In development, `OPHANIM_HEARS="three red balls"` is heard after a second.
fn hear(own: &[String], stop: &AtomicBool) -> Heard {
    #[cfg(debug_assertions)]
    if let Ok(said) = std::env::var("OPHANIM_HEARS") {
        std::thread::sleep(Duration::from_secs(1));
        return Ok(Some(said).filter(|s| !s.is_empty()));
    }
    listen(&speech::phrases(own), stop)
}

impl WordBox {
    /// The keys on the screen, for the remote's buttons.
    pub fn keys(&mut self) -> &mut Keyboard {
        &mut self.keys
    }

    /// Takes what was heard: it's written, and waits to be confirmed.
    fn hear(&mut self) {
        let Some(hearing) = &self.hearing else {
            return;
        };
        let heard = match hearing.heard.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(Failed::Other(0)),
            Ok(heard) => heard,
        };
        self.hearing = None;
        self.trouble = match heard {
            Ok(Some(text)) => {
                self.text = text;
                self.offer = None;
                None
            }
            Ok(None) => Some("voice-nothing"),
            Err(Failed::NoMicrophone) => Some("voice-no-microphone"),
            Err(Failed::NoEnglish) => Some("voice-no-english"),
            Err(Failed::Other(code)) => {
                tracing::warn!("listening: {code:#x}");
                Some("voice-failed")
            }
        };
    }
}

/// Opens it, with all words or with the keys to write one, or closes it.
pub fn toggle(app: &mut App, ctx: &Context, lists: bool) {
    let was = app.words.take();
    if was.is_none_or(|b| b.lists != lists) {
        app.board.cancel();
        app.panel = None;
        app.tray.look(ctx, app.folder());
        app.words = Some(WordBox {
            lists,
            opened: ctx.cumulative_pass_nr(),
            ..WordBox::default()
        });
    }
}

pub fn show(app: &mut App, ctx: &Context) {
    let Some(mut b) = app.words.take() else {
        return;
    };
    b.hear();
    let own = app.tray.names();
    let (enter, escape, tab) = ctx.input_mut(|i| {
        let mut key = |k| i.consume_key(egui::Modifiers::NONE, k);
        let tab = key(Key::Tab) || key(Key::ArrowDown);
        (key(Key::Enter), key(Key::Escape), tab)
    });
    if escape {
        return;
    }
    let found = words::matches(&b.text, &own);
    if let (true, Some(first)) = (tab, found.first()) {
        b.text.clone_from(first);
    }
    let shaking = b.shaken.filter(|t| t.elapsed() < SHAKES);
    let by = shaking.map_or(0.0, |t| {
        ctx.request_repaint();
        let part = t.elapsed().as_secs_f32() / SHAKES.as_secs_f32();
        (part * 6.0 * std::f32::consts::TAU / 2.0).sin() * SHAKE * (1.0 - part)
    });
    let mut said = None;
    let mut is_closed = false;
    let wide = if b.lists {
        dialog::WIDEST
    } else {
        dialog::LARGE
    };
    let id = Id::unique("words");
    let area = Area::new(id)
        .order(Order::Foreground)
        .anchor(
            Align2::CENTER_CENTER,
            egui::vec2(by, 0.0) + dialog::moved(ctx, id),
        )
        .show(ctx, |ui| {
            dialog::frame(ui.style()).show(ui, |ui| {
                let answer = dialog::inside(ui, &app.i18n.t("words"), wide, |ui| {
                    write(app, ui, &mut b, &own);
                    // Only now: what was typed just before Enter is in it too.
                    said = enter.then(|| b.text.clone());
                    said = said.take().or(offered(app, ui, &b, &found));
                    if b.lists {
                        said = said.take().or(lists(app, ui, &b.text, &own));
                    } else if letters(app, ui, &mut b) {
                        said = said.take().or_else(|| Some(b.text.clone()));
                    }
                    // Enter does it; there's no need for buttons.
                    Buttons::new(app.i18n.t("close"), ())
                });
                is_closed = answer.is_some();
            });
        });
    dialog::follow(ctx, id, &area.response);
    // A click elsewhere closes it, but not the one that opened it.
    let elsewhere = b.opened != ctx.cumulative_pass_nr()
        && ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .pointer_latest_pos()
            .is_some_and(|p| !area.response.rect.contains(p));
    if elsewhere || is_closed {
        return;
    }
    if let Some(text) = said {
        say(app, ctx, b, &text, &own);
    } else {
        app.words = Some(b);
    }
}

/// The height of the line of text.
fn high(ctx: &Context) -> f32 {
    let padding = ctx.global_style().spacing.button_padding.y;
    ctx.fonts_mut(|f| f.row_height(&FontId::proportional(TEXT))) + 2.0 * padding
}

/// The line of text, with the microphone in it at the right.
fn write(app: &App, ui: &mut Ui, b: &mut WordBox, own: &[String]) {
    let hint = if b.hearing.is_some() {
        "voice-listening"
    } else {
        "words-hint"
    };
    let hint = RichText::new(app.i18n.t(hint)).size(TEXT);
    let padding = ui.spacing().button_padding;
    let mut margin = egui::Margin::symmetric(padding.x as i8, padding.y as i8);
    // The text ends before the microphone.
    margin.right = high(ui.ctx()) as i8;
    let id = Id::unique("the line of words");
    // Text that came from elsewhere is gone on with at its end.
    if b.text != b.written {
        let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
        let end = CCursor::new(b.text.chars().count());
        state.cursor.set_char_range(Some(CCursorRange::one(end)));
        state.store(ui.ctx(), id);
    }
    let field = TextEdit::singleline(&mut b.text)
        .id(id)
        .font(FontId::proportional(TEXT))
        .hint_text(hint)
        .margin(margin)
        .desired_width(ui.available_width());
    let field = ui.add(field);
    b.written.clone_from(&b.text);
    if !field.has_focus() {
        field.request_focus();
    }
    if field.changed() {
        b.offer = None;
        b.trouble = None;
        // Who types doesn't speak.
        b.hearing = None;
    }
    let (icon, color) = if b.hearing.is_some() {
        (Icon::MicrophoneFilled, theme::ACCENT)
    } else {
        (Icon::Microphone, theme::TEXT)
    };
    let mut end = field.rect;
    end.min.x = end.max.x - end.height();
    // Clear of the line around the text.
    let end = end.shrink(4.0);
    let place = egui::UiBuilder::new().max_rect(end);
    let voice = app.i18n.t("voice");
    let mut place = ui.new_child(place);
    if dialog::icon(&mut place, end.size(), icon, color, &voice) {
        b.trouble = None;
        b.hearing = if b.hearing.is_some() {
            None
        } else {
            b.text.clear();
            b.offer = None;
            Some(Hearing::start(ui.ctx(), own.to_vec()))
        };
    }
}

/// The matches, the nearest word to an unknown one, or the words used last.
fn offered(app: &App, ui: &mut Ui, b: &WordBox, found: &[String]) -> Option<String> {
    let mut said = None;
    let mut word = |ui: &mut Ui, text: &str| {
        if press(ui, text, MATCH) {
            said = Some(text.to_owned());
        }
    };
    ui.horizontal_wrapped(|ui| {
        // As high without any, so that the keys under it stay where they are.
        ui.set_min_height(OFFERS);
        if let Some(trouble) = b.trouble {
            let text = RichText::new(app.i18n.t(trouble)).color(theme::WARNING);
            ui.label(text);
        } else if let Some(offer) = &b.offer {
            word(ui, offer);
        } else if b.text.trim().is_empty() {
            for text in &app.recent_words {
                word(ui, text);
            }
        } else {
            for text in found {
                word(ui, text);
            }
        }
    });
    said
}

/// To write without a keyboard. Whether Enter was clicked there.
fn letters(app: &mut App, ui: &mut Ui, b: &mut WordBox) -> bool {
    ui.add_space(8.0);
    let is_greek = app.settings.greek_keys;
    let language = if is_greek {
        "keys-greek"
    } else {
        "keys-english"
    };
    let language = app.i18n.t(language);
    match keyboard::show(ui, &mut b.keys, is_greek, &language, &mut b.text) {
        Some(Pressed::Wrote) => {
            b.offer = None;
            b.trouble = None;
            b.hearing = None;
        }
        Some(Pressed::Language) => {
            app.settings.greek_keys = !is_greek;
            app.save_settings();
        }
        Some(Pressed::Enter) => return true,
        None => {}
    }
    false
}

/// A word to press, underlined while it's pointed at.
fn press(ui: &mut Ui, text: &str, size: f32) -> bool {
    let id = ui.next_auto_id();
    let was_hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let color = if was_hovered {
        theme::TEXT
    } else {
        theme::TEXT2
    };
    let mut label = RichText::new(text).size(size).color(color);
    if was_hovered {
        label = label.underline();
    }
    let resp = ui.add(Button::new(label).frame(false));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// The part of the window's height that the lists take at most.
const LISTS: f32 = 0.6;
const LISTED: f32 = 15.0;
const HEADING: f32 = 13.0;
/// Between two words.
const BETWEEN: f32 = 6.0;

/// All words, or those with `text` in them, by what they're about, with their shortcuts.
fn lists(app: &App, ui: &mut Ui, text: &str, own: &[String]) -> Option<String> {
    let mut said = None;
    let shortcuts = crate::app::shortcuts();
    let shortcut = |word: &str| match words::wish(word, own)? {
        Wish::Do(deed) => {
            let command = command(deed);
            let found = shortcuts.iter().find(|(_, c)| *c == command);
            found.map(|(keys, _)| ui.ctx().format_shortcut(keys).replace("Comma", ","))
        }
        _ => None,
    };
    let text = text.trim().to_lowercase();
    let high = ui.ctx().content_rect().height() * LISTS;
    let groups = words::list(own, app.settings.greek_keys);
    let groups = groups.map(|(about, words)| {
        let words = words.into_iter().filter(|w| w.contains(&text));
        let words = words.map(|w| {
            let keys = shortcut(&w);
            (w, keys)
        });
        (about, words.collect::<Vec<_>>())
    });
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .min_scrolled_height(high)
        .max_height(high)
        .show(ui, |ui| {
            for (about, words) in groups.into_iter().filter(|(_, words)| !words.is_empty()) {
                let heading = app.i18n.t(match about {
                    About::Objects => "words-objects",
                    About::Actions => "words-actions",
                    About::Events => "words-events",
                    About::Colors => "words-colors",
                    About::Settings => "words-settings",
                });
                let heading = RichText::new(heading).size(HEADING);
                ui.label(heading.color(theme::TEXT));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (word, keys) in words {
                        if press(ui, &word, LISTED) {
                            said = Some(word);
                        }
                        if let Some(keys) = keys {
                            let keys = RichText::new(keys).size(HEADING);
                            ui.label(keys.color(theme::OFF));
                        }
                        ui.add_space(BETWEEN);
                    }
                });
                ui.add_space(10.0);
            }
        });
    said
}

/// Does what `text` asks for, or shakes the box.
fn say(app: &mut App, ctx: &Context, mut b: WordBox, text: &str, own: &[String]) {
    if text.trim().is_empty() {
        return;
    }
    // A beginning is enough, as letters are slow to point at.
    let known = words::wish(text, own).map(|w| (w, text.trim().to_lowercase()));
    let known = known.or_else(|| {
        let first = words::matches(text, own).into_iter().next()?;
        Some((words::wish(&first, own)?, first))
    });
    let Some((wish, word)) = known else {
        b.offer = words::nearest(text, own);
        b.shaken = Some(Instant::now());
        app.words = Some(b);
        return;
    };
    if wish == Wish::Do(Deed::Help) {
        b.lists = true;
        b.text.clear();
        app.words = Some(b);
        return;
    }
    app.recent_words.retain(|w| *w != word);
    app.recent_words.insert(0, word);
    app.recent_words.truncate(RECENT);
    match wish {
        Wish::Appear {
            what,
            count,
            color,
            size,
        } => appear(app, ctx, what, count, color, size),
        Wish::Happen {
            kind,
            strength,
            stays,
        } => {
            if kind == Kind::Fire && !burning::has_fuel(app, ctx) {
                app.message = Some(app.i18n.t("fire-nothing"));
                return;
            }
            happening::toggle(app, kind, strength, stays);
        }
        Wish::Stop => {
            happening::stop(app);
            if app.playing.is_some() {
                app.run(ctx, Command::Play);
            }
        }
        Wish::Scale(scale) => app.set_scale(ctx, scale),
        Wish::Color(color) => puck::paint_with(app, color),
        Wish::Do(deed) => match idle(app, deed) {
            Some(why) => app.message = why.map(|id| app.i18n.t(id)),
            None => app.run(ctx, command(deed)),
        },
    }
}

/// Why a word would do nothing now, by its text's id. `Some(None)` if it's already so: its
/// command would do the opposite.
fn idle(app: &App, deed: Deed) -> Option<Option<&'static str>> {
    let (is_on, _) = app.state(&command(deed));
    let selected = app.board.selection().len();
    match deed {
        Deed::NextVersion | Deed::PreviousVersion => {
            (app.board.shown().1 < 2).then_some(Some("words-one-version"))
        }
        Deed::Duplicate | Deed::Lock | Deed::Unlock if selected == 0 => {
            Some(Some("words-select-first"))
        }
        Deed::Group | Deed::Ungroup if selected < 2 => Some(Some("words-select-several")),
        Deed::Group | Deed::Lock => is_on.then_some(None),
        Deed::Ungroup | Deed::Unlock => (!is_on).then_some(None),
        _ => None,
    }
}

fn command(deed: Deed) -> Command {
    match deed {
        Deed::Grid => Command::Grid,
        Deed::Snap => Command::Snap,
        Deed::Sizes => Command::Sizes,
        Deed::Onionskin => Command::Onionskin,
        Deed::Areas => Command::Areas,
        Deed::Sectors => Command::Sectors,
        Deed::Forces => Command::Forces,
        Deed::Topology => Command::Topology,
        Deed::HiddenLines => Command::HiddenLines,
        Deed::Map => Command::Map,
        Deed::Clear => Command::Clear,
        Deed::Undo => Command::Undo,
        Deed::Redo => Command::Redo,
        Deed::NewVersion => Command::AddVersion,
        Deed::NextVersion => Command::NextVersion,
        Deed::PreviousVersion => Command::PreviousVersion,
        Deed::Duplicate => Command::Duplicate,
        Deed::Group | Deed::Ungroup => Command::Group,
        Deed::Lock | Deed::Unlock => Command::Lock,
        Deed::FullScreen => Command::FullScreen,
        Deed::AllDisplays => Command::AllDisplays,
        Deed::Play => Command::Play,
        Deed::Save => Command::Save,
        Deed::Open => Command::Open(None),
        Deed::New => Command::New,
        Deed::Export => Command::Panel(crate::panels::Panel::Export),
        Deed::Tray => Command::Panel(crate::panels::Panel::Tray),
        Deed::Measure => Command::Tool(ophanim_core::board::Tool::Measure),
        Deed::Annotate => Command::Tool(ophanim_core::board::Tool::Annotate),
        Deed::Notes => Command::Notes,
        Deed::Calibrate => Command::Calibrate,
        Deed::Paper => Command::Paper,
        Deed::Square => Command::Square,
        Deed::Remote => Command::Panel(crate::panels::Panel::Remote),
        Deed::Background => Command::Panel(crate::panels::Panel::Background),
        Deed::Plan => Command::Plan,
        Deed::Shader(shader) => Command::Shader(shader),
        Deed::Perspective => Command::Perspective,
        Deed::Units => Command::Units,
        Deed::HandDrawn => Command::NextHand,
        Deed::SelectAll => Command::SelectAll,
        Deed::Settings => Command::Panel(crate::panels::Panel::Settings),
        Deed::Help => Command::AllWords,
    }
}

type Size = Option<(f64, Option<f64>)>;

fn appear(app: &mut App, ctx: &Context, what: What, count: usize, color: Option<Rgb>, size: Size) {
    let at = app.drawing_pointer(ctx);
    match what {
        What::Thing(i) => {
            let Some(thing) = THINGS.get(i) else {
                return;
            };
            // Seen from above, that's how it's drawn.
            let view = app.board.view();
            let thing = thing.seen_from(view);
            // On a wall they stand on the floor, but for what's to play with: that can fall.
            let stands = match thing.group {
                Group::Room => true,
                Group::Play => at.y > -STANDS,
                Group::Above => false,
            };
            let at = if stands && view.is_level() {
                pt(at.x, 0.0)
            } else {
                at
            };
            let style = color.map(|color| ophanim_core::drawing::Style {
                color,
                ..app.board.style
            });
            let number = tray::any_number();
            let stamp = ophanim_core::board::Stamp::of_thing(thing, size, style, number, view);
            put(app, ctx, stamp, at, count);
        }
        What::Own(i) => tray::appear(app, ctx, i, tray::Wanted { at, count, size }),
    }
}

/// A thing to play with this near the floor stands on it, millimetres.
const STANDS: f64 = 500.0;

/// Puts so many of it side by side, about `at`. While the drawing plays, it plays again from
/// the start with them.
pub fn put(app: &mut App, ctx: &Context, stamp: ophanim_core::board::Stamp, at: Pt, count: usize) {
    let mut at = at;
    if !stamp.is_in_room() && app.look_at_wall(ctx) {
        // What was pointed at isn't there from the front.
        at.x = canvas::sight(app, ctx).center().x;
    }
    let wide = stamp.width() * APART;
    let first = at.x - wide * (count as f64 - 1.0) / 2.0;
    let places: Vec<Pt> = (0..count)
        .map(|i| pt(first + wide * i as f64, at.y))
        .collect();
    let was = app.playing.take();
    app.board.insert(stamp, &places);
    if let Some(was) = was {
        playing::start(app, ctx, was.walker());
        if was.has_second() {
            playing::join(app);
        }
    }
}
