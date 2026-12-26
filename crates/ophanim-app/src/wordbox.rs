//! The box of words: write what should appear or happen, and it does.

use std::time::{Duration, Instant};

use egui::{Align2, Area, Color32, Context, CornerRadius, FontId, Frame, Id, Key, Order, Stroke};
use egui::{Button, Margin, RichText, TextEdit, Ui};
use ophanim_core::catalog::{Group, THINGS};
use ophanim_core::drawing::Rgb;
use ophanim_core::geom::{Pt, pt};
use ophanim_core::words::{self, Deed, What, Wish};

use crate::app::{App, Command};
use crate::{happening, playing, theme, tray};

const WIDTH: f32 = 640.0;
const TEXT: f32 = 40.0;
const MATCH: f32 = 22.0;
const LETTER: f32 = 24.0;
/// How long an unknown word shakes the box, and how far, points.
const SHAKES: Duration = Duration::from_millis(400);
const SHAKE: f32 = 12.0;
/// The words used last that are offered.
const RECENT: usize = 8;
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
/// Several things stand this far apart, of their own width.
const APART: f64 = 1.15;

#[derive(Debug, Default)]
pub struct WordBox {
    text: String,
    /// When the last word wasn't known.
    shaken: Option<Instant>,
    /// The nearest one there is.
    offer: Option<String>,
    /// All words are listed.
    lists: bool,
    /// The pass it was opened in, whose click isn't one elsewhere.
    opened: u64,
}

pub fn toggle(app: &mut App, ctx: &Context) {
    if app.words.take().is_none() {
        app.board.cancel();
        app.panel = None;
        app.tray.look(ctx, app.folder());
        app.words = Some(WordBox {
            opened: ctx.cumulative_pass_nr(),
            ..WordBox::default()
        });
    }
}

pub fn show(app: &mut App, ctx: &Context) {
    let Some(mut b) = app.words.take() else {
        return;
    };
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
    let mut said = enter.then(|| b.text.clone());
    let wide = WIDTH.min(ctx.content_rect().width() - 32.0);
    let area = Area::new(Id::unique("words"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [by, 0.0])
        .show(ctx, |ui| {
            Frame::new()
                .fill(theme::CANVAS)
                .stroke(Stroke::new(1.0, theme::DIAL))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(wide);
                    ui.vertical_centered(|ui| {
                        write(ui, &mut b);
                        said = said.take().or(offered(app, ui, &b, &found));
                        letters(app, ui, &mut b);
                        if b.lists {
                            lists(ui, &own, &mut said);
                        }
                    });
                });
        });
    // A click elsewhere closes it, but not the one that opened it.
    let elsewhere = b.opened != ctx.cumulative_pass_nr()
        && ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .pointer_latest_pos()
            .is_some_and(|p| !area.response.rect.contains(p));
    if elsewhere {
        return;
    }
    if let Some(text) = said {
        say(app, ctx, b, &text, &own);
    } else {
        app.words = Some(b);
    }
}

fn write(ui: &mut Ui, b: &mut WordBox) {
    let field = TextEdit::singleline(&mut b.text)
        .font(FontId::proportional(TEXT))
        .align(Align2::CENTER_CENTER)
        .frame(Frame::NONE)
        .desired_width(f32::INFINITY);
    let field = ui.add(field);
    // Letters clicked below go on at its end.
    if !field.has_focus() {
        field.request_focus();
    }
    if field.changed() {
        b.offer = None;
    }
}

/// The matches, the nearest word to an unknown one, or the words used last.
fn offered(app: &App, ui: &mut Ui, b: &WordBox, found: &[String]) -> Option<String> {
    let mut said = None;
    let mut word = |ui: &mut Ui, text: &str| {
        let label = RichText::new(text).size(MATCH).color(theme::TEXT2);
        if ui.add(Button::new(label).frame(false)).clicked() {
            said = Some(text.to_owned());
        }
    };
    ui.horizontal_wrapped(|ui| {
        if let Some(offer) = &b.offer {
            word(ui, offer);
        } else if b.text.trim().is_empty() {
            for text in &app.recent_words {
                word(ui, text);
            }
            if app.recent_words.is_empty() {
                ui.colored_label(theme::TEXT2, app.i18n.t("words-hint"));
            }
        } else {
            for text in found {
                word(ui, text);
            }
        }
    });
    said
}

/// To write without a keyboard: large enough to point at from afar.
fn letters(app: &App, ui: &mut Ui, b: &mut WordBox) {
    ui.add_space(8.0);
    ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
    ui.spacing_mut().button_padding = egui::vec2(7.0, 4.0);
    ui.horizontal_wrapped(|ui| {
        let key = |ui: &mut Ui, text: String| {
            let label = RichText::new(text).size(LETTER).color(theme::TEXT2);
            ui.add(Button::new(label).fill(Color32::TRANSPARENT))
                .clicked()
        };
        for letter in LETTERS.chars() {
            if key(ui, letter.to_string()) {
                b.text.push(letter);
                b.offer = None;
            }
        }
        if key(ui, app.i18n.t("word-space")) {
            b.text.push(' ');
        }
        if key(ui, app.i18n.t("word-erase")) {
            b.text.pop();
            b.offer = None;
        }
    });
}

fn lists(ui: &mut Ui, own: &[String], said: &mut Option<String>) {
    ui.separator();
    for list in words::list(own) {
        ui.horizontal_wrapped(|ui| {
            for text in list {
                let label = RichText::new(&text).size(14.0).color(theme::TEXT2);
                if ui.add(Button::new(label).frame(false)).clicked() {
                    *said = Some(text);
                }
            }
        });
        ui.add_space(6.0);
    }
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
        } => happening::toggle(app, kind, strength, stays),
        Wish::Stop => {
            happening::stop(app);
            if app.playing.is_some() {
                app.run(ctx, Command::Play);
            }
        }
        Wish::Scale(scale) => app.set_scale(ctx, scale),
        Wish::Do(deed) => app.run(ctx, command(deed)),
    }
}

fn command(deed: Deed) -> Command {
    match deed {
        Deed::Grid => Command::Grid,
        Deed::Snap => Command::Snap,
        Deed::Sizes => Command::Sizes,
        Deed::Areas => Command::Areas,
        Deed::Squares => Command::Squares,
        Deed::Clear => Command::Clear,
        Deed::Undo => Command::Undo,
        Deed::Redo => Command::Redo,
        Deed::NewVersion => Command::AddVersion,
        Deed::FullScreen => Command::FullScreen,
        Deed::AllDisplays => Command::AllDisplays,
        Deed::Play => Command::Play,
        Deed::Save => Command::Save,
        Deed::Open => Command::Open(None),
        Deed::New => Command::New,
        Deed::Export => Command::Panel(crate::panels::Panel::Export),
        Deed::Tray => Command::Panel(crate::panels::Panel::Tray),
        Deed::Measure => Command::Tool(ophanim_core::board::Tool::Measure),
        Deed::Calibrate => Command::Calibrate,
        Deed::CheckCard => Command::Card,
        Deed::Remote => Command::Panel(crate::panels::Panel::Remote),
        Deed::Background => Command::Panel(crate::panels::Panel::Background),
        Deed::Plan => Command::Plan,
        Deed::Units => Command::Units,
        Deed::HandDrawn => Command::NextHand,
        Deed::SelectAll => Command::SelectAll,
        Deed::Help => Command::Panel(crate::panels::Panel::Guide),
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
            let objects = thing.placed(Pt::default(), size);
            // On a wall they stand on the floor, but for what's to play with: that can fall.
            let stands = match thing.group {
                Group::Wall => thing.id != "thing-window",
                Group::Play => at.y > -STANDS,
                Group::Plan => false,
            };
            let at = if stands && !app.board.plan {
                pt(at.x, 0.0)
            } else {
                at
            };
            let style = color.map(|color| ophanim_core::drawing::Style {
                color,
                ..app.board.style
            });
            let objects = objects.into_iter().map(|(s, t)| (s, t, style)).collect();
            let stamp = ophanim_core::board::Stamp {
                objects,
                ..Default::default()
            };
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
    let wide = stamp.width() * APART;
    let first = at.x - wide * (count as f64 - 1.0) / 2.0;
    let places: Vec<Pt> = (0..count)
        .map(|i| pt(first + wide * i as f64, at.y))
        .collect();
    let was = app.playing.take();
    app.board.insert(stamp, &places);
    if let Some(was) = was {
        playing::start(app, ctx, was.walker());
    }
}
