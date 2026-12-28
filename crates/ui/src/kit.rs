//! The things to click on: switches with a ball of yarn or a cat's head, sliders that roll, tiles with characters.

use std::sync::Arc;

use cat_art::bits::{self, Bit};
use cat_art::canvas::Ink;
use cat_art::still;
use cat_art::symbols::{Symbol, symbol};
use cat_core::library::Look;
use cat_core::style::Style;
use egui::accesskit::{Action, ActionData};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, EventFilter, Galley, Id, Key, Pos2, Rect, Response, Role, Sense,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::pics::{Pics, square};
use crate::skin::{DARK, RING, Skin, Weight, shade};

/// Everything that is needed to draw a control.
pub struct Kit {
    pub skin: Skin,
    pub pics: Pics,
    /// The character that the drawings are made of.
    pub style: Style,
    /// Somebody asked the computer for fewer moving things.
    pub calm: bool,
}

pub fn round(r: f32) -> CornerRadius {
    CornerRadius::same(r as u8)
}
pub fn ink(c: Color32) -> Ink {
    Ink { rgb: [c.r(), c.g(), c.b()], a: 1.0 }
}
/// The ring around whatever the keyboard is on. The mouse needs none.
pub fn ring(ui: &Ui, r: &Response, rect: Rect, radius: f32) {
    let keyboard = r.has_focus() && r.focused_via().is_some_and(|f| f != egui::FocusDirection::None);
    if keyboard {
        let line = Stroke::new(2.0, RING);
        ui.painter().rect_stroke(rect.expand(2.0), round(radius + 2.0), line, StrokeKind::Outside);
    }
}
/// How strong something is that can be pressed.
fn press(r: &Response) -> f32 {
    match (r.is_pointer_button_down_on(), r.hovered()) {
        (true, _) => 0.65,
        (_, true) => 0.86,
        _ => 1.0,
    }
}
/// Draws something a bit paler while the mouse is on it.
pub fn faded<R>(ui: &mut Ui, strength: f32, draw: impl FnOnce(&mut Ui) -> R) -> R {
    let was = ui.opacity();
    ui.multiply_opacity(strength);
    let r = draw(ui);
    ui.set_opacity(was);
    r
}

/// Goes a little too far and comes back.
fn back_out(t: f32) -> f32 {
    let (t, a) = (1.0 - t.clamp(0.0, 1.0), 0.3);
    1.0 - (t * t * t - t * a * (t * std::f32::consts::PI).sin())
}

/// How a text is laid out.
#[derive(Clone, Copy)]
pub struct Words {
    pub weight: Weight,
    pub size: f32,
    pub color: Color32,
}
pub const NAME: Words = Words { weight: Weight::Semi, size: 12.5, color: DARK };

impl Kit {
    pub fn new(look: Look, style: Style) -> Self {
        Self { skin: Skin { look, code: "en".into() }, pics: Pics::default(), style, calm: false }
    }

    /// Text in at most so many rows. What doesn't fit ends in "…".
    pub fn galley(&self, ui: &Ui, text: &str, w: Words, width: f32, rows: usize, align: Align) -> Arc<Galley> {
        let format = TextFormat { font_id: self.skin.font(w.weight, w.size), color: w.color, ..TextFormat::default() };
        let mut job = LayoutJob::single_section(text.to_owned(), format);
        job.wrap =
            TextWrapping { max_width: width, max_rows: rows, break_anywhere: rows == 1, ..TextWrapping::default() };
        job.halign = align;
        ui.fonts_mut(|f| f.layout_job(job))
    }
    pub fn line(&self, ui: &Ui, text: &str, w: Words) -> Arc<Galley> {
        self.galley(ui, text, w, f32::INFINITY, 1, Align::LEFT)
    }
    /// One line beside something else, in the middle of its height.
    pub fn write(&self, ui: &Ui, at: Pos2, text: &str, w: Words, width: f32) -> Rect {
        let g = self.galley(ui, text, w, width, 1, Align::LEFT);
        let r = Align2::LEFT_CENTER.anchor_size(at, g.size());
        ui.painter().galley(r.min, g, w.color);
        r
    }
    /// One line in the middle of a box. Gets smaller if it doesn't fit.
    pub fn center(&self, ui: &Ui, rect: Rect, text: &str, w: Words) {
        let mut g = self.line(ui, text, w);
        if g.size().x > rect.width() {
            let size = w.size * (rect.width() / g.size().x).max(0.4);
            g = self.line(ui, text, Words { size, ..w });
        }
        ui.painter().galley(rect.center() - g.size() / 2.0, g, w.color);
    }
    /// A paragraph.
    pub fn say(&self, ui: &mut Ui, text: &str, w: Words) -> Response {
        let g = self.galley(ui, text, w, ui.available_width(), usize::MAX, Align::LEFT);
        let (rect, r) = ui.allocate_exact_size(g.size(), Sense::hover());
        ui.painter().galley(rect.min, g, w.color);
        r.widget_info(|| egui::WidgetInfo::labeled(Role::Label, true, text));
        r
    }
    pub fn name(&self, ui: &mut Ui, text: &str) {
        self.say(ui, text, NAME);
        ui.add_space(4.0);
    }

    /// Something to press, drawn by whoever asks. Returns the place and what happened there.
    pub fn press(&self, ui: &mut Ui, size: Vec2, label: &str, on: Option<bool>) -> (Rect, Response) {
        let (rect, r) = ui.allocate_exact_size(size, Sense::click());
        (rect, self.pressed(ui, r, label, on))
    }
    pub fn press_at(&self, ui: &Ui, rect: Rect, id: Id, label: &str, on: Option<bool>) -> Response {
        let r = ui.interact(rect, id, Sense::click());
        self.pressed(ui, r, label, on)
    }
    fn pressed(&self, ui: &Ui, r: Response, label: &str, on: Option<bool>) -> Response {
        r.widget_info(|| match on {
            Some(on) => egui::WidgetInfo::selected(Role::Button, ui.is_enabled(), on, label),
            None => egui::WidgetInfo::labeled(Role::Button, ui.is_enabled(), label),
        });
        r.on_hover_cursor(CursorIcon::PointingHand)
    }

    /// A button with round ends.
    pub fn pill(&self, ui: &mut Ui, text: &str, on: bool, fill: Option<Color32>) -> Response {
        let (rect, r) = self.press(ui, self.pill_size(ui, text), text, on.then_some(true));
        self.draw_pill(ui, rect, &r, text, on, fill);
        r
    }
    pub fn pill_size(&self, ui: &Ui, text: &str) -> Vec2 {
        let w = Words { weight: Weight::Regular, ..NAME };
        vec2((self.line(ui, text, w).size().x + 26.0).ceil(), 28.0)
    }
    pub fn draw_pill(&self, ui: &mut Ui, rect: Rect, r: &Response, text: &str, on: bool, fill: Option<Color32>) {
        let (back, color) =
            if on { (self.skin.accent(), self.skin.ink()) } else { (fill.unwrap_or(self.skin.card()), DARK) };
        faded(ui, press(r), |ui| {
            ui.painter().rect_filled(rect, round(14.0), back);
            self.center(ui, rect.shrink2(vec2(6.0, 0.0)), text, Words { weight: Weight::Regular, color, ..NAME });
        });
        ring(ui, r, rect, 14.0);
    }

    /// A switch with its text on the left. `plain`: only as wide as it has to be.
    pub fn switch(&mut self, ui: &mut Ui, text: &str, label: &str, on: bool, plain: bool) -> Response {
        let (w, h) = bits::SWITCH;
        let room = if plain { f32::INFINITY } else { ui.available_width() - w - 8.0 };
        let g = self.galley(ui, text, NAME, room, 3, Align::LEFT);
        let width = if plain { g.size().x + 9.0 + w } else { ui.available_width() };
        let (rect, r) = ui.allocate_exact_size(vec2(width, g.size().y.max(h)), Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), on, label));
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, DARK);

        // The knob keeps moving from where it was when it was last pressed.
        let (now, id, to) = (ui.input(|i| i.time), r.id.with("knob"), if on { 1.0 } else { 0.0 });
        let (mut from, mut goal, mut since) = ui.data_mut(|d| *d.get_temp_mut_or(id, (to, to, f64::MIN)));
        let at = |from: f32, goal: f32, since: f64| from + (goal - from) * back_out(((now - since) / 0.32) as f32);
        if goal != to {
            (from, goal, since) = (at(from, goal, since), to, if self.calm { f64::MIN } else { now });
            ui.data_mut(|d| d.insert_temp(id, (from, goal, since)));
        }
        let at = at(from, goal, since);
        if now - since < 0.35 {
            ui.ctx().request_repaint();
        }
        let knob = Align2::RIGHT_CENTER.anchor_size(rect.right_center(), vec2(w, h));
        let (look, style) = (self.skin.look, &self.style);
        let what = ("switch", on, (at * 200.0) as i32, look, colours(style));
        self.pics.draw(ui, id, knob, what, |c| bits::switch(c, on, at, look, style));
        ring(ui, &r, rect, 10.0);
        r
    }

    /// A slider with its name. Returns whether the value was changed, and whether it was let go.
    pub fn slider(&mut self, ui: &mut Ui, text: &str, part: Bit, (low, high): (f64, f64), v: &mut f64) -> (bool, bool) {
        self.name(ui, text);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click_and_drag());
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        let (was, id, span) = (*v, r.id, high - low);
        let f = |v: f64| ((v - low) / span).clamp(0.0, 1.0) as f32;
        let reach = bits::reach(self.skin.look);
        let run = (rect.width() - 2.0 * reach).max(1.0);

        // Taking the handle doesn't move it. Pressing beside it does.
        let grab = id.with("grab");
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on()) {
            let x = p.x - rect.left();
            let start = ui.data_mut(|d| d.get_temp::<f32>(grab)).unwrap_or_else(|| {
                let off = x - (reach + f(*v) * run);
                if off.abs() > reach { 0.0 } else { off }
            });
            ui.data_mut(|d| d.insert_temp(grab, start));
            *v = low + f64::from(((x - start - reach) / run).clamp(0.0, 1.0)) * span;
            r.request_focus();
        } else {
            ui.data_mut(|d| d.remove::<f32>(grab));
        }
        let mut done = r.drag_stopped() || r.clicked();
        if ui.is_enabled() {
            let steps = self.steps(ui, &r);
            if steps != 0.0 {
                *v = (*v + steps * span / 50.0).clamp(low, high);
                done = true;
            }
            for ask in ui.input(|i| i.accesskit_action_requests(id, Action::SetValue).cloned().collect::<Vec<_>>()) {
                if let Some(ActionData::NumericValue(n)) = ask.data {
                    *v = n.clamp(low, high);
                    done = true;
                }
            }
        }
        let at = f(*v);
        r.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), *v, text));
        ui.ctx().accesskit_node_builder(id, |n| {
            n.set_min_numeric_value(low);
            n.set_max_numeric_value(high);
            n.set_numeric_value_step(span / 50.0);
            n.set_value(format!("{} %", (at * 100.0).round()));
            for a in [Action::SetValue, Action::Increment, Action::Decrement] {
                n.add_action(a);
            }
        });

        let wave = self.wave(ui, id.with("wave"), at - f(was));
        let (look, style) = (self.skin.look, &self.style);
        let s = bits::Slider { f: at, wave, look, part, style };
        let what = ("slider", at.to_bits(), (wave * 500.0) as i32, look, part, colours(style));
        let size = (rect.width(), rect.height());
        // The handle's shadow needs a little more room.
        self.pics.draw(ui, id, rect.expand2(vec2(0.0, 4.0)), what, |c| {
            c.shift(0.0, 4.0);
            bits::slider(c, size, &s);
        });
        ring(ui, &r, rect, 10.0);
        ui.add_space(11.0);
        ((*v - was).abs() > 1e-9, done)
    }
    /// How many steps the keyboard or a screen reader asks for.
    fn steps(&self, ui: &Ui, r: &Response) -> f64 {
        let mut steps = 0.0;
        if r.has_focus() {
            let filter = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..EventFilter::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(r.id, filter));
            let keys = [
                (Key::ArrowLeft, -1.0),
                (Key::ArrowDown, -1.0),
                (Key::ArrowRight, 1.0),
                (Key::ArrowUp, 1.0),
                (Key::PageDown, -5.0),
                (Key::PageUp, 5.0),
                (Key::Home, -50.0),
                (Key::End, 50.0),
            ];
            steps += ui.input(|i| keys.iter().map(|(k, by)| i.num_presses(*k) as f64 * by).sum::<f64>());
        }
        let asked = |a: Action| ui.input(|i| i.num_accesskit_action_requests(r.id, a)) as f64;
        steps + 2.5 * (asked(Action::Increment) - asked(Action::Decrement))
    }
    /// The strand wobbles for a moment after its ball was moved.
    fn wave(&self, ui: &Ui, id: Id, moved: f32) -> f32 {
        if self.calm || self.skin.look != Look::Yarn {
            return 0.0;
        }
        let now = ui.input(|i| i.time);
        let (mut push, mut since) = ui.data_mut(|d| *d.get_temp_mut_or(id, (0.0f32, f64::MIN)));
        let left = |push: f32, t: f32| push * (-t * 3.6).exp();
        if moved != 0.0 {
            push = (left(push, (now - since) as f32) + moved * 5.0).clamp(-1.0, 1.0);
            since = now;
            ui.data_mut(|d| d.insert_temp(id, (push, since)));
        }
        let t = (now - since) as f32;
        if t > 1.4 {
            return 0.0;
        }
        ui.ctx().request_repaint();
        left(push, t) * (t * 26.0).cos()
    }

    /// A field for a short text. Returns what was typed, if anything was.
    pub fn field(&self, ui: &mut Ui, text: &str, now: &str, hint: &str, max: usize) -> Option<String> {
        self.name(ui, text);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        let id = ui.scope_id().with(text);
        let line = if ui.memory(|m| m.has_focus(id)) {
            Stroke::new(1.5, self.skin.accent())
        } else {
            Stroke::new(1.0, shade(0.2))
        };
        ui.painter().rect(rect, round(10.0), Color32::WHITE, line, StrokeKind::Inside);
        let mut typed = now.to_owned();
        let field = egui::TextEdit::singleline(&mut typed)
            .id(id)
            .font(self.skin.font(Weight::Regular, 13.0))
            .text_color(DARK)
            .hint_text(egui::RichText::new(hint).font(self.skin.font(Weight::Regular, 13.0)).color(shade(0.4)))
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(9, 0)))
            .char_limit(max)
            .desired_width(rect.width());
        let high = ui.fonts_mut(|f| f.row_height(&self.skin.font(Weight::Regular, 13.0)));
        let place = Rect::from_center_size(rect.center(), vec2(rect.width(), high));
        let r = ui.put(place, field).accessible_name(text);
        ui.add_space(11.0);
        (r.changed() && typed != now).then_some(typed)
    }

    /// Whatever is typed next goes into the field with this name.
    pub fn go_to_field(&self, ui: &Ui, text: &str) {
        ui.memory_mut(|m| m.request_focus(ui.scope_id().with(text)));
    }

    /// Choices as pictures. Returns the one that was pressed.
    pub fn tiles(&mut self, ui: &mut Ui, text: &str, across: usize, tiles: Vec<Tile<'_>>) -> Option<usize> {
        self.name(ui, text);
        const GAP: f32 = 6.0;
        let width = ((ui.available_width() + GAP) / across as f32 - GAP).floor();
        let mut pressed = None;
        let mut tiles = tiles.into_iter().enumerate().peekable();
        while tiles.peek().is_some() {
            let row: Vec<_> = tiles.by_ref().take(across).collect();
            let look = |t: &Tile<'_>| match (t.on, self.skin.ink()) {
                (true, color) => Words { weight: Weight::Bold, size: 10.5, color },
                _ => Words { weight: Weight::Regular, size: 10.5, color: DARK },
            };
            let words = |t: &Tile<'_>| self.galley(ui, t.label, look(t), width - 6.0, 3, Align::Center);
            let row: Vec<_> = row.into_iter().map(|(i, t)| (i, words(&t), t)).collect();
            let side = |t: &Tile<'_>| match t.face {
                Face::Style(_) => 50.0,
                Face::Toy(_) => 46.0,
                Face::Sign(..) => 38.0,
            };
            let high = row.iter().map(|(_, g, t)| side(t) + g.size().y).fold(0.0, f32::max) + 9.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (i, words, t) in row {
                    let label = format!("{text}: {}", t.label);
                    let (rect, r) = self.press(ui, vec2(width, high), &label, Some(t.on));
                    if r.clicked() {
                        pressed = Some(i);
                    }
                    faded(ui, press(&r), |ui| {
                        let back = if t.on { self.skin.accent() } else { self.skin.tile() };
                        ui.painter().rect_filled(rect, round(10.0), back);
                        let side = side(&t);
                        let at = square(pos2(rect.center().x, rect.top() + 4.0 + side / 2.0), side);
                        self.face(ui, r.id, at, &t.face);
                        ui.painter().galley(pos2(rect.center().x, at.bottom()), words, DARK);
                    });
                    ring(ui, &r, rect, 10.0);
                }
            });
            ui.add_space(GAP);
        }
        ui.add_space(5.0);
        pressed
    }
    fn face(&mut self, ui: &Ui, id: Id, at: Rect, face: &Face<'_>) {
        match face {
            Face::Style(s) => self.thumb(ui, id, at, s),
            Face::Toy(toy) => {
                let look = self.skin.look;
                self.pics.picture(ui, id, at, ("toy", *toy, look), |px| cat_art::toys::picture(*toy, px, look));
            }
            Face::Sign(s, color) => {
                let at = square(at.center(), 23.0);
                self.sign(ui, id, at, *s, *color);
            }
        }
    }
    pub fn sign(&mut self, ui: &Ui, id: Id, at: Rect, s: Symbol, color: Color32) {
        self.pics.draw(ui, id, at, ("sign", s, color), |c| symbol(c, s, at.width(), ink(color)));
    }
    /// A picture of a character.
    pub fn thumb(&mut self, ui: &Ui, id: Id, at: Rect, s: &Style) {
        self.pics.picture(ui, id, at, ("thumb", looks(s)), |px| still::thumb(s, px));
    }

    /// Ready-made colours, and a wheel for any other one. Returns the colour that was chosen.
    pub fn paints(&mut self, ui: &mut Ui, text: &str, any: &str, now: &str) -> Option<String> {
        self.name(ui, text);
        let mut chosen = None;
        let look = self.skin.look;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.5;
            let (rect, r) = self.press(ui, vec2(27.0, 27.0), &format!("{text}: {any}"), None);
            self.pics.draw(ui, r.id, rect, ("wheel", now), |c| bits::wheel(c, now));
            ring(ui, &r, rect, 13.0);
            let r = r.on_hover_text(any);
            let popup = egui::Popup::from_toggle_button_response(&r)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
            popup.show(|ui| {
                ui.spacing_mut().slider_width = 220.0;
                let mut c = crate::skin::hex(now);
                if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
                    chosen = Some(format!("{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()));
                }
            });
            for h in PAINTS {
                let on = h.eq_ignore_ascii_case(now);
                let (rect, r) = self.press(ui, vec2(27.0, 27.0), &format!("{text} #{h}"), Some(on));
                self.pics.draw(ui, r.id, rect, ("paint", h, on, look), |c| bits::paint(c, h, on, look));
                ring(ui, &r, rect, 13.0);
                if r.clicked() {
                    chosen = Some(h.to_owned());
                }
            }
        });
        ui.add_space(11.0);
        chosen.filter(|c| !c.eq_ignore_ascii_case(now))
    }

    /// A speech bubble with a word in it.
    pub fn bubble(&mut self, ui: &Ui, id: Id, rect: Rect, word: &str, size: f32, (fill, color): (Color32, Color32)) {
        let (w, h) = (rect.width(), rect.height());
        self.pics.draw(ui, id, rect, ("bubble", fill), |c| bits::bubble(c, w, h, ink(fill)));
        let inside = Rect::from_min_max(rect.min + vec2(10.0, 0.0), rect.max - vec2(10.0, 7.0));
        self.center(ui, inside, word, Words { weight: Weight::Black, size, color });
    }
}

const PAINTS: [&str; 9] = ["050505", "FFFFFF", "8A5A3C", "F08A2C", "F3CB57", "D8382E", "F2A0B5", "8E4FD0", "3E86D0"];

/// What a tile shows.
pub enum Face<'a> {
    Style(&'a Style),
    Toy(cat_core::toys::Plaything),
    Sign(Symbol, Color32),
}
pub struct Tile<'a> {
    pub label: &'a str,
    pub face: Face<'a>,
    pub on: bool,
}

/// Everything about a character that changes the small drawings.
fn colours(s: &Style) -> impl std::hash::Hash + '_ {
    (&s.fur, &s.fur2, &s.eye, &s.pupil, &s.inner, &s.outline, &s.accessory_color)
}
/// Everything about a character that changes its picture. Not its name.
pub fn looks(s: &Style) -> String {
    format!("{:?}", Style { id: String::new(), name: String::new(), word: String::new(), ..s.clone() })
}
