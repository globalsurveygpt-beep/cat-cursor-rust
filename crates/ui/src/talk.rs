//! Which language the app speaks. Every language shows how its cats say hello.

use cat_art::bits;
use cat_art::symbols::Symbol;
use cat_core::lang::Language;
use egui::{Align, Id, Rect, Response, Ui, Vec2, pos2, vec2};

use crate::Ask;
use crate::kit::{Words, faded, ring, round};
use crate::model::Model;
use crate::skin::{DARK, Weight, shade};
use crate::studio::Studio;

const HELLO: f32 = 11.5;

/// How the cats say hello in a language.
fn meow<'a>(l: &'a Language, m: &'a Model) -> &'a str {
    l.texts.get("word.meow").or_else(|| m.lang.english().texts.get("word.meow")).map_or("MEOW!", String::as_str)
}

impl Studio {
    fn word(&self) -> Words {
        Words { weight: Weight::Black, size: HELLO, color: DARK }
    }
    fn own_name(&self) -> Words {
        Words { weight: Weight::Semi, size: 13.0, color: DARK }
    }
    pub(crate) fn hello_width(&self, ui: &Ui, m: &Model) -> f32 {
        let word = self.kit.line(ui, m.lang.text("word.meow"), self.word()).size().x + 20.0;
        (word + 7.0 + self.kit.line(ui, &m.lang.now().name, self.own_name()).size().x).ceil() + 1.0
    }

    /// People who can't read the current language still find it by its name.
    pub(crate) fn globe(&mut self, ui: &mut Ui, rect: Rect, m: &mut Model) {
        let label = format!("{}: {}", m.lang.text("language.title"), m.lang.now().name);
        let r = self.kit.press_at(ui, rect, ui.scope_id().with("globe"), &label, None);
        faded(ui, if r.hovered() { 0.86 } else { 1.0 }, |ui| {
            let (word, name) = (m.lang.text("word.meow"), &m.lang.now().name);
            let width = self.kit.line(ui, word, self.word()).size().x + 20.0;
            let bubble = Rect::from_min_size(pos2(rect.left(), rect.center().y - 13.0), vec2(width, 30.0));
            self.kit.bubble(ui, r.id, bubble, word, HELLO, (egui::Color32::WHITE, DARK));
            self.kit.write(ui, pos2(bubble.right() + 7.0, rect.center().y), name, self.own_name(), f32::INFINITY);
        });
        ring(ui, &r, rect, 10.0);

        let frame = egui::Frame::new()
            .fill(self.kit.skin.card())
            .corner_radius(round(16.0))
            .stroke(egui::Stroke::new(1.0, shade(0.14)))
            .shadow(egui::Shadow { offset: [0, 4], blur: 18, spread: 0, color: shade(0.18) })
            .inner_margin(egui::Margin { left: 16, right: 16, top: 14, bottom: 10 });
        egui::Popup::from_toggle_button_response(&r)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .frame(frame)
            .gap(6.0)
            .width(284.0)
            .show(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.set_width(284.0);
                if self.languages(ui, m) {
                    ui.close();
                }
            });
    }

    /// Everything there is to choose. Returns whether something was chosen.
    fn languages(&mut self, ui: &mut Ui, m: &mut Model) -> bool {
        let title = Words { weight: Weight::Bold, size: 15.0, color: DARK };
        self.kit.say(ui, m.lang.text("language.title"), title);
        ui.add_space(10.0);
        let known = |id: &str| m.lang.all().iter().any(|l| l.id == id);
        let now = if known(&m.set.language) { m.set.language.clone() } else { String::new() };
        let own = m.lang.find(&m.wanted).unwrap_or(m.lang.english());
        let mut cards = vec![(String::new(), meow(own, m).to_owned(), m.lang.text("language.auto").to_owned())];
        for l in m.lang.all() {
            let by = l.is_added() && !l.author.is_empty();
            let name = if by { format!("{} ({})", l.name, l.author) } else { l.name.clone() };
            cards.push((l.id.clone(), meow(l, m).to_owned(), name));
        }

        let mut chosen = None;
        egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
            for row in cards.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for (id, word, name) in row {
                        if self.card(ui, word, name, *id == now).clicked() {
                            chosen = Some(id.clone());
                        }
                    }
                });
                ui.add_space(12.0);
            }
        });
        let mut done = chosen.is_some();
        if let Some(id) = chosen {
            m.use_language(&id);
        }
        let mut acts = vec![
            ("language.add", Symbol::Plus, Ask::AddLanguage),
            ("language.create", Symbol::Pencil, Ask::CreateLanguage),
        ];
        if m.lang.now().is_added() {
            acts.push(("language.remove", Symbol::Bin, Ask::RemoveLanguage));
        }
        for (key, sign, ask) in acts {
            let text = m.lang.text(key);
            let (rect, r) = self.kit.press(ui, vec2(284.0, 30.0), text, None);
            ui.painter().rect_filled(rect, round(9.0), shade(if r.hovered() { 0.1 } else { 0.06 }));
            let at = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(14.0, 14.0));
            self.kit.sign(ui, r.id, at, sign, DARK);
            let words = Words { weight: Weight::Semi, size: 12.5, color: DARK };
            self.kit.write(ui, pos2(rect.left() + 32.0, rect.center().y), text, words, 244.0);
            ring(ui, &r, rect, 9.0);
            ui.add_space(6.0);
            if r.clicked() {
                self.asks.push(ask);
                done = true;
            }
        }
        done
    }

    fn card(&mut self, ui: &mut Ui, word: &str, name: &str, on: bool) -> Response {
        let weight = if on { Weight::Bold } else { Weight::Regular };
        let g = self.kit.galley(ui, name, Words { weight, size: 12.5, color: DARK }, 109.0, 2, Align::LEFT);
        let high = 49.0 + g.size().y.max(22.0);
        let (rect, r) = self.kit.press(ui, vec2(136.0, high), name, Some(on));
        let bubble = Rect::from_min_size(rect.min, vec2(136.0, 46.0));
        let skin = &self.kit.skin;
        let colors = if on { (skin.accent(), skin.ink()) } else { (egui::Color32::WHITE, DARK) };
        self.kit.bubble(ui, r.id.with("word"), bubble, word, 17.0, colors);
        let face = Rect::from_min_size(rect.min + vec2(0.0, 49.0), vec2(22.0, 22.0));
        self.kit.head(ui, r.id.with("face"), face);
        let line = pos2(face.right() + 5.0, face.center().y - g.size().y.min(22.0) / 2.0);
        ui.painter().galley(line, g, DARK);
        ring(ui, &r, rect, 12.0);
        r
    }
}

impl crate::kit::Kit {
    /// The character's face, as on the switches.
    pub fn head(&mut self, ui: &Ui, id: Id, rect: Rect) {
        let s = &self.style;
        let what = ("face", &s.fur, &s.eye, &s.pupil);
        let side = rect.width();
        self.pics.draw(ui, id, rect, what, |c| bits::face(c, side / 2.0, side * 0.58, side / 44.0, s));
    }
}
