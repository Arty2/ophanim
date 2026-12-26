//! Asking for a line of text: a note, a known length, a scale, an object's name.

use egui::{Align2, Area, Context, FontId, Frame, Id, Key, Order, TextEdit};
use ophanim_core::drawing::{ObjectId, Shape};
use ophanim_core::file::Document;
use ophanim_core::geom::Pt;
use ophanim_core::view::{grid_step, parse_scale};

use crate::app::App;
use crate::{canvas, theme, tray};

const WIDTH: f32 = 420.0;
const TEXT: f32 = 20.0;
/// A new note's height, pixels, or the next round number of millimetres.
const NOTE_PX: f64 = 32.0;

/// What's asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    /// A new note, with its bottom left here.
    Note(Pt),
    /// What a note says.
    Reword(ObjectId),
    /// The real length of what's `drawn` millimetres in a picture.
    Known {
        picture: ObjectId,
        drawn: f64,
    },
    Scale,
    /// The name of the selection, as an object to keep.
    ObjectName,
}

#[derive(Debug)]
pub struct Typing {
    what: What,
    text: String,
    /// What's to be named: only the Select tool keeps its selection.
    kept: Option<Document>,
    /// The last try made no sense.
    is_wrong: bool,
}

pub fn start(app: &mut App, what: What) {
    let text = match what {
        What::Reword(id) => match app.board.drawing().get(id).map(|o| &o.shape) {
            Some(Shape::Text { text, .. }) => text.clone(),
            _ => return,
        },
        _ => String::new(),
    };
    let kept = match what {
        What::ObjectName => match app.board.selection_document() {
            None => return,
            some => some,
        },
        _ => None,
    };
    app.typing = Some(Typing {
        kept,
        what,
        text,
        is_wrong: false,
    });
}

pub fn show(app: &mut App, ctx: &Context) {
    let Some(mut typing) = app.typing.take() else {
        return;
    };
    let id = match typing.what {
        What::Note(_) | What::Reword(_) => "type-note",
        What::Known { .. } => "type-known",
        What::Scale => "type-scale",
        What::ObjectName => "type-object-name",
    };
    let (enter, escape) = ctx.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
    let (mut ok, mut cancel) = (enter, escape);
    Area::new(Id::unique("typing"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            Frame::window(ui.style())
                .inner_margin(theme::PAD)
                .show(ui, |ui| {
                    ui.set_width(WIDTH);
                    ui.label(app.i18n.t(id));
                    let field = TextEdit::singleline(&mut typing.text)
                        .font(FontId::proportional(TEXT))
                        .desired_width(f32::INFINITY);
                    ui.add(field).request_focus();
                    if typing.is_wrong {
                        ui.colored_label(theme::WARNING, app.i18n.t("type-no-sense"));
                    }
                    ui.horizontal(|ui| {
                        ok |= ui.button(app.i18n.t("ok")).clicked();
                        cancel |= ui.button(app.i18n.t("cancel")).clicked();
                    });
                });
        });
    if cancel {
        return;
    }
    if ok && take(app, ctx, &typing) {
        return;
    }
    typing.is_wrong |= ok;
    app.typing = Some(typing);
}

/// Does what was typed; `false` if it makes no sense.
fn take(app: &mut App, ctx: &Context, typing: &Typing) -> bool {
    let text = typing.text.trim();
    match typing.what {
        What::Note(at) => {
            // An empty one is none.
            if !text.is_empty() {
                let high = grid_step(app.view.px_per_mm(), NOTE_PX);
                app.board
                    .add_text(text, at, high, canvas::text_ratio(ctx, text));
            }
            true
        }
        What::Reword(id) => {
            if !text.is_empty() {
                app.board.set_text(id, text, canvas::text_ratio(ctx, text));
            }
            true
        }
        What::Known { picture, drawn } => match app.board.unit.parse(text) {
            Some(real) if real > 0.0 => {
                app.board.scale_known(picture, drawn, real);
                true
            }
            _ => false,
        },
        What::Scale => match parse_scale(text) {
            Some(scale) => {
                app.set_scale(ctx, scale);
                true
            }
            None => false,
        },
        What::ObjectName => {
            let kept = typing.kept.clone().filter(|_| !text.is_empty());
            kept.is_some_and(|document| tray::keep(app, ctx, document, text))
        }
    }
}
