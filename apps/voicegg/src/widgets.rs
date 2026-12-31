//! Controls and icons shared by every screen.
use crate::theme::{self, KEY, RADIUS, palette, space};
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo, vec2,
};

/// Drawn on a 16-point grid with one stroke width, so they read as one family.
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Settings,
    Back,
    Alert,
    Microphone,
    MicrophoneOff,
    Power,
    Headphones,
}

impl Icon {
    pub fn paint(self, painter: &egui::Painter, center: Pos2, color: Color32) {
        let s = Stroke::new(1.5, color);
        let at = |x: f32, y: f32| center + vec2(x - 8.0, y - 8.0);
        let line = |a: (f32, f32), b: (f32, f32)| {
            painter.line_segment([at(a.0, a.1), at(b.0, b.1)], s);
        };
        // Degrees grow clockwise from the right, as the screen does.
        let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| {
            let point = |i| {
                let (sin, cos) = (from + (to - from) * i as f32 / 16.0)
                    .to_radians()
                    .sin_cos();
                at(x + r * cos, y + r * sin)
            };
            painter.add(egui::Shape::line((0..=16).map(point).collect(), s));
        };
        match self {
            Self::Settings => {
                for (y, knob) in [(4.0, 11.0), (8.0, 5.0), (12.0, 9.5)] {
                    line((2.0, y), (14.0, y));
                    painter.circle_filled(at(knob, y), 2.2, color);
                }
            }
            Self::Back => {
                line((10.0, 3.0), (5.0, 8.0));
                line((5.0, 8.0), (10.0, 13.0));
            }
            Self::Microphone | Self::MicrophoneOff => {
                let capsule = Rect::from_min_max(at(5.75, 1.0), at(10.25, 9.0));
                painter.rect_stroke(capsule, 2, s, StrokeKind::Middle);
                arc(8.0, 6.5, 5.0, 0.0, 180.0);
                line((8.0, 11.5), (8.0, 14.5));
                if self == Self::MicrophoneOff {
                    line((2.0, 14.0), (14.0, 2.0));
                }
            }
            Self::Power => {
                arc(8.0, 9.0, 5.5, -50.0, 230.0);
                line((8.0, 1.5), (8.0, 8.0));
            }
            Self::Headphones => {
                arc(8.0, 8.5, 6.0, 180.0, 360.0);
                for x in [2.0, 11.0] {
                    let cup = Rect::from_min_max(at(x, 8.5), at(x + 3.0, 14.0));
                    painter.rect_filled(cup, 1, color);
                }
            }
            Self::Alert => {
                painter.circle_stroke(center, 6.5, s);
                line((8.0, 4.8), (8.0, 8.8));
                painter.circle_filled(at(8.0, 11.2), 0.9, color);
            }
        }
    }
}

/// Keyboard focus must be visible in both themes.
pub fn focus_ring(ui: &Ui, r: &Response) {
    if r.has_focus() {
        let stroke = Stroke::new(2.0, palette(ui).clear);
        ui.painter()
            .rect_stroke(r.rect.expand(2.0), RADIUS + 2, stroke, StrokeKind::Middle);
    }
}

/// Square button with only an icon. `name` is what screen readers and the tooltip say.
pub fn icon_key(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(KEY), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let p = palette(ui);
    if r.hovered() {
        ui.painter().rect_filled(rect, RADIUS, p.key);
    }
    let color = if r.hovered() || r.has_focus() {
        p.ink
    } else {
        p.dim
    };
    icon.paint(ui.painter(), rect.center(), color);
    focus_ring(ui, &r);
    r.on_hover_text(name)
}

/// How a button with an icon looks.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Only the icon has the colour.
    Plain(Color32),
    /// Stays outlined while what it started is going on.
    Lit,
    /// The one main action of the screen.
    Main,
}

pub fn action(ui: &mut Ui, icon: Icon, text: &str, size: Vec2, kind: Kind) -> Response {
    let p = palette(ui);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let live = ui.is_enabled();
    r.widget_info(|| WidgetInfo::labeled(Role::Button, live, text));
    let (fill, edge, mark, ink) = match kind {
        Kind::Main => (p.clear, Stroke::NONE, p.on_clear, p.on_clear),
        Kind::Lit => (p.key, Stroke::new(1.5, p.clear), p.clear, p.ink),
        Kind::Plain(c) => (p.key, Stroke::new(1.0, p.edge), c, p.ink),
    };
    let fill = if r.hovered() && kind != Kind::Main {
        p.key_hover
    } else {
        fill
    };
    let font = if kind == Kind::Main {
        theme::strong(theme::VALUE)
    } else {
        FontId::proportional(theme::BODY)
    };
    let painter = ui.painter(); // paler by itself while disabled
    painter.rect(rect, RADIUS, fill, edge, StrokeKind::Inside);
    let words = painter.layout_no_wrap(text.to_owned(), font, ink);
    let left = rect.center().x - (words.size().x + 24.0) / 2.0;
    icon.paint(painter, Pos2::new(left + 8.0, rect.center().y), mark);
    let at = Pos2::new(left + 24.0, rect.center().y - words.size().y / 2.0);
    painter.galley(at, words, ink);
    focus_ring(ui, &r);
    r
}

/// A width of zero fits the text.
pub fn key(ui: &mut Ui, text: &str, size: Vec2) -> Response {
    let b = egui::Button::new(text).truncate();
    let r = if size.x > 0.0 {
        ui.add_sized(size, b)
    } else {
        ui.add(b.min_size(size))
    };
    focus_ring(ui, &r);
    r
}

/// Two or three mutually exclusive choices on one rail. Returns the one just picked.
pub fn choice(ui: &mut Ui, name: &str, options: &[&str], selected: usize) -> Option<usize> {
    let p = palette(ui);
    let mut picked = None;
    let size = vec2(ui.available_width(), KEY);
    let (rail, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rail, RADIUS, p.bed);
    let step = rail.width() / options.len() as f32;
    for (i, text) in options.iter().enumerate() {
        let min = rail.min + vec2(step * i as f32, 0.0);
        let cell = Rect::from_min_size(min, vec2(step, KEY)).shrink(3.0);
        let r = ui.interact(cell, ui.scope_id().with((name, i)), Sense::click());
        let on = i == selected;
        r.widget_info(|| {
            WidgetInfo::selected(Role::RadioButton, true, on, format!("{name}: {text}"))
        });
        if on {
            let edge = Stroke::new(1.0, p.edge);
            ui.painter()
                .rect(cell, RADIUS - 1, p.key, edge, StrokeKind::Inside);
        }
        let color = if on || r.hovered() { p.ink } else { p.dim };
        let font = FontId::proportional(theme::BODY);
        let galley = ui.painter().layout_no_wrap((*text).to_owned(), font, color);
        let at = Align2::CENTER_CENTER
            .anchor_size(cell.center(), galley.size())
            .min;
        ui.painter().with_clip_rect(cell).galley(at, galley, color);
        focus_ring(ui, &r);
        if r.clicked() && !on {
            picked = Some(i);
        }
    }
    picked
}

/// Back arrow and title of a secondary page. True when going back.
pub fn page_title(ui: &mut Ui, back: &str, title: &str) -> bool {
    let (mut row, _) = ui.allocate_exact_size(vec2(ui.available_width(), KEY), Sense::hover());
    // The arrow, not its button, meets the margin. A child of its own, so that reaching into the
    // margin does not move the rest of the page.
    row.min.x -= space::NEAR;
    let across = egui::Layout::left_to_right(egui::Align::Center);
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(across));
    let clicked = icon_key(&mut ui, Icon::Back, back).clicked();
    ui.label(RichText::new(title).font(theme::strong(theme::TITLE - 5.0)));
    clicked
}

/// On or off, applied at once. The whole row can be pressed.
pub fn switch(ui: &mut Ui, text: &str, on: bool) -> bool {
    let p = palette(ui);
    let (row, r) = ui.allocate_exact_size(vec2(ui.available_width(), KEY), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, text));
    let font = FontId::proportional(theme::BODY);
    ui.painter()
        .text(row.left_center(), Align2::LEFT_CENTER, text, font, p.ink);
    let place = Rect::from_center_size(row.right_center() - vec2(20.0, 0.0), vec2(38.0, 20.0));
    let slide = ui.ctx().animate_bool_with_time(r.id, on, theme::MOTION);
    let (fill, knob) = if on {
        (p.clear, p.on_clear)
    } else {
        (p.bed, p.dim)
    };
    let edge = Stroke::new(1.0, if on { p.clear } else { p.dim });
    ui.painter()
        .rect(place, RADIUS, fill, edge, StrokeKind::Inside);
    let x = place.left() + 10.0 + 18.0 * slide;
    let knob_at = Rect::from_center_size(Pos2::new(x, place.center().y), vec2(12.0, 12.0));
    ui.painter().rect_filled(knob_at, RADIUS - 2, knob);
    focus_ring(ui, &r);
    r.clicked()
}

/// A small label with something small at the other end of the line.
pub fn caption(ui: &mut Ui, text: &str, end: impl FnOnce(&mut Ui)) {
    let row = vec2(ui.available_width(), 16.0);
    let across = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(row, across, |ui| {
        ui.spacing_mut().interact_size.y = 16.0;
        note(ui, text);
        let back = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(back, end);
    });
}

/// Small text in the secondary colour.
pub fn note(ui: &mut Ui, text: impl Into<String>) {
    let color = palette(ui).dim;
    ui.label(RichText::new(text).size(theme::NOTE).color(color));
}

/// A problem the user can act on: icon, title, explanation, then whatever `body` adds.
pub fn notice(ui: &mut Ui, color: Color32, title: &str, text: &str, body: impl FnOnce(&mut Ui)) {
    let mark = ui.cursor().min;
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 26,
            ..Default::default()
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .font(theme::strong(theme::BODY))
                    .color(color),
            );
            if !text.is_empty() {
                note(ui, text);
            }
            ui.add_space(space::TIGHT);
            body(ui);
        });
    Icon::Alert.paint(ui.painter(), mark + vec2(8.0, 10.0), color);
}
