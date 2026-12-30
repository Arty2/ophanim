//! The controls: the keyboard's keys, and the Wii Remote and a gamepad drawn with what each
//! button does. While drawing is in white, while playing in the accent's color.

use egui::{
    Align2, Color32, FontId, Frame, Key, Margin, Painter, Pos2, Rect, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use ophanim_core::geom::Pt;
use ophanim_core::pad::{Button as On, Pad};
use ophanim_core::remote::{Button as Of, Input};

use crate::i18n::I18n;
use crate::icons::Icon;
use crate::outlines::{self, Line, Outline};
use crate::theme;

/// The most of the window's height that they take.
const PART: f32 = 0.8;
/// The columns of keys, and room in them for the keys before what they do.
const COLUMNS: [f32; 2] = [184.0, 216.0];
const KEYS: [f32; 2] = [78.0, 112.0];
const BETWEEN: f32 = 12.0;
/// The pictures' size.
const REMOTE: Vec2 = vec2(344.0, 590.0);
const GAMEPAD: Vec2 = vec2(424.0, 590.0);
const TEXT: f32 = 13.0;
const SMALL: f32 = 11.0;
/// Between what a button does and what it does while playing.
const LINE: f32 = 16.0;
/// Between a button's name and what it does.
const AFTER_NAME: f32 = 6.0;

/// Groups of shortcuts: the keys of each, and what they do.
type Groups = &'static [(&'static str, &'static [(&'static str, &'static str)])];

const LEFT: Groups = &[
    (
        "keys-tools",
        &[
            ("V", "tool-select"),
            ("J", "tool-lasso"),
            ("P", "tool-pen"),
            ("X", "pen-mode"),
            ("L", "tool-line"),
            ("R", "tool-rect"),
            ("I", "tool-text"),
            ("Y", "tool-measure"),
            ("E", "tool-eraser"),
            ("Shift E", "tool-erase-whole"),
            ("[ ]", "does-width"),
            ("F", "tool-person"),
            ("T", "tool-sitting"),
            ("Z", "does-laser"),
        ],
    ),
    (
        "keys-edit",
        &[
            ("Ctrl Z", "undo"),
            ("Ctrl Y", "redo"),
            ("Ctrl D", "duplicate"),
            ("Ctrl G", "group"),
            ("Del", "delete"),
            ("← → ↑ ↓", "does-nudge"),
            ("Ctrl Shift [ ]", "does-order"),
            ("Shift L", "lock"),
            ("Shift F", "fade"),
            ("C", "add-version"),
            ("PgUp PgDn", "does-versions"),
            ("Space", "onionskin"),
        ],
    ),
    (
        "keys-size",
        &[
            ("Ctrl K", "calibrate"),
            ("K", "paper"),
            ("Shift K", "l-square"),
            ("U", "units"),
        ],
    ),
];

const RIGHT: Groups = &[
    (
        "keys-view",
        &[
            ("Ctrl Enter", "full-screen"),
            ("Ctrl Wheel", "does-zoom"),
            ("Ctrl Middle", "does-pan"),
            ("G", "grid"),
            ("N", "snap"),
            ("M", "sizes"),
            ("Shift G", "plan"),
            ("Shift R", "shader"),
            ("Shift P", "perspective"),
            ("Shift N", "forces"),
            ("Shift T", "turn-view"),
            ("H", "key-hide"),
        ],
    ),
    (
        "keys-open",
        &[
            ("Home", "key-puck"),
            ("Ctrl Shift P", "words"),
            ("O", "tray"),
            ("Ctrl E", "export"),
            ("Ctrl ,", "settings"),
            ("Ctrl W", "close"),
            ("F5", "play"),
        ],
    ),
];

/// What's written in the color of playing.
const PLAY: &str = "controls-play";

/// The remote and the gamepads as they're held now: what's pressed lights up.
#[derive(Debug, Clone, Copy, Default)]
pub struct Held {
    pub remote: Input,
    pub pad: Pad,
}

/// Whether a key is down, by the name that's on it here.
fn is_down(ui: &Ui, name: &str) -> bool {
    let keys: &[Key] = match name {
        "Ctrl" => &[Key::ControlLeft, Key::ControlRight],
        "Shift" => &[Key::ShiftLeft, Key::ShiftRight],
        "Del" => &[Key::Delete],
        "←" => &[Key::ArrowLeft],
        "→" => &[Key::ArrowRight],
        "↑" => &[Key::ArrowUp],
        "↓" => &[Key::ArrowDown],
        "Wheel" => return ui.input(|i| i.smooth_scroll_delta() != Vec2::ZERO),
        "Middle" => return ui.input(|i| i.pointer.middle_down()),
        _ => return Key::from_name(name).is_some_and(|k| ui.input(|i| i.key_down(k))),
    };
    ui.input(|i| keys.iter().any(|k| i.key_down(*k)))
}

pub fn panel(i18n: &I18n, held: &Held, ui: &mut Ui) {
    let high = ui.ctx().content_rect().height() * PART;
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .max_height(high)
        // Else it grows a little with every frame.
        .min_scrolled_height(high)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = BETWEEN;
            let columns = |ui: &mut Ui| {
                for (i, groups) in [LEFT, RIGHT].into_iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.set_width(COLUMNS[i]);
                        keys(i18n, ui, groups, KEYS[i]);
                    });
                }
            };
            let pictures = |ui: &mut Ui| {
                picture(i18n, held, ui, REMOTE, remote);
                picture(i18n, held, ui, GAMEPAD, |page| {
                    gamepad(page);
                    players(page);
                });
            };
            let all = COLUMNS[0] + COLUMNS[1] + REMOTE.x + GAMEPAD.x + 3.0 * BETWEEN;
            if ui.available_width() >= all {
                ui.horizontal_top(|ui| {
                    columns(ui);
                    pictures(ui);
                });
            } else {
                // In a narrow window the pictures go below.
                ui.horizontal_top(columns);
                ui.horizontal_top(pictures);
            }
        });
    ui.add_space(8.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (id, color) in [(PLAY, theme::ACCENT), ("controls-draw", theme::TEXT)] {
            ui.colored_label(color, i18n.t(id));
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.5, color);
            ui.add_space(12.0);
        }
    });
}

fn keys(i18n: &I18n, ui: &mut Ui, groups: Groups, wide: f32) {
    ui.spacing_mut().item_spacing.y = 1.0;
    for (title, rows) in groups {
        ui.colored_label(theme::TEXT2, i18n.t(title));
        ui.add_space(2.0);
        for (keys, id) in *rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let start = ui.cursor().min.x;
                for key in keys.split(' ') {
                    let (fill, line, color) = if is_down(ui, key) {
                        (theme::ACCENT, theme::ACCENT, theme::PANEL)
                    } else {
                        (Color32::TRANSPARENT, theme::LINE, theme::TEXT)
                    };
                    Frame::new()
                        .fill(fill)
                        .stroke(Stroke::new(1.0, line))
                        .corner_radius(3)
                        .inner_margin(Margin::symmetric(5, 0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(key).size(12.0).color(color));
                        });
                }
                ui.add_space((start + wide - ui.cursor().min.x).max(0.0));
                let text = RichText::new(i18n.t(id)).size(TEXT).color(theme::TEXT);
                ui.add(egui::Label::new(text).truncate());
            });
        }
        ui.add_space(7.0);
    }
}

fn picture(i18n: &I18n, held: &Held, ui: &mut Ui, size: Vec2, draw: impl Fn(&Page<'_>)) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    draw(&Page {
        i18n,
        held,
        ui,
        painter: ui.painter_at(rect.expand(BETWEEN)),
        from: rect.min,
    });
}

/// What a button does while drawing, and while playing.
#[derive(Clone, Copy, Default)]
struct Does {
    draw: Option<&'static str>,
    /// What else, of the cross.
    also: Option<&'static str>,
    play: Option<&'static str>,
}

const fn draws(draw: &'static str) -> Does {
    Does {
        draw: Some(draw),
        also: None,
        play: None,
    }
}

const fn plays(play: &'static str) -> Does {
    Does {
        draw: None,
        also: None,
        play: Some(play),
    }
}

const fn does(draw: &'static str, play: &'static str) -> Does {
    Does {
        draw: Some(draw),
        also: None,
        play: Some(play),
    }
}

/// What the cross does.
const fn crosses(play: &'static str) -> Does {
    Does {
        draw: Some("does-swap"),
        also: Some("does-thicker"),
        play: Some(play),
    }
}

/// Its button has a picture for a name.
const HOME: &str = "home";

/// Where a button's text is.
#[derive(Clone, Copy)]
enum To {
    /// Beside the picture, from here on, at this height.
    Left(f32, f32),
    Right(f32, f32),
    /// Above or below it, at this height, centered here.
    Along(f32, f32),
}

/// What a picture is drawn on, with places from its left top corner.
struct Page<'a> {
    i18n: &'a I18n,
    held: &'a Held,
    ui: &'a Ui,
    painter: Painter,
    from: Pos2,
}

impl Page<'_> {
    fn at(&self, p: Pos2) -> Pos2 {
        self.from + p.to_vec2()
    }

    fn write(&self, p: Pos2, align: Align2, text: String, size: f32, color: Color32) {
        let font = FontId::proportional(size);
        self.painter.text(self.at(p), align, text, font, color);
    }

    fn title(&self, p: Pos2, align: Align2, id: &str) {
        self.write(p, align, self.i18n.t(id), TEXT, theme::TEXT2);
    }

    fn name(&self, p: Pos2, text: &str) {
        self.write(
            p,
            Align2::CENTER_CENTER,
            text.to_owned(),
            SMALL,
            theme::TEXT,
        );
    }

    /// Draws an outline about a place, with this many points in a millimetre.
    fn outline(&self, of: &Outline, middle: Pos2, scale: f32) {
        let line = |points: Line, color: Color32| {
            let points = points
                .iter()
                .map(|(x, y)| {
                    let p = vec2(f32::from(*x), f32::from(*y)) * (scale / 10.0);
                    self.at(middle + p)
                })
                .collect();
            self.painter.line(points, Stroke::new(1.0, color));
        };
        for points in of.body {
            line(points, theme::EDGE);
        }
        for points in of.buttons {
            line(points, theme::TEXT);
        }
    }

    /// Writes a button's name with its edge here, and gives how much room it took.
    fn button_name(&self, p: Pos2, align: Align2, name: &str) -> f32 {
        if name == HOME {
            let place = align.anchor_size(self.at(p), Vec2::splat(TEXT));
            Icon::Home.paint(&self.painter, place, theme::TEXT2);
            return TEXT + AFTER_NAME;
        }
        if name.is_empty() {
            return 0.0;
        }
        let font = FontId::proportional(TEXT);
        let place = self
            .painter
            .text(self.at(p), align, name, font, theme::TEXT2);
        place.width() + AFTER_NAME
    }

    /// The line from a button to its text, which turns by 45° and nothing else, and the text.
    /// The button is round, with half its width and height as its `reach`.
    fn point(&self, button: &Button) {
        let Button {
            at: p,
            reach,
            name,
            to,
            does,
        } = *button;
        let (knee, end) = match to {
            To::Left(x, y) => (pos2(p.x - (y - p.y).abs(), y), pos2(x + 5.0, y)),
            To::Right(x, y) => (pos2(p.x + (y - p.y).abs(), y), pos2(x - 5.0, y)),
            To::Along(x, y) => {
                let up = (y - p.y).signum();
                (pos2(x, p.y + up * (x - p.x).abs()), pos2(x, y))
            }
        };
        // How far aside its text is, as a part of the button.
        let aside = match to {
            To::Left(..) | To::Right(..) => (knee.y - p.y) / reach.y,
            To::Along(..) => (knee.x - p.x) / reach.x,
        };
        // So near that it's straight, from a little beside the button's middle.
        let is_straight = aside.abs() <= 1.0;
        let start = if is_straight {
            let along = (1.0 - aside * aside).sqrt();
            match to {
                To::Left(_, y) => pos2(p.x - along * reach.x, y),
                To::Right(_, y) => pos2(p.x + along * reach.x, y),
                To::Along(x, y) => pos2(x, p.y + along * reach.y * (y - p.y).signum()),
            }
        } else {
            let way = (knee - p).normalized();
            p + way / (way / reach).length()
        };
        let line = Stroke::new(1.0, theme::EDGE.gamma_multiply(0.6));
        let mut points = vec![self.at(start)];
        if !is_straight {
            points.push(self.at(knee));
        }
        points.push(self.at(end));
        self.painter.add(Shape::line(points, line));

        let texts = [
            (does.draw, theme::TEXT),
            (does.also, theme::TEXT),
            (does.play, theme::ACCENT),
        ];
        let texts = texts
            .into_iter()
            .filter_map(|(id, color)| Some((id?, color)));
        let many = texts.clone().count() as f32;
        // Its name is at the line's end, before what it does.
        let after = match to {
            To::Left(x, y) => self.button_name(pos2(x, y), Align2::RIGHT_CENTER, name),
            To::Right(x, y) => self.button_name(pos2(x, y), Align2::LEFT_CENTER, name),
            To::Along(..) => 0.0,
        };
        for (i, (id, color)) in texts.enumerate() {
            let along = i as f32 * LINE;
            let middle = along - (many - 1.0) * LINE / 2.0;
            let (at, align) = match to {
                To::Left(x, y) => (pos2(x - after, y + middle), Align2::RIGHT_CENTER),
                To::Right(x, y) => (pos2(x + after, y + middle), Align2::LEFT_CENTER),
                To::Along(x, y) if y < p.y => (
                    pos2(x, y - 4.0 + along - (many - 1.0) * LINE),
                    Align2::CENTER_BOTTOM,
                ),
                To::Along(x, y) => (pos2(x, y + 4.0 + along), Align2::CENTER_TOP),
            };
            self.write(at, align, self.i18n.t(id), TEXT, color);
        }
    }
}

/// A button on a picture: where it is, half its width and height, and what's written of it.
struct Button {
    at: Pos2,
    reach: Vec2,
    name: &'static str,
    to: To,
    does: Does,
}

/// A button's middle and half its size on an outline, millimetres, and what's written of it.
type OnOutline = ([f32; 2], [f32; 2], &'static str, To, Does, IsHeld);
type IsHeld = fn(&Held) -> bool;

/// Draws an outline and points at its buttons.
fn drawn(page: &Page<'_>, of: &Outline, middle: Pos2, scale: f32, buttons: &[OnOutline]) {
    for (at, reach, _, _, _, is_held) in buttons {
        if is_held(page.held) {
            let at = page.at(middle + Vec2::from(*at) * scale);
            let reach = Vec2::from(*reach) * scale;
            let lit = Shape::ellipse_filled(at, reach, theme::ACCENT);
            page.painter.add(lit);
        }
    }
    page.outline(of, middle, scale);
    for (at, reach, name, to, does, _) in buttons {
        page.point(&Button {
            at: middle + Vec2::from(*at) * scale,
            reach: Vec2::from(*reach) * scale,
            name,
            to: *to,
            does: *does,
        });
    }
}

fn remote(page: &Page<'_>) {
    page.title(pos2(0.0, 8.0), Align2::LEFT_CENTER, "remote");
    let (left, right) = (142.0, 248.0);
    let small = [1.7, 2.8];
    let buttons: [OnOutline; 8] = [
        (
            [12.6, -46.8],
            [5.1, 8.6],
            "",
            To::Left(left, 80.0),
            crosses("does-walk-sideways"),
            |h| {
                [Of::Left, Of::Right, Of::Up, Of::Down].map(|b| h.remote.buttons.has(b))
                    != [false; 4]
            },
        ),
        (
            [-14.9, -35.1],
            [2.2, 2.9],
            "B",
            To::Left(left, 126.0),
            does("does-erase", "does-use"),
            |h| h.remote.buttons.has(Of::B),
        ),
        (
            [12.2, -25.2],
            [3.4, 5.6],
            "A",
            To::Right(right, 116.0),
            does("does-draw", "does-jump"),
            |h| h.remote.buttons.has(Of::A),
        ),
        (
            [7.2, 0.0],
            small,
            "−",
            To::Left(left, 172.0),
            draws("undo"),
            |h| h.remote.buttons.has(Of::Minus),
        ),
        (
            [11.9, -2.2],
            small,
            HOME,
            To::Right(right, 196.0),
            draws("does-dial"),
            |h| h.remote.buttons.has(Of::Home),
        ),
        (
            [16.8, -4.3],
            small,
            "+",
            To::Right(right, 158.0),
            draws("redo"),
            |h| h.remote.buttons.has(Of::Plus),
        ),
        (
            [12.2, 34.8],
            [2.4, 3.6],
            "1",
            To::Left(left, 235.0),
            does("play", "does-first"),
            |h| h.remote.buttons.has(Of::One),
        ),
        (
            [12.2, 46.9],
            [2.4, 3.6],
            "2",
            To::Right(right, 256.0),
            does("does-laser", "does-second"),
            |h| h.remote.buttons.has(Of::Two),
        ),
    ];
    drawn(page, &outlines::REMOTE, pos2(190.0, 172.0), 1.8, &buttons);
    for (i, (names, id)) in [
        ("A + B", "does-drag"),
        ("B + ← →", "does-versions"),
        ("B + ↑ ↓", "does-larger"),
        ("2 × Home", "words"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 330.0 + i as f32 * 18.0;
        let names = names.to_owned();
        let middle = 184.0;
        page.write(
            pos2(middle, y),
            Align2::RIGHT_CENTER,
            names,
            TEXT,
            theme::TEXT2,
        );
        let text = page.i18n.t(id);
        let at = pos2(middle + 2.0 * AFTER_NAME, y);
        page.write(at, Align2::LEFT_CENTER, text, TEXT, theme::TEXT);
    }

    let down = 80.0;
    page.title(
        pos2(0.0, 366.0 + down),
        Align2::LEFT_CENTER,
        "controls-nunchuk",
    );
    let buttons: [OnOutline; 3] = [
        (
            [16.8, -21.5],
            [5.1, 7.2],
            "",
            To::Right(right, 405.0 + down),
            plays("does-walk"),
            |h| h.remote.nunchuk.is_some_and(|n| n.stick != Pt::default()),
        ),
        (
            [-1.5, -49.1],
            [4.7, 3.0],
            "C",
            To::Right(right, 358.0 + down),
            plays("does-crouch"),
            |h| h.remote.nunchuk.is_some_and(|n| n.c),
        ),
        (
            [-12.2, -47.2],
            [8.0, 4.8],
            "Z",
            To::Left(left, 380.0 + down),
            plays("does-run"),
            |h| h.remote.nunchuk.is_some_and(|n| n.z),
        ),
    ];
    let middle = pos2(190.0, 432.0 + down);
    drawn(page, &outlines::NUNCHUK, middle, 1.25, &buttons);
}

fn gamepad(page: &Page<'_>) {
    page.title(pos2(0.0, 8.0), Align2::LEFT_CENTER, "controls-gamepad");
    let (left, right) = (100.0, 326.0);
    let (button, stick) = ([5.1, 5.1], [9.2, 6.3]);
    let buttons: [OnOutline; 13] = [
        (
            [-46.1, -44.0],
            [3.0, 3.0],
            "LT",
            To::Left(left, 94.0),
            does("does-slow", "does-crouch"),
            |h| h.pad.buttons.has(On::LeftTrigger),
        ),
        (
            [-40.0, -37.0],
            [3.0, 3.0],
            "LB",
            To::Left(left, 132.0),
            draws("undo"),
            |h| h.pad.buttons.has(On::LeftShoulder),
        ),
        (
            [46.1, -44.0],
            [3.0, 3.0],
            "RT",
            To::Right(right, 82.0),
            draws("does-laser"),
            |h| h.pad.buttons.has(On::RightTrigger),
        ),
        (
            [40.0, -37.0],
            [3.0, 3.0],
            "RB",
            To::Right(right, 116.0),
            draws("redo"),
            |h| h.pad.buttons.has(On::RightShoulder),
        ),
        (
            [-39.0, -12.9],
            stick,
            "",
            To::Left(left, 170.0),
            does("does-pointer", "does-walk"),
            |h| h.pad.steer() != Pt::default(),
        ),
        (
            [-20.0, 13.3],
            [11.8, 11.3],
            "",
            To::Along(122.0, 270.0),
            crosses("does-walk"),
            |h| [On::Left, On::Right, On::Up, On::Down].map(|b| h.pad.buttons.has(b)) != [false; 4],
        ),
        (
            [20.0, 9.5],
            stick,
            "",
            To::Right(right, 246.0),
            draws("does-turn"),
            |h| h.pad.turn() != 0,
        ),
        (
            [39.2, -20.4],
            button,
            "Y",
            To::Right(right, 148.0),
            draws("does-dial"),
            |h| h.pad.buttons.has(On::Y),
        ),
        (
            [49.5, -11.1],
            button,
            "B",
            To::Right(right, 180.0),
            does("does-erase", "does-use"),
            |h| h.pad.buttons.has(On::B),
        ),
        (
            [39.2, -0.7],
            button,
            "A",
            To::Right(right, 215.0),
            does("does-draw", "does-jump"),
            |h| h.pad.buttons.has(On::A),
        ),
        (
            [28.9, -10.2],
            button,
            "X",
            To::Along(232.0, 270.0),
            does("does-drag", "does-run"),
            |h| h.pad.buttons.has(On::X),
        ),
        (
            [-11.1, -9.9],
            [3.3, 3.3],
            "View",
            To::Along(158.0, 74.0),
            does("play", "does-join"),
            |h| h.pad.buttons.has(On::View),
        ),
        (
            [11.1, -9.9],
            [3.3, 3.3],
            "Menu",
            To::Along(252.0, 74.0),
            does("does-menu", "does-leave"),
            |h| h.pad.buttons.has(On::Menu),
        ),
    ];
    let (middle, scale) = (pos2(213.0, 180.0), 1.25);
    drawn(page, &outlines::GAMEPAD, middle, scale, &buttons);
    // These are large enough for their names.
    for (at, name) in [
        ([39.2, -20.4], "Y"),
        ([49.5, -11.1], "B"),
        ([39.2, -0.7], "A"),
        ([28.9, -10.2], "X"),
    ] {
        page.name(middle + Vec2::from(at) * scale, name);
    }
}

/// How wide a letter's key is, with the room beside it.
const CAP: f32 = 23.0;
/// The rows of a keyboard: how wide each key is, of a letter's, and what's on it if one of the
/// players has it.
#[rustfmt::skip]
const KEYBOARD: [&[(f32, &str)]; 5] = [
    &[
        (1.0, ""), (1.0, "1"), (1.0, "2"), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""),
        (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (2.0, ""),
    ],
    &[
        (1.5, ""), (1.0, ""), (1.0, "W"), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""),
        (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (1.5, ""),
    ],
    &[
        (1.75, ""), (1.0, "A"), (1.0, "S"), (1.0, "D"), (1.0, ""), (1.0, ""), (1.0, ""),
        (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (2.25, "Enter"),
    ],
    &[
        (2.25, "Shift"), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""),
        (1.0, ""), (1.0, ""), (1.0, ""), (1.0, ""), (2.75, "Shift "),
    ],
    &[
        (1.5, "Ctrl"), (1.25, ""), (1.5, "Alt"), (6.25, ""), (1.5, "Alt "), (1.5, ""),
        (1.5, "Ctrl "),
    ],
];

/// The keyboard with the keys that two players share it by, and what they do.
fn players(page: &Page<'_>) {
    let top = 350.0;
    page.title(pos2(0.0, top), Align2::LEFT_CENTER, "controls-players");
    let from = pos2(0.0, top + 16.0);
    let cap = |x: f32, y: f32, wide: f32, name: &str| {
        let size = vec2(wide * CAP - 3.0, CAP - 3.0);
        let place = Rect::from_min_size(page.at(from + vec2(x, y) * CAP), size);
        // Those at the right have a blank after their name here.
        let key = match name {
            "Shift" => Key::ShiftLeft,
            "Shift " => Key::ShiftRight,
            "Ctrl" => Key::ControlLeft,
            "Ctrl " => Key::ControlRight,
            "Alt" => Key::AltLeft,
            "Alt " => Key::AltRight,
            "←" => Key::ArrowLeft,
            "→" => Key::ArrowRight,
            "↑" => Key::ArrowUp,
            "↓" => Key::ArrowDown,
            _ => Key::from_name(name).unwrap_or(Key::F35),
        };
        let is_theirs = !name.is_empty();
        let is_down = is_theirs && page.ui.input(|i| i.key_down(key));
        let color = if is_theirs {
            theme::ACCENT
        } else {
            theme::LINE
        };
        if is_down {
            page.painter.rect_filled(place, 3.0, theme::ACCENT);
        }
        let line = Stroke::new(1.0, color);
        page.painter
            .rect_stroke(place, 3.0, line, StrokeKind::Inside);
        let color = if is_down { theme::PANEL } else { color };
        let font = FontId::proportional(SMALL);
        page.painter.text(
            place.center(),
            Align2::CENTER_CENTER,
            name.trim(),
            font,
            color,
        );
    };
    for (y, row) in KEYBOARD.iter().enumerate() {
        let mut x = 0.0;
        for (wide, name) in *row {
            cap(x, y as f32, *wide, name);
            x += wide;
        }
    }
    let arrows = 15.25;
    for (x, y, name) in [
        (1.0, 3.0, "↑"),
        (0.0, 4.0, "←"),
        (1.0, 4.0, "↓"),
        (2.0, 4.0, "→"),
    ] {
        cap(arrows + x, y, 1.0, name);
    }
    let rows = from.y + 5.0 * CAP + 12.0;
    for (x, who, keys) in [
        (
            0.0,
            "does-first",
            ["Ctrl 1, Enter", "W A S D", "Shift", "Ctrl", "Alt"],
        ),
        (
            216.0,
            "does-second",
            ["Ctrl 2", "← ↑ ↓ →", "Shift", "Ctrl", "Alt"],
        ),
    ] {
        page.title(pos2(x, rows), Align2::LEFT_CENTER, who);
        let does = [
            "does-start",
            "does-walk",
            "does-use-run",
            "does-crouch",
            "does-jump",
        ];
        for (i, (keys, id)) in keys.into_iter().zip(does).enumerate() {
            let y = rows + (i + 1) as f32 * LINE;
            let keys = keys.to_owned();
            page.write(pos2(x, y), Align2::LEFT_CENTER, keys, TEXT, theme::TEXT2);
            let text = page.i18n.t(id);
            let at = pos2(x + 84.0, y);
            page.write(at, Align2::LEFT_CENTER, text, TEXT, theme::ACCENT);
        }
    }
}
