//! Asking for a line of text: for the drawing, or a known length.

use egui::{Context, FontId, Key, TextEdit};
use ophanim_core::drawing::{ObjectId, Shape};
use ophanim_core::geom::Pt;
use ophanim_core::view::grid_step;

use crate::app::App;
use crate::dialog::{self, Buttons};
use crate::{canvas, theme};

const TEXT: f32 = 20.0;
/// A new text's height, pixels, or the next round number of millimetres.
const TEXT_PX: f64 = 32.0;
/// The same for a 3D one, whose outlines would run into each other.
const TEXT_3D_PX: f64 = 120.0;

/// What's asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    /// A new text, with its bottom left here.
    Text { at: Pt, is_3d: bool },
    /// What a text says.
    Reword(ObjectId),
    /// The real length of what's `drawn` millimetres in a picture.
    Known { picture: ObjectId, drawn: f64 },
}

#[derive(Debug)]
pub struct Typing {
    what: What,
    text: String,
    /// The last try made no sense.
    is_wrong: bool,
}

pub fn start(app: &mut App, what: What) {
    let text = match what {
        What::Reword(id) => match app.board.drawing().get(id).map(|o| &o.shape) {
            Some(Shape::Text { text, .. }) => text.clone(),
            Some(Shape::Model(model)) => match model.text() {
                Some(text) => text.to_owned(),
                None => return,
            },
            _ => return,
        },
        _ => String::new(),
    };
    app.typing = Some(Typing {
        what,
        text,
        is_wrong: false,
    });
}

pub fn show(app: &mut App, ctx: &Context) {
    let Some(mut typing) = app.typing.take() else {
        return;
    };
    let (id, example) = match typing.what {
        What::Text { .. } | What::Reword(_) => ("type-note", ""),
        What::Known { .. } => ("type-known", "2.4 m"),
    };
    let escape = ctx.input(|i| i.key_pressed(Key::Escape));
    let t = |id| app.i18n.t(id);
    let answer = dialog::show(ctx, "typing", &t(id), dialog::SMALL, |ui| {
        let field = TextEdit::singleline(&mut typing.text)
            .font(FontId::proportional(TEXT))
            .hint_text(egui::RichText::new(example).size(TEXT))
            .desired_width(f32::INFINITY);
        ui.add(field).request_focus();
        if typing.is_wrong {
            ui.colored_label(theme::WARNING, t("type-no-sense"));
        }
        Buttons::new(t("close"), false)
            .main(t("ok"), true, true)
            .then(t("cancel"), false)
    });
    let (ok, cancel) = (answer == Some(true), escape || answer == Some(false));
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
        What::Text { at, is_3d } => {
            // An empty one is none.
            if !text.is_empty() {
                let least = if is_3d { TEXT_3D_PX } else { TEXT_PX };
                let high = grid_step(app.view.px_per_mm(), least);
                if is_3d {
                    app.board.add_text_3d(text, at, high);
                } else {
                    let ratio = canvas::text_ratio(ctx, text);
                    app.board.add_text(text, at, high, ratio);
                }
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
    }
}
