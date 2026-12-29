//! Removing the background of the selected pictures, one after the other.

use std::collections::VecDeque;
use std::sync::Arc;

use egui::Context;
use ophanim_core::drawing::ObjectId;
use ophanim_core::picture::PictureId;

use crate::app::App;
use crate::pictures::{self, Reading, Refused};

/// The pictures to go, with the objects they're removed from.
#[derive(Default)]
pub struct Cutting {
    waiting: VecDeque<(PictureId, Vec<ObjectId>)>,
    now: Option<Now>,
}

struct Now {
    picture: PictureId,
    objects: Vec<ObjectId>,
    reading: Reading<(Arc<[u8]>, bool)>,
}

impl Cutting {
    pub fn is_working(&self) -> bool {
        self.now.is_some()
    }
}

/// Starts on what's selected.
pub fn start(app: &mut App) {
    app.message = None;
    let pictures = app.board.selected_pictures();
    if pictures.is_empty() {
        app.message = Some(app.i18n.t("background-not-still"));
        return;
    }
    let objects = app.board.selection().to_vec();
    let all = pictures.into_iter().map(|p| (p, objects.clone()));
    app.cutting.waiting.extend(all);
}

/// Goes on with it. Call it each frame.
pub fn poll(app: &mut App, ctx: &Context) {
    // Not in the middle of a stroke, which would be lost.
    if app.board.is_dragging() {
        return;
    }
    if let Some(now) = app.cutting.now.take() {
        match now.reading.poll(ctx) {
            None => app.cutting.now = Some(now),
            Some(Ok((data, dark))) => {
                app.board
                    .swap_picture(&now.objects, now.picture, data, dark);
            }
            Some(Err(why)) => app.message = Some(app.i18n.t(name(why))),
        }
    }
    if app.cutting.now.is_some() {
        return;
    }
    let Some((picture, objects)) = app.cutting.waiting.pop_front() else {
        return;
    };
    let Some(data) = app.board.pictures().get(picture).map(Arc::clone) else {
        return;
    };
    match pictures::cut_out(ctx, data) {
        Ok(reading) => {
            app.cutting.now = Some(Now {
                picture,
                objects,
                reading,
            });
        }
        Err(e) => {
            tracing::warn!("removing a background: {e}");
            app.message = Some(app.i18n.t("background-failed"));
        }
    }
}

fn name(why: Refused) -> &'static str {
    match why {
        Refused::Busy => "background-busy",
        Refused::NotStill => "background-not-still",
        _ => "background-failed",
    }
}
