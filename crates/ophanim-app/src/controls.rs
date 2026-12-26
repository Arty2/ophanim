//! The controls: the keyboard's keys, and the Wii Remote and a gamepad drawn with what each
//! button does. While drawing is in white, while playing in the accent's color.

use egui::{
    Align2, Color32, FontId, Frame, Margin, Painter, Pos2, RichText, Sense, Shape, Stroke, Ui,
    Vec2, pos2, vec2,
};

use crate::i18n::I18n;
use crate::icons::Icon;
use crate::theme;

/// The most of the window's height that they take.
const PART: f32 = 0.8;
/// The columns of keys, and room in them for the keys before what they do.
const COLUMNS: [f32; 2] = [190.0, 226.0];
const KEYS: [f32; 2] = [78.0, 112.0];
const BETWEEN: f32 = 12.0;
/// The pictures' size.
const REMOTE: Vec2 = vec2(348.0, 500.0);
const GAMEPAD: Vec2 = vec2(404.0, 372.0);
const TEXT: f32 = 13.0;
const SMALL: f32 = 11.0;
/// Between what a button does and what it does while playing.
const LINE: f32 = 16.0;

/// Groups of shortcuts: the keys of each, and what they do.
type Groups = &'static [(&'static str, &'static [(&'static str, &'static str)])];

const LEFT: Groups = &[
    (
        "keys-tools",
        &[
            ("V", "tool-select"),
            ("P", "tool-pen"),
            ("X", "pen-mode"),
            ("L", "tool-line"),
            ("R", "tool-rect"),
            ("I", "tool-text"),
            ("Y", "tool-measure"),
            ("E", "tool-eraser"),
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
            ("Del", "delete"),
            ("Shift L", "lock"),
            ("Shift F", "fade"),
            ("C", "add-version"),
        ],
    ),
    (
        "keys-size",
        &[("Ctrl K", "calibrate"), ("K", "key-card"), ("U", "units")],
    ),
];

const RIGHT: Groups = &[
    (
        "keys-view",
        &[
            ("Ctrl Enter", "full-screen"),
            ("G", "grid"),
            ("N", "snap"),
            ("M", "sizes"),
            ("Shift G", "plan"),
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
            ("F5", "play"),
        ],
    ),
    (
        PLAY,
        &[
            ("A D", "does-walk"),
            ("Shift", "does-run"),
            ("Space", "does-jump"),
            ("Ctrl", "does-crouch"),
            ("Enter", "does-use"),
            ("1 2", "does-players"),
            ("− +", "does-who"),
        ],
    ),
];

/// The group that's about playing.
const PLAY: &str = "controls-play";

pub fn panel(i18n: &I18n, ui: &mut Ui) {
    let high = ui.ctx().content_rect().height() * PART;
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .max_height(high)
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
                picture(i18n, ui, REMOTE, remote);
                picture(i18n, ui, GAMEPAD, gamepad);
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
        let is_play = *title == PLAY;
        let (color, line) = if is_play {
            (theme::ACCENT, theme::ACCENT.gamma_multiply(0.5))
        } else {
            (theme::TEXT, theme::LINE)
        };
        let of_title = if is_play { color } else { theme::TEXT2 };
        ui.colored_label(of_title, i18n.t(title));
        ui.add_space(2.0);
        for (keys, id) in *rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let start = ui.cursor().min.x;
                for key in keys.split(' ') {
                    Frame::new()
                        .stroke(Stroke::new(1.0, line))
                        .corner_radius(3)
                        .inner_margin(Margin::symmetric(5, 0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(key).size(12.0).color(color));
                        });
                }
                ui.add_space((start + wide - ui.cursor().min.x).max(0.0));
                let text = RichText::new(i18n.t(id)).size(TEXT).color(color);
                ui.add(egui::Label::new(text).truncate());
            });
        }
        ui.add_space(7.0);
    }
}

fn picture(i18n: &I18n, ui: &mut Ui, size: Vec2, draw: fn(&Page<'_>)) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    draw(&Page {
        i18n,
        painter: ui.painter_at(rect.expand(BETWEEN)),
        from: rect.min,
    });
}

/// What a button does while drawing, and while playing.
#[derive(Clone, Copy, Default)]
struct Does {
    draw: Option<&'static str>,
    play: Option<&'static str>,
}

const fn draws(draw: &'static str) -> Does {
    Does {
        draw: Some(draw),
        play: None,
    }
}

const fn plays(play: &'static str) -> Does {
    Does {
        draw: None,
        play: Some(play),
    }
}

const fn does(draw: &'static str, play: &'static str) -> Does {
    Does {
        draw: Some(draw),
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

    /// A filled outline, which hides what's behind it.
    fn body(&self, points: &[Pos2], color: Color32) {
        let points: Vec<Pos2> = points.iter().map(|p| self.at(*p)).collect();
        // Not every one is convex: its inside is filled by triangles about its middle.
        let middle = points.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2()) / points.len() as f32;
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(middle.to_pos2(), theme::PANEL);
        for p in &points {
            mesh.colored_vertex(*p, theme::PANEL);
        }
        let many = points.len() as u32;
        for i in 0..many {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % many);
        }
        self.painter.add(mesh);
        self.painter
            .add(Shape::closed_line(points, Stroke::new(1.0, color)));
    }

    fn round(&self, p: Pos2, radius: f32, name: &str) {
        self.painter.circle(
            self.at(p),
            radius,
            theme::PANEL,
            Stroke::new(1.0, theme::TEXT),
        );
        if name == HOME {
            let place = egui::Rect::from_center_size(self.at(p), Vec2::splat(radius * 1.3));
            Icon::Home.paint(&self.painter, place, theme::TEXT);
        } else {
            self.name(p, name);
        }
    }

    /// The line from a button `reach` large to its text, which turns by 45° and nothing else,
    /// and the text.
    fn point(&self, p: Pos2, reach: f32, to: To, does: Does) {
        let (knee, end) = match to {
            To::Left(x, y) => (pos2(p.x - (y - p.y).abs(), y), pos2(x + 5.0, y)),
            To::Right(x, y) => (pos2(p.x + (y - p.y).abs(), y), pos2(x - 5.0, y)),
            To::Along(x, y) => {
                let up = (y - p.y).signum();
                (pos2(x, p.y + up * (x - p.x).abs()), pos2(x, y))
            }
        };
        let aside = knee.distance(p) / std::f32::consts::SQRT_2;
        // So near that it's straight, from a little beside the button's middle.
        let is_straight = aside <= reach;
        let start = if is_straight {
            let along = (reach * reach - aside * aside).sqrt();
            match to {
                To::Left(_, y) => pos2(p.x - along, y),
                To::Right(_, y) => pos2(p.x + along, y),
                To::Along(x, y) => pos2(x, p.y + along * (y - p.y).signum()),
            }
        } else {
            p + (knee - p).normalized() * reach
        };
        let line = Stroke::new(1.0, theme::EDGE.gamma_multiply(0.6));
        let mut points = vec![self.at(start)];
        if !is_straight {
            points.push(self.at(knee));
        }
        points.push(self.at(end));
        self.painter.add(Shape::line(points, line));

        let texts = [(does.draw, theme::TEXT), (does.play, theme::ACCENT)];
        let texts = texts
            .into_iter()
            .filter_map(|(id, color)| Some((id?, color)));
        let many = texts.clone().count() as f32;
        for (i, (id, color)) in texts.enumerate() {
            let along = i as f32 * LINE;
            let middle = along - (many - 1.0) * LINE / 2.0;
            let (at, align) = match to {
                To::Left(x, y) => (pos2(x, y + middle), Align2::RIGHT_CENTER),
                To::Right(x, y) => (pos2(x, y + middle), Align2::LEFT_CENTER),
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

/// Something solid, turned by three quarters: its front, and its side with what's at its back.
struct Solid {
    /// Where the middle of its front is, and how large a millimetre.
    at: Pos2,
    scale: f32,
}

impl Solid {
    /// How much of the front's width is still seen, and of its depth.
    const FRONT: f32 = 0.82;
    const SIDE: f32 = 0.57;
    /// The back is a little lower, as it's seen from above.
    const DOWN: f32 = 0.16;

    /// Right, down and to the back, millimetres.
    fn pos(&self, x: f32, y: f32, z: f32) -> Pos2 {
        let across = x * Self::FRONT + z * Self::SIDE;
        self.at + vec2(across, y + z * Self::DOWN) * self.scale
    }

    /// A rectangle with round corners, about a place at a depth.
    fn plate(&self, [x, y, z]: [f32; 3], [wide, high]: [f32; 2], round: f32) -> Vec<Pos2> {
        let (w, h) = (wide / 2.0 - round, high / 2.0 - round);
        let corners = [(w, h), (-w, h), (-w, -h), (w, -h)];
        let mut points = Vec::with_capacity(28);
        for (i, (cx, cy)) in corners.into_iter().enumerate() {
            for k in 0..=6 {
                let turn = (i as f32 + k as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
                let (dx, dy) = (turn.cos() * round, turn.sin() * round);
                points.push(self.pos(x + cx + dx, y + cy + dy, z));
            }
        }
        points
    }

    /// The outline of a block between two plates.
    fn block(
        &self,
        [x, y]: [f32; 2],
        [from, to]: [f32; 2],
        size: [f32; 2],
        round: f32,
    ) -> Vec<Pos2> {
        let mut points = self.plate([x, y, from], size, round);
        points.extend(self.plate([x, y, to], size, round));
        hull(points)
    }
}

/// The tightest outline without dents around points.
fn hull(mut points: Vec<Pos2>) -> Vec<Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |points: &mut dyn Iterator<Item = Pos2>| {
        let mut line: Vec<Pos2> = Vec::new();
        for p in points {
            while let [.., a, b] = line.as_slice()
                && (*b - *a).rot90().dot(p - *b) >= 0.0
            {
                line.pop();
            }
            line.push(p);
        }
        line.pop();
        line
    };
    let mut all = half(&mut points.iter().copied());
    all.extend(half(&mut points.iter().rev().copied()));
    all
}

/// A plus sign about a place on the front of something.
fn plus(solid: &Solid, y: f32, long: f32) -> Vec<Pos2> {
    let (l, w) = (long / 2.0, long / 6.0);
    let corners = [
        (-w, -l),
        (w, -l),
        (w, -w),
        (l, -w),
        (l, w),
        (w, w),
        (w, l),
        (-w, l),
        (-w, w),
        (-l, w),
        (-l, -w),
        (-w, -w),
    ];
    corners.map(|(x, d)| solid.pos(x, y + d, 0.0)).to_vec()
}

fn remote(page: &Page<'_>) {
    page.title(pos2(0.0, 8.0), Align2::LEFT_CENTER, "remote");
    let solid = Solid {
        at: pos2(166.0, 172.0),
        scale: 1.78,
    };
    // Its trigger sticks out at the back.
    let trigger = solid.block([2.0, -40.0], [24.0, 50.0], [24.0, 24.0], 8.0);
    page.body(&trigger, theme::TEXT);
    let back = solid.pos(14.0, -40.0, 43.0);
    page.body(
        &solid.block([0.0, 0.0], [0.0, 29.0], [36.0, 148.0], 5.0),
        theme::EDGE,
    );
    page.body(
        &solid.plate([0.0, 0.0, 0.0], [36.0, 148.0], 5.0),
        theme::EDGE,
    );
    page.name(back, "B");
    let on = |x: f32, y: f32| solid.pos(x, y, 0.0);
    page.body(&plus(&solid, -54.0, 21.0), theme::TEXT);
    let (left, right) = (122.0, 252.0);
    for (at, reach, name, to, what) in [
        (
            on(-10.5, -54.0),
            1.0,
            "",
            To::Left(left, 76.0),
            does("does-swap-width", "does-walk-sideways"),
        ),
        (
            on(0.0, -31.0),
            10.0,
            "A",
            To::Left(left, 122.0),
            does("does-draw", "does-jump"),
        ),
        (
            on(-10.5, -4.0),
            5.5,
            "−",
            To::Left(left, 170.0),
            does("undo", "does-who"),
        ),
        (
            on(0.0, -4.0),
            5.5,
            HOME,
            To::Right(right, 134.0),
            draws("does-dial"),
        ),
        (
            on(10.5, -4.0),
            5.5,
            "+",
            To::Right(right, 176.0),
            does("redo", "does-who"),
        ),
        (
            on(0.0, 38.0),
            8.0,
            "1",
            To::Left(left, 236.0),
            does("play", "does-first"),
        ),
        (
            on(0.0, 51.0),
            8.0,
            "2",
            To::Right(right, 266.0),
            does("does-laser", "does-second"),
        ),
    ] {
        page.point(at, reach, to, what);
        if !name.is_empty() {
            page.round(at, reach, name);
        }
    }
    page.point(
        back,
        8.0,
        To::Right(right, 92.0),
        does("does-erase", "does-use"),
    );
    let both = page.i18n.t("does-both");
    page.write(
        pos2(172.0, 328.0),
        Align2::CENTER_CENTER,
        both,
        TEXT,
        theme::TEXT,
    );

    let solid = Solid {
        at: pos2(160.0, 420.0),
        scale: 1.3,
    };
    page.title(pos2(0.0, 356.0), Align2::LEFT_CENTER, "controls-nunchuk");
    // Its two buttons are at the back too, one above the other.
    let c = solid.pos(13.0, -33.0, 43.0);
    let z = solid.pos(13.0, -14.0, 45.0);
    page.body(
        &solid.block([4.0, -33.0], [22.0, 50.0], [18.0, 14.0], 6.8),
        theme::TEXT,
    );
    page.body(
        &solid.block([4.0, -14.0], [22.0, 52.0], [20.0, 19.0], 5.0),
        theme::TEXT,
    );
    // Narrower at its lower end, where it's held.
    let mut body = Vec::new();
    for z in [0.0, 27.0] {
        body.extend(solid.plate([0.0, -24.0, z], [38.0, 56.0], 18.0));
        body.extend(solid.plate([0.0, 30.0, z], [25.0, 50.0], 12.0));
    }
    page.body(&hull(body), theme::EDGE);
    let mut front = solid.plate([0.0, -24.0, 0.0], [38.0, 56.0], 18.0);
    front.extend(solid.plate([0.0, 30.0, 0.0], [25.0, 50.0], 12.0));
    page.body(&hull(front), theme::EDGE);
    page.name(c, "C");
    page.name(z, "Z");
    let stick = solid.pos(0.0, -26.0, 0.0);
    page.point(stick, 14.0, To::Left(left, stick.y), plays("does-walk"));
    page.round(stick, 14.0, "");
    page.round(stick, 8.0, "");
    page.point(c, 7.0, To::Right(right, c.y - 8.0), plays("does-crouch"));
    page.point(z, 7.0, To::Right(right, z.y + 8.0), plays("does-run"));
}

fn gamepad(page: &Page<'_>) {
    page.title(pos2(0.0, 8.0), Align2::LEFT_CENTER, "controls-gamepad");
    let middle = 190.0;
    let at = |x: f32, y: f32| pos2(middle + x, y);
    // The shoulders are behind it.
    let flat = |x: f32, y: f32, size: [f32; 2], round: f32| {
        let solid = Solid {
            at: at(x, y),
            scale: 1.0,
        };
        let straight = solid.plate([0.0; 3], [size[0] / Solid::FRONT, size[1]], round);
        page.body(&straight, theme::EDGE);
    };
    for side in [-1.0, 1.0] {
        flat(side * 74.0, 79.0, [36.0, 26.0], 6.0);
        flat(side * 78.0, 107.0, [52.0, 24.0], 7.0);
    }
    // One half of its outline, from the top's middle to the bottom's.
    let curves = [
        [(0.0, 107.0), (45.0, 107.0), (68.0, 106.0), (84.0, 116.0)],
        [
            (84.0, 116.0),
            (116.0, 130.0),
            (132.0, 220.0),
            (131.0, 262.0),
        ],
        [(131.0, 262.0), (128.0, 298.0), (98.0, 292.0), (78.0, 258.0)],
        [(78.0, 258.0), (66.0, 238.0), (54.0, 236.0), (0.0, 236.0)],
    ];
    let mut half = Vec::new();
    for [a, b, c, d] in curves {
        for i in 0..14 {
            let t = i as f32 / 14.0;
            let s = 1.0 - t;
            let of = |a: f32, b: f32, c: f32, d: f32| {
                s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d
            };
            half.push((of(a.0, b.0, c.0, d.0), of(a.1, b.1, c.1, d.1)));
        }
    }
    let right = half.iter().map(|(x, y)| at(*x, *y));
    let left = half.iter().skip(1).rev().map(|(x, y)| at(-x, *y));
    let outline: Vec<Pos2> = right.chain([at(0.0, 236.0)]).chain(left).collect();
    page.body(&outline, theme::EDGE);

    let cross = Solid {
        at: at(-37.0, 204.0),
        scale: 1.0,
    };
    let straight = plus(&cross, 0.0, 34.0);
    let middle_x = cross.at.x;
    let straight: Vec<Pos2> = straight
        .into_iter()
        .map(|p| pos2(middle_x + (p.x - middle_x) / Solid::FRONT, p.y))
        .collect();
    page.body(&straight, theme::TEXT);
    page.round(at(-19.0, 150.0), 5.0, "");
    let (left, right) = (78.0, 304.0);
    let (far_left, far_right) = (52.0, 330.0);
    for (p, reach, name, to, what) in [
        (
            at(-92.0, 79.0),
            0.0,
            "",
            To::Left(left, 66.0),
            does("does-slow", "does-crouch"),
        ),
        (
            at(-104.0, 107.0),
            0.0,
            "",
            To::Left(left, 107.0),
            does("undo", "does-who"),
        ),
        (
            at(92.0, 79.0),
            0.0,
            "",
            To::Right(right, 66.0),
            draws("does-laser"),
        ),
        (
            at(104.0, 107.0),
            0.0,
            "",
            To::Right(right, 107.0),
            does("redo", "does-who"),
        ),
        (
            at(-79.0, 156.0),
            17.0,
            "",
            To::Left(far_left, 156.0),
            does("does-pointer", "does-walk"),
        ),
        (
            at(-37.0, 221.0),
            0.0,
            "",
            To::Along(92.0, 312.0),
            does("does-swap-width", "does-walk"),
        ),
        (
            at(37.0, 204.0),
            17.0,
            "",
            To::Right(far_right, 238.0),
            draws("does-turn"),
        ),
        (
            at(71.0, 136.0),
            10.0,
            "Y",
            To::Right(far_right, 136.0),
            draws("does-dial"),
        ),
        (
            at(93.0, 156.0),
            10.0,
            "B",
            To::Right(far_right, 166.0),
            does("does-erase", "does-use"),
        ),
        (
            at(71.0, 176.0),
            10.0,
            "A",
            To::Right(far_right, 204.0),
            does("does-draw", "does-jump"),
        ),
        (
            at(49.0, 156.0),
            10.0,
            "X",
            To::Along(196.0, 312.0),
            does("does-drag", "does-run"),
        ),
        (
            at(19.0, 150.0),
            5.0,
            "",
            To::Along(middle, 62.0),
            does("play", "does-second"),
        ),
    ] {
        page.point(p, reach, to, what);
        if reach > 0.0 {
            page.round(p, reach, name);
        }
        if reach > 15.0 {
            page.round(p, 9.0, "");
        }
    }
    for (p, name) in [
        (at(-74.0, 79.0), "LT"),
        (at(74.0, 79.0), "RT"),
        (at(-88.0, 107.0), "LB"),
        (at(88.0, 107.0), "RB"),
    ] {
        page.name(p, name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hull_has_the_corners_and_nothing_within() {
        let square = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
        let within = [(2.0, 2.0), (1.0, 3.0), (2.0, 0.0)];
        let points = square.iter().chain(&within);
        let around = hull(points.map(|(x, y)| pos2(*x, *y)).collect());
        assert_eq!(around.len(), 4);
        assert!(square.iter().all(|(x, y)| around.contains(&pos2(*x, *y))));
    }
}
