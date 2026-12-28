//! The window where you pick, change and make characters.

use cat_art::bits::{self, Bit};
use cat_art::effects::Extras;
use cat_art::still;
use cat_core::library::Look;
use cat_core::pose::Act;
use cat_core::style::{Animal, Style};
use egui::{Align, Id, Rect, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::Ask;
use crate::kit::{Kit, Words, faded, ring, round};
use crate::model::Model;
use crate::pics::{Pics, square};
use crate::skin::{DARK, Weight, shade};
use crate::stage::{Stage, VIEW};

/// The size that the window starts with, and the smallest one that still has room for everything.
pub const SIZE: Vec2 = vec2(1000.0, 745.0);
pub const LEAST: Vec2 = vec2(870.0, 690.0);

/// How long the pictures on the tiles wait after the last change, so that dragging a slider stays smooth.
const SETTLE: f64 = 0.18;
/// The edge of the window.
const EDGE: f32 = 20.0;

/// The settings, a few at a time. Their tabs are drawn from the character itself.
pub const TABS: [(&str, Bit); 6] = [
    ("edit.coat", Bit::Coat),
    ("edit.face", Bit::PupilSize),
    ("edit.shape", Bit::Ears),
    ("edit.extras", Bit::Extras),
    ("edit.sticker", Bit::Edge),
    ("tab.cursor", Bit::Size),
];
pub const CURSOR: usize = 5;

pub struct Studio {
    pub kit: Kit,
    pub stage: Stage,
    pub tab: usize,
    /// What the program around the window should do next.
    pub asks: Vec<Ask>,
    pub at_login: bool,
    /// The character as the tiles show it, and since when it is a different one.
    shown: Style,
    settled: f64,
    /// The style that the gallery has scrolled to.
    seen: String,
}

impl Studio {
    pub fn new(m: &Model) -> Self {
        let now = m.library.current();
        Self {
            kit: Kit::new(m.set.look, now.clone()),
            stage: Stage::default(),
            tab: 0,
            asks: Vec::new(),
            at_login: false,
            shown: now.clone(),
            settled: 0.0,
            seen: String::new(),
        }
    }

    /// Forgets every picture: the graphics card has lost them.
    pub fn start_over(&mut self) {
        self.kit.pics = Pics::default();
        self.stage.start_over();
    }

    pub fn show(&mut self, ui: &mut Ui, m: &mut Model) {
        self.kit.pics.next();
        self.dress(ui, m);
        let all = ui.max_rect();
        ui.painter().rect_filled(all, 0.0, self.kit.skin.page());
        let row =
            |top: f32, bottom: f32| Rect::from_min_max(pos2(all.left() + EDGE, top), pos2(all.right() - EDGE, bottom));
        let shelf = all.bottom() - 164.0;
        part(ui, row(all.top() + 14.0, all.top() + 50.0), |ui| self.head(ui, m));
        let (top, right) = (all.top() + 56.0, all.right() - EDGE - 340.0);
        part(ui, Rect::from_min_max(pos2(all.left() + EDGE, top), pos2(right - 18.0, shelf)), |ui| self.left(ui, m));
        part(ui, Rect::from_min_max(pos2(right, top), pos2(all.right() - EDGE, shelf)), |ui| self.right(ui, m));
        part(ui, Rect::from_min_max(pos2(all.left(), shelf + 12.0), all.max), |ui| self.gallery(ui, m));
    }

    /// The chosen design and character colour the whole window.
    fn dress(&mut self, ui: &mut Ui, m: &Model) {
        let (skin, now) = (&mut self.kit.skin, m.library.current());
        skin.look = m.set.look;
        if skin.code != m.lang.now().code {
            skin.code.clone_from(&m.lang.now().code);
        }
        let time = ui.input(|i| i.time);
        if self.kit.style != *now {
            // Another character is shown at once.
            self.settled = if self.kit.style.id == now.id { time + SETTLE } else { time };
            self.kit.style = now.clone();
        }
        if self.shown != self.kit.style {
            if time >= self.settled {
                self.shown = self.kit.style.clone();
            } else {
                ui.ctx().request_repaint();
            }
        }
        self.kit.plain(ui);
    }

    /// The character that the tiles vary.
    pub(crate) fn shown(&self) -> Style {
        self.shown.clone()
    }

    fn head(&mut self, ui: &mut Ui, m: &mut Model) {
        let (r, look) = (ui.max_rect(), m.set.look);
        let (middle, face) = (r.center().y, Rect::from_min_size(r.min, vec2(36.0, 36.0)));
        let shown = &self.shown;
        let what = ("badge", crate::kit::looks(shown), look);
        self.kit.pics.picture(ui, Id::unique("badge"), face, what, |px| still::badge(shown, px, look));
        let title = Words { weight: Weight::Bold, size: 17.0, color: DARK };
        self.kit.write(ui, pos2(face.right() + 10.0, middle), "Cat Cursor", title, 200.0);

        // From right to left, because the texts have different lengths. The keyboard still goes from left to right.
        let state = m.lang.text(if m.set.enabled { "state.on" } else { "state.off" }).to_owned();
        let on = Words { size: 13.0, ..crate::kit::NAME };
        let power = self.kit.line(ui, &state, on).size().x + 9.0 + bits::SWITCH.0;
        let hello = self.hello_width(ui, m);
        let globe = r.right() - power - 18.0 - hello;
        let looks = Rect::from_min_size(pos2(globe - 14.0 - 80.0, middle - 16.0), vec2(80.0, 32.0));
        self.looks(ui, looks, m);
        self.globe(ui, Rect::from_min_size(pos2(globe, r.top()), vec2(hello, r.height())), m);
        let place = Rect::from_min_max(pos2(r.right() - power, middle - 15.0), pos2(r.right() + 1.0, middle + 15.0));
        let switch = part(ui, place, |ui| self.kit.switch(ui, &state, "Cat Cursor", m.set.enabled, true));
        if switch.clicked() {
            m.set.enabled ^= true;
            m.touch();
        }
    }

    /// Which way the settings look and move.
    fn looks(&mut self, ui: &mut Ui, rect: Rect, m: &mut Model) {
        ui.painter().rect_filled(rect, round(16.0), shade(0.08));
        for (i, k) in Look::ALL.iter().copied().enumerate() {
            let place = Rect::from_min_size(rect.min + vec2(2.0 + 40.0 * i as f32, 2.0), vec2(36.0, 28.0));
            let (on, id) = (m.set.look == k, ui.scope_id().with(("look", i)));
            let label = format!("{}: {}", m.lang.text("look.title"), m.lang.text(&format!("look.{}", k.name())));
            let r = self.kit.press_at(ui, place, id, &label, Some(on));
            if on {
                ui.painter().rect_filled(place, round(14.0), egui::Color32::WHITE);
            }
            match k {
                Look::Yarn => {
                    let red = cat_art::canvas::Ink::hex(k.accent());
                    self.kit.pics.draw(ui, id, square(place.center(), 22.0), "ball", |c| {
                        bits::ball(c, 11.0, 11.0, 10.0, red, 0.0);
                    });
                }
                Look::Parts => self.kit.part(ui, id, square(place.center(), 24.0), Bit::Ears, 0.8),
            }
            ring(ui, &r, place, 14.0);
            if r.on_hover_text(&label).clicked() {
                m.set.look = k;
                m.touch();
            }
        }
    }

    /// The preview, and everything the character can do.
    fn left(&mut self, ui: &mut Ui, m: &mut Model) {
        let r = ui.max_rect();
        let view = Rect::from_min_size(pos2((r.center().x - VIEW.x / 2.0).max(r.left()).round(), r.top()), VIEW);
        let style = m.library.current().clone();
        let says = style.says(&m.lang).to_owned();
        let x = Extras { says: &says, code: &m.lang.now().code, look: m.set.look, bones: false };
        self.stage.show(ui, view, &style, &x);

        let bones = m.lang.text("stage.bones").to_owned();
        let size = self.kit.pill_size(ui, &bones);
        let at = Rect::from_min_size(pos2(r.right() - size.x, view.bottom() - size.y), size);
        let turn = Words { weight: Weight::Regular, size: 11.5, color: self.kit.skin.soft() };
        let hint = self.kit.line(ui, m.lang.text("stage.turn"), turn);
        let place = pos2(at.left() - 8.0 - hint.size().x, at.center().y - hint.size().y / 2.0);
        ui.painter().galley(place, hint, turn.color);
        let picture = style.animal == Animal::Picture;
        part_with(ui, UiBuilder::new().max_rect(at), |ui| {
            if picture {
                ui.disable();
            }
            faded(ui, if picture { 0.45 } else { 1.0 }, |ui| {
                if self.kit.pill(ui, &bones, self.stage.bones && !picture, None).clicked() {
                    self.stage.bones ^= true;
                }
            });
        });

        // Rows that wrap, each one in the middle.
        const GAP: f32 = 6.0;
        let acts: Vec<_> =
            Act::ALL.iter().map(|a| (*a, m.lang.text(&format!("move.{}", a.name())).to_owned())).collect();
        let sizes: Vec<_> = acts.iter().map(|(_, t)| self.kit.pill_size(ui, t).x).collect();
        let (mut from, mut y) = (0, view.bottom() + 15.0);
        while from < acts.len() {
            let (mut to, mut width) = (from, -GAP);
            while to < acts.len() && (to == from || width + GAP + sizes[to] <= r.width()) {
                width += GAP + sizes[to];
                to += 1;
            }
            let mut x = r.center().x - width / 2.0;
            for ((act, text), w) in acts[from..to].iter().zip(&sizes[from..to]) {
                let place = Rect::from_min_size(pos2(x, y), vec2(*w, 28.0));
                let on = self.stage.act == *act;
                let r = self.kit.press_at(ui, place, ui.scope_id().with(act.name()), text, on.then_some(true));
                self.kit.draw_pill(ui, place, &r, text, on, None);
                if r.clicked() {
                    self.stage.play(*act, m.set.toy);
                    self.asks.push(Ask::Sound(*act));
                }
                x += w + GAP;
            }
            (from, y) = (to, y + 28.0 + GAP);
        }
    }

    /// The tabs and what is on them.
    fn right(&mut self, ui: &mut Ui, m: &mut Model) {
        let r = ui.max_rect();
        let picture = m.library.current().animal == Animal::Picture;
        let gone = |i: usize| picture && (1..4).contains(&i);
        let open = if gone(self.tab) { 0 } else { self.tab };
        let tabs: Vec<_> = (0..TABS.len()).filter(|i| !gone(*i)).collect();
        let width = (r.width() + 6.0) / tabs.len() as f32 - 6.0;
        for (n, i) in tabs.into_iter().enumerate() {
            let (key, part) = TABS[i];
            let place = Rect::from_min_size(pos2(r.left() + n as f32 * (width + 6.0), r.top()), vec2(width, 44.0));
            let (id, text) = (ui.scope_id().with(key), m.lang.text(key).to_owned());
            let r = self.kit.press_at(ui, place, id, &text, Some(i == open));
            faded(ui, if r.hovered() { 0.86 } else { 1.0 }, |ui| {
                let back = if i == open { self.kit.skin.accent() } else { self.kit.skin.card() };
                ui.painter().rect_filled(place, round(14.0), back);
                self.kit.part(ui, id, square(place.center(), 34.0), part, 0.62);
            });
            ring(ui, &r, place, 14.0);
            if r.on_hover_text(text).clicked() {
                self.tab = i;
            }
        }
        let card = Rect::from_min_max(pos2(r.left(), r.top() + 52.0), r.max);
        ui.painter().rect_filled(card, round(16.0), self.kit.skin.card());
        let inside = card.shrink2(vec2(0.0, 6.0));
        part_with(ui, UiBuilder::new().max_rect(inside).id_salt(("tab", open)), |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                egui::Frame::NONE.inner_margin(egui::Margin { left: 14, right: 16, top: 8, bottom: 8 }).show(
                    ui,
                    |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        let title = Words { weight: Weight::Bold, size: 15.0, color: DARK };
                        self.kit.say(ui, m.lang.text(TABS[open].0), title);
                        ui.add_space(10.0);
                        if open == CURSOR { self.cursor_form(ui, m) } else { self.style_form(ui, m, open) }
                    },
                );
            });
        });
    }

    /// The shelf with every character.
    fn gallery(&mut self, ui: &mut Ui, m: &mut Model) {
        let r = ui.max_rect();
        let (left, right) = (r.left() + EDGE, r.right() - EDGE);
        let title = Words { weight: Weight::Bold, size: 13.0, color: DARK };
        self.kit.write(ui, pos2(left, r.top() + 14.0), m.lang.text("gallery.title"), title, 200.0);

        let own = !m.library.is_builtin(&m.library.current().id);
        let keys = ["gallery.surprise", "gallery.copy", "gallery.delete"];
        let texts: Vec<_> = keys.iter().take(if own { 3 } else { 2 }).map(|k| m.lang.text(k).to_owned()).collect();
        let sizes: Vec<_> = texts.iter().map(|t| self.kit.pill_size(ui, t)).collect();
        let mut x = right - sizes.iter().map(|s| s.x + 8.0).sum::<f32>() + 8.0;
        for (i, (text, size)) in texts.iter().zip(sizes).enumerate() {
            let place = Rect::from_min_size(pos2(x, r.top()), size);
            let b = self.kit.press_at(ui, place, ui.scope_id().with(keys[i]), text, None);
            self.kit.draw_pill(ui, place, &b, text, false, None);
            x += size.x + 8.0;
            if b.clicked() {
                match i {
                    0 => m.surprise(),
                    1 => m.duplicate(),
                    _ => self.asks.push(Ask::Delete(m.library.current().id.clone())),
                }
            }
        }

        let mut chosen = None;
        let now = m.library.current().id.clone();
        let shelf = Rect::from_min_max(pos2(r.left(), r.top() + 36.0), r.max);
        part(ui, shelf, |ui| {
            // The wheel goes sideways here.
            let turn = ui.input(|i| i.smooth_scroll_delta());
            if ui.rect_contains_pointer(shelf) && turn.y != 0.0 {
                ui.input_mut(|i| i.smooth_scroll_delta = vec2(turn.x + turn.y, 0.0));
            }
            egui::ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.horizontal(|ui| {
                    ui.add_space(EDGE);
                    for s in m.library.custom.iter().rev().chain(m.library.builtins()) {
                        let (title, on) = (m.title(s), s.id == now);
                        let (rect, b) = self.kit.press(ui, vec2(86.0, 102.0), title, Some(on));
                        if on && self.seen != now {
                            b.scroll_to_me(Some(Align::Center));
                            self.seen.clone_from(&now);
                        }
                        if b.clicked() {
                            chosen = Some(s.id.clone());
                        }
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let skin = &self.kit.skin;
                        let (back, color) = if on { (skin.accent(), skin.ink()) } else { (skin.card(), DARK) };
                        ui.painter().rect_filled(rect, round(12.0), back);
                        let face = square(pos2(rect.center().x, rect.top() + 42.0), 72.0);
                        // The one that is being changed follows a moment later.
                        let s = if s.id == self.shown.id { &self.shown } else { s };
                        self.kit.thumb(ui, Id::unique(("shelf", &s.id)), face, s);
                        let weight = if on { Weight::Bold } else { Weight::Regular };
                        let words = Words { weight, size: 11.5, color };
                        let g = self.kit.galley(ui, title, words, 78.0, 1, Align::LEFT);
                        let at = pos2(rect.center().x - g.size().x / 2.0, rect.bottom() - 15.0 - g.size().y / 2.0);
                        ui.painter().galley(at, g, color);
                        ring(ui, &b, rect, 12.0);
                    }
                    ui.add_space(EDGE - 8.0);
                });
            });
        });
        if let Some(id) = chosen {
            m.select(&id);
        }
    }

    pub fn play_toy(&mut self, m: &Model) {
        self.stage.play(Act::Play, m.set.toy);
    }
}

/// A part of the window with its own place.
pub(crate) fn part<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    part_with(ui, UiBuilder::new().max_rect(rect), add)
}
pub(crate) fn part_with<R>(ui: &mut Ui, how: UiBuilder, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(how, add).inner
}

impl Kit {
    /// A part of the character, as the tabs show it.
    pub fn part(&mut self, ui: &Ui, id: Id, rect: Rect, part: Bit, f: f32) {
        let s = &self.style;
        let what = ("part", part, &s.fur, &s.fur2, &s.eye, &s.pupil, &s.inner, &s.outline, &s.accessory_color);
        self.pics.draw(ui, id, rect, what, |c| bits::bit(c, part, rect.width(), f, s));
    }

    /// The few things that egui draws by itself: text fields, tooltips, scroll bars, the colour picker.
    pub fn plain(&self, ui: &mut Ui) {
        let (accent, font) = (self.skin.accent(), |size| self.skin.font(Weight::Regular, size));
        let fonts = [font(12.5), font(11.5)];
        let style = |s: &mut egui::Style| {
            s.visuals.override_text_color = Some(DARK);
            s.visuals.selection.bg_fill = accent.gamma_multiply(0.35);
            s.visuals.window_corner_radius = round(12.0);
            s.visuals.menu_corner_radius = round(10.0);
            for (kind, id) in &mut s.text_styles {
                *id = fonts[usize::from(*kind == egui::TextStyle::Small)].clone();
            }
            s.interaction.selectable_labels = false;
            s.spacing.scroll.floating = true;
            s.spacing.scroll.bar_width = 7.0;
            s.spacing.scroll.floating_width = 5.0;
        };
        let known = ui.ctx().data(|d| d.get_temp::<(Look, String)>(Id::unique("dressed")));
        let now = (self.skin.look, self.skin.code.clone());
        if known.as_ref() != Some(&now) {
            ui.ctx().set_theme(egui::Theme::Light);
            ui.ctx().all_styles_mut(style);
            ui.ctx().data_mut(|d| d.insert_temp(Id::unique("dressed"), now));
            ui.set_style(ui.ctx().global_style());
        }
    }
}
