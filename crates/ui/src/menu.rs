//! The menu in the menu bar of a Mac: a card with cat ears, in the colour of the character.

use cat_art::bits::{self, Bit};
use cat_art::canvas::{Ink, Shape};
use cat_art::symbols::Symbol;
use cat_core::library::Look;
use cat_core::pose::Act;
use cat_core::style::{Animal, Style};
use egui::{Align, Color32, Event, Id, Key, Rect, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::kit::{Kit, NAME, Words, faded, ring, round};
use crate::model::Model;
use crate::pics::square;
use crate::skin::{DARK, Weight, hex, shade};

/// Room for the shadow around the card.
pub const EDGE: f32 = 18.0;
/// How far the ears stand out.
const EARS: f32 = 24.0;
const CARD: Vec2 = vec2(300.0, 448.0);
/// Where the coloured part ends and the light one begins.
const CHIN: f32 = 134.0;
/// The size of the whole picture.
pub const SIZE: Vec2 = vec2(CARD.x + 2.0 * EDGE, CARD.y + 2.0 * EDGE);

/// What was asked for that the menu can't do itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Yarn,
    Customize,
    Quit,
    /// Let people hear this.
    Sound(Act),
}

pub struct Menu {
    pub kit: Kit,
    /// The style that the strip has scrolled to.
    seen: String,
}

/// The card, with the upper left corner of its box at 0.
fn card() -> Shape {
    let (w, h) = (CARD.x, CARD.y);
    let mut all = Shape::rounded(0.0, EARS, w, h - EARS, 24.0);
    // Both go around the same way as the card, so that nothing is left out where they meet.
    let ear = |at: [(f32, f32); 5]| {
        Shape::new(|p| {
            p.move_to(at[0].0, at[0].1);
            p.line_to(at[1].0, at[1].1);
            p.quad_to(at[2].0, at[2].1, at[3].0, at[3].1);
            p.line_to(at[4].0, at[4].1);
            p.close();
        })
    };
    let base = EARS + 24.0;
    let left = [(0.0, base), (17.0, 7.0), (20.0, -4.0), (29.0, 5.0), (78.0, base)];
    let mut right = left.map(|(x, y)| (w - x, y));
    right.reverse();
    all = all.and(&ear(left)).and(&ear(right));
    all
}
/// The fur that is seen most.
fn fur(s: &Style) -> &str {
    match s.animal {
        Animal::Picture => "F3CB57",
        _ if s.pattern as u8 >= 6 => &s.fur2,
        _ => &s.fur,
    }
}

impl Menu {
    pub fn new(m: &Model) -> Self {
        Self { kit: Kit::new(m.set.look, m.library.current().clone()), seen: String::new() }
    }

    /// `yarn`: whether a ball of yarn is out.
    pub fn show(&mut self, ui: &mut Ui, m: &mut Model, yarn: bool) -> Option<Pick> {
        self.kit.pics.next();
        self.kit.style = m.library.current().clone();
        self.kit.skin.look = m.set.look;
        self.kit.skin.code.clone_from(&m.lang.now().code);
        self.kit.plain(ui);
        let style = self.kit.style.clone();
        let (all, fur) = (ui.max_rect(), hex(fur(&style)));
        let light = self.kit.skin.card();
        self.kit.pics.draw(ui, Id::unique("card"), all, ("card", fur, light), |c| {
            c.shift(EDGE, EDGE);
            let card = card();
            // A soft shadow, made of many faint edges.
            c.apart(|c| {
                c.shift(0.0, 4.0);
                for i in 0..12 {
                    c.line(&card, Ink::grey(0.0, 0.018), 2.0 + 2.2 * i as f32);
                }
            });
            c.line(&card, Ink::grey(0.0, 0.12), 2.0);
            c.fill(&card, crate::kit::ink(fur));
            c.inside(&card, |c| c.fill(&Shape::rounded(-1.0, CHIN, CARD.x + 2.0, CARD.y, 0.0), crate::kit::ink(light)));
        });
        let r = Rect::from_min_size(all.min + Vec2::splat(EDGE), CARD);
        self.head(ui, r, m, fur);
        let mut pick = None;
        self.strip(ui, Rect::from_min_size(r.min + vec2(0.0, CHIN + 14.0), vec2(CARD.x, 56.0)), m);
        let rest = Rect::from_min_max(r.min + vec2(16.0, CHIN + 14.0 + 56.0 + 13.0), r.max - vec2(16.0, 12.0));
        ui.scope_builder(UiBuilder::new().max_rect(rest), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            pick = self.controls(ui, m, yarn);
        });
        let command = |k| {
            let hit = |e: &Event| matches!(e, Event::Key { key, pressed: true, modifiers, .. } if *key == k && modifiers.command);
            ui.input(|i| i.events.iter().any(hit))
        };
        if command(Key::Comma) {
            pick = Some(Pick::Customize);
        } else if command(Key::Q) {
            pick = Some(Pick::Quit);
        }
        pick
    }

    /// The name of the character, its picture, and the switch for all of it.
    fn head(&mut self, ui: &mut Ui, r: Rect, m: &mut Model, fur: Color32) {
        let style = self.kit.style.clone();
        let [red, green, blue] = [fur.r(), fur.g(), fur.b()].map(f32::from);
        let color = if (0.3 * red + 0.59 * green + 0.11 * blue) / 255.0 < 0.55 { Color32::WHITE } else { DARK };
        let face = Rect::from_min_size(pos2(r.right() - 12.0 - 104.0, r.top() + EARS + 6.0), vec2(104.0, 104.0));
        let strength = if m.set.enabled { 1.0 } else { 0.45 };
        faded(ui, strength, |ui| self.kit.thumb(ui, Id::unique("me"), face, &style));

        let (left, width) = (r.left() + 20.0, face.left() - r.left() - 26.0);
        let mut name = Words { weight: Weight::Bold, size: 19.0, color };
        let title = m.title(&style).to_owned();
        let long = self.kit.line(ui, &title, name).size().x;
        name.size *= (width / long).clamp(0.7, 1.0);
        self.kit.write(ui, pos2(left, face.center().y - 24.0), &title, name, width);

        let state = m.lang.text(if m.set.enabled { "state.on" } else { "state.off" }).to_owned();
        let wide = self.kit.line(ui, &state, NAME).size().x + 9.0 + bits::SWITCH.0 + 17.0;
        let pill = Rect::from_min_size(pos2(left, face.center().y - 7.0), vec2(wide, 36.0));
        ui.painter().rect_filled(pill, round(18.0), Color32::WHITE);
        let inside = Rect::from_min_max(pill.min + vec2(11.0, 3.0), pill.max - vec2(5.0, 3.0));
        let switch = ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            self.kit.switch(ui, &state, "Cat Cursor", m.set.enabled, true)
        });
        if switch.inner.on_hover_text("⌃⌥⌘C").clicked() {
            m.set.enabled ^= true;
            m.touch();
        }
    }

    /// Every character, side by side.
    fn strip(&mut self, ui: &mut Ui, r: Rect, m: &mut Model) {
        let (mut chosen, now) = (None, m.library.current().id.clone());
        ui.scope_builder(UiBuilder::new().max_rect(r).id_salt("strip"), |ui| {
            ui.shrink_clip_rect(r);
            let turn = ui.input(|i| i.smooth_scroll_delta());
            if ui.rect_contains_pointer(r) && turn.y != 0.0 {
                ui.input_mut(|i| i.smooth_scroll_delta = vec2(turn.x + turn.y, 0.0));
            }
            let bar = egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
            egui::ScrollArea::horizontal().auto_shrink(false).scroll_bar_visibility(bar).show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    for s in m.library.custom.iter().rev().chain(m.library.builtins()) {
                        let (title, on) = (m.title(s), s.id == now);
                        let (rect, b) = self.kit.press(ui, vec2(56.0, 56.0), title, Some(on));
                        if on && self.seen != now {
                            b.scroll_to_me(Some(Align::Center));
                            self.seen.clone_from(&now);
                        }
                        if ui.is_rect_visible(rect) {
                            let back = if on { self.kit.skin.accent().gamma_multiply(0.4) } else { shade(0.05) };
                            ui.painter().rect_filled(rect, round(14.0), back);
                            self.kit.thumb(ui, Id::unique(("strip", &s.id)), square(rect.center(), 50.0), s);
                            ring(ui, &b, rect.shrink(2.0), 12.0);
                        }
                        if b.on_hover_text(title).clicked() {
                            chosen = Some(s.id.clone());
                        }
                    }
                    ui.add_space(10.0);
                });
            });
        });
        if let Some(id) = chosen {
            // It is in view already.
            self.seen.clone_from(&id);
            m.select(&id);
        }
    }

    fn controls(&mut self, ui: &mut Ui, m: &mut Model, yarn: bool) -> Option<Pick> {
        let mut pick = None;
        let (look, width) = (m.set.look, ui.available_width());
        let text = m.lang.text(if yarn { "menu.yarnAway" } else { "menu.yarnThrow" }).to_owned();
        ui.add_enabled_ui(m.set.enabled, |ui| {
            let (rect, r) = self.kit.press(ui, vec2(width, 48.0), &text, None);
            let strength = if !m.set.enabled {
                0.45
            } else if r.hovered() {
                0.86
            } else {
                1.0
            };
            faded(ui, strength, |ui| {
                ui.painter().rect_filled(rect, round(15.0), self.kit.skin.accent());
                let other = if look == Look::Yarn { "F3CB57" } else { Look::Yarn.accent() };
                let ball = square(pos2(rect.left() + 28.0, rect.center().y), 32.0);
                self.kit.pics.draw(ui, r.id, ball, ("ball", other), |c| {
                    bits::ball(c, 16.0, 16.0, 14.5, Ink::hex(other), 0.0);
                });
                let color = self.kit.skin.ink();
                let words = Words { weight: Weight::Bold, size: 13.5, color };
                let g = self.kit.galley(ui, &text, words, rect.right() - ball.right() - 22.0, 2, Align::LEFT);
                ui.painter().galley(pos2(ball.right() + 10.0, rect.center().y - g.size().y / 2.0), g, color);
            });
            ring(ui, &r, rect, 15.0);
            if r.clicked() {
                pick = Some(Pick::Yarn);
            }
        });
        ui.add_space(13.0);

        let size = m.lang.text("cursor.size").to_owned();
        if self.kit.slider(ui, &size, Bit::Size, (36.0, 150.0), &mut m.set.size).0 {
            m.touch();
        }
        ui.add_space(1.0);
        let sounds = m.lang.text("menu.sounds").to_owned();
        if self.kit.switch(ui, &sounds, &sounds, m.set.sounds, false).clicked() {
            m.set.sounds ^= true;
            m.touch();
            pick = Some(Pick::Sound(Act::Meow));
        }

        // At the lower edge, whatever is above.
        let foot = Rect::from_min_max(pos2(ui.max_rect().left(), ui.max_rect().bottom() - 36.0), ui.max_rect().max);
        let half = (foot.width() - 8.0) / 2.0;
        let buttons = [("menu.customize", Symbol::Brush, Pick::Customize), ("menu.quit", Symbol::Off, Pick::Quit)];
        for (i, (key, sign, what)) in buttons.into_iter().enumerate() {
            let rect = Rect::from_min_size(foot.min + vec2(i as f32 * (half + 8.0), 0.0), vec2(half, 36.0));
            let text = m.lang.text(key).to_owned();
            let r = self.kit.press_at(ui, rect, ui.scope_id().with(key), &text, None);
            ui.painter().rect_filled(rect, round(12.0), shade(if r.hovered() { 0.12 } else { 0.07 }));
            let words = Words { weight: Weight::Semi, size: 12.0, color: DARK };
            let g = self.kit.galley(ui, &text, words, half - 32.0, 2, Align::LEFT);
            let left = rect.center().x - (g.size().x + 19.0) / 2.0;
            self.kit.sign(ui, r.id, square(pos2(left + 6.5, rect.center().y), 13.0), sign, DARK);
            ui.painter().galley(pos2(left + 19.0, rect.center().y - g.size().y / 2.0), g, DARK);
            ring(ui, &r, rect, 12.0);
            if r.clicked() {
                pick = Some(what);
            }
        }
        pick
    }
}
