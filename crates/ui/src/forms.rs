//! What is on the tabs of the settings.

use cat_art::bits::Bit;
use cat_art::symbols::Symbol;
use cat_core::lang::Platform;
use cat_core::pose::Act;
use cat_core::style::{Accessory, Animal, Pattern, Power, Style};
use cat_core::toys::Plaything;
use egui::{Rect, Ui, vec2};

use crate::Ask;
use crate::kit::{Face, NAME, Tile, Words, faded};
use crate::model::{Model, PLATFORM};
use crate::skin::{Weight, hex, shade};
use crate::studio::Studio;

impl Studio {
    fn note(&self, ui: &mut Ui, text: &str) {
        let words = Words { weight: Weight::Regular, size: 12.0, color: shade(0.62) };
        self.kit.say(ui, text, words);
        ui.add_space(10.0);
    }
    fn line(&self, ui: &mut Ui) {
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 0.0, shade(0.1));
        ui.add_space(12.0);
    }
    fn check(&mut self, ui: &mut Ui, text: &str, on: bool) -> bool {
        let r = self.kit.switch(ui, text, text, on, false).clicked();
        ui.add_space(7.0);
        r
    }
    fn paint(&mut self, ui: &mut Ui, m: &mut Model, key: &str, get: fn(&mut Style) -> &mut String) {
        let mut now = m.library.current().clone();
        let (text, any) = (m.lang.text(key).to_owned(), m.lang.text("edit.anyColour").to_owned());
        if let Some(h) = self.kit.paints(ui, &text, &any, get(&mut now)) {
            m.edit(|s| *get(s) = h);
        }
    }
    fn slide(
        &mut self,
        ui: &mut Ui,
        m: &mut Model,
        key: &str,
        part: Bit,
        range: (f64, f64),
        get: fn(&mut Style) -> &mut f32,
    ) {
        let mut v = f64::from(*get(&mut m.library.current().clone()));
        let text = m.lang.text(key).to_owned();
        if self.kit.slider(ui, &text, part, range, &mut v).0 {
            m.edit(|s| *get(s) = v as f32);
        }
    }
    /// Choices as pictures of the character itself.
    fn variants<T: Copy + PartialEq + 'static>(
        &mut self,
        ui: &mut Ui,
        m: &Model,
        key: &str,
        (all, now): (&'static [T], T),
        label: impl Fn(T) -> String,
        change: impl Fn(&mut Style, T),
    ) -> Option<T> {
        let styles: Vec<_> = all
            .iter()
            .map(|t| {
                let mut s = self.shown();
                change(&mut s, *t);
                (m.lang.text(&label(*t)).to_owned(), s, *t == now)
            })
            .collect();
        let tiles = styles.iter().map(|(label, s, on)| Tile { label, face: Face::Style(s), on: *on }).collect();
        self.kit.tiles(ui, m.lang.text(key), 4, tiles).map(|i| all[i])
    }

    pub(crate) fn style_form(&mut self, ui: &mut Ui, m: &mut Model, tab: usize) {
        let s = m.library.current().clone();
        match tab {
            0 => self.coat(ui, m, &s),
            1 => {
                self.slide(ui, m, "edit.eyeSize", Bit::EyeSize, (0.6, 1.4), |s| &mut s.eye_size);
                self.slide(ui, m, "edit.pupilSize", Bit::PupilSize, (0.3, 0.95), |s| &mut s.pupil_size);
                self.paint(ui, m, "edit.eyes", |s| &mut s.eye);
                self.paint(ui, m, "edit.pupils", |s| &mut s.pupil);
                if matches!(s.animal, Animal::Cat | Animal::Bunny | Animal::Bear) {
                    let text = m.lang.text("edit.nose").to_owned();
                    if self.check(ui, &text, s.nose) {
                        m.edit(|s| s.nose ^= true);
                    }
                }
            }
            2 => {
                self.slide(ui, m, "edit.body", Bit::Body, (0.8, 1.35), |s| &mut s.chub);
                self.slide(ui, m, "edit.head", Bit::Head, (0.8, 1.25), |s| &mut s.head);
                self.slide(ui, m, "edit.ears", Bit::Ears, (0.5, 1.5), |s| &mut s.ears);
                self.slide(ui, m, "edit.tail", Bit::Tail, (0.4, 1.3), |s| &mut s.tail);
                if !matches!(s.animal, Animal::Bunny | Animal::Bear) {
                    self.slide(ui, m, "edit.fluff", Bit::Fluff, (0.8, 3.0), |s| &mut s.fluff);
                }
            }
            3 => self.extras(ui, m, &s),
            _ => {
                self.slide(ui, m, "edit.edgeWidth", Bit::Edge, (0.0, 2.0), |s| &mut s.outline_width);
                self.paint(ui, m, "edit.edgeColour", |s| &mut s.outline);
                let (text, hint) = (m.lang.text("edit.says"), m.lang.text("word.meow"));
                if let Some(w) = self.kit.field(ui, text, s.says(&m.lang), hint, 10) {
                    m.edit(|s| s.word = w);
                }
                if s.hero == Power::None {
                    self.paint(ui, m, "edit.hearts", |s| &mut s.accent);
                }
            }
        }
    }

    fn coat(&mut self, ui: &mut Ui, m: &mut Model, s: &Style) {
        let text = m.lang.text("edit.name");
        if let Some(name) = self.kit.field(ui, text, m.title(s), text, 40) {
            m.edit(|s| s.name = name);
        }
        if m.library.is_builtin(&s.id) {
            ui.add_space(-4.0);
            self.note(ui, m.lang.text("edit.copyNote"));
        }
        let label = |a: Animal| format!("animal.{}", a.name());
        let turned = self.variants(ui, m, "edit.character", (Animal::ALL, s.animal), label, |s, a| {
            s.animal = a;
            if a == Animal::Picture && s.image_file.as_ref().is_none_or(String::is_empty) && s.emoji.is_empty() {
                s.emoji = "🐸".into();
            }
        });
        if let Some(a) = turned {
            m.edit(|s| {
                // What it says changes along, unless somebody typed something else.
                if s.word == s.animal.word() {
                    s.word = a.word().into();
                }
                match (s.animal, a) {
                    (_, Animal::Fox) => s.fluff = 2.4,
                    (Animal::Fox, _) => s.fluff = 1.0,
                    _ => {}
                }
                s.animal = a;
            });
        }
        if s.animal == Animal::Picture {
            if let Some(typed) = self.kit.field(ui, m.lang.text("edit.emoji"), &s.emoji, "🐸", 40) {
                m.edit(|s| (s.emoji, s.image_file) = (last(&typed), None));
            }
            if PLATFORM == Platform::Mac {
                if self.kit.pill(ui, m.lang.text("edit.emojiList"), false, Some(shade(0.08))).clicked() {
                    self.kit.go_to_field(ui, m.lang.text("edit.emoji"));
                    self.asks.push(Ask::EmojiList);
                }
                ui.add_space(8.0);
            } else {
                self.note(ui, m.lang.text("edit.emojiNote"));
            }
            if self.kit.pill(ui, m.lang.text("edit.ownPicture"), false, Some(shade(0.08))).clicked() {
                self.asks.push(Ask::Picture);
            }
            return;
        }
        let label = |p: Pattern| format!("pattern.{}", p.name());
        let worn = self.variants(ui, m, "edit.pattern", (Pattern::ALL, s.pattern), label, |s, p| s.pattern = p);
        if let Some(p) = worn {
            m.edit(|s| s.pattern = p);
        }
        self.paint(ui, m, "edit.mainColour", |s| &mut s.fur);
        if s.pattern != Pattern::Solid || s.animal == Animal::Bear {
            self.paint(ui, m, "edit.secondColour", |s| &mut s.fur2);
        }
        self.paint(ui, m, "edit.insideEars", |s| &mut s.inner);
    }

    fn extras(&mut self, ui: &mut Ui, m: &mut Model, s: &Style) {
        let label = |a: Accessory| format!("wear.{}", a.name());
        let all = (Accessory::ALL, s.accessory);
        if let Some(a) = self.variants(ui, m, "edit.wearing", all, label, |s, a| s.accessory = a) {
            m.edit(|s| s.accessory = a);
        }
        if s.accessory != Accessory::None || matches!(s.pattern, Pattern::Suit | Pattern::Hood) {
            self.paint(ui, m, "edit.itsColour", |s| &mut s.accessory_color);
        }
        let powers: Vec<_> =
            Power::ALL.iter().map(|p| m.lang.text(&format!("power.{}", p.name())).to_owned()).collect();
        let ink = self.kit.skin.ink();
        let sign = |p: Power| Face::Sign(Symbol::Power(p), if p == s.hero { ink } else { hex(&s.accent) });
        let tiles = Power::ALL.iter().zip(&powers);
        let tiles = tiles.map(|(p, label)| Tile { label, face: sign(*p), on: *p == s.hero }).collect();
        if let Some(i) = self.kit.tiles(ui, m.lang.text("edit.power"), 4, tiles) {
            m.edit(|s| s.hero = Power::ALL[i]);
        }
        if s.hero != Power::None {
            self.paint(ui, m, "edit.powerColour", |s| &mut s.accent);
        }
    }

    pub(crate) fn cursor_form(&mut self, ui: &mut Ui, m: &mut Model) {
        let before = m.set.clone();
        let t = |m: &Model, key: &str| m.lang.text(key).to_owned();
        self.kit.slider(ui, m.lang.text("cursor.size"), Bit::Size, (36.0, 150.0), &mut m.set.size);
        self.kit.slider(ui, m.lang.text("cursor.opacity"), Bit::Opacity, (0.3, 1.0), &mut m.set.opacity);
        self.line(ui);
        self.toys(ui, m);
        self.line(ui);
        m.set.hide_pointer ^= self.check(ui, &t(m, "cursor.hideArrow"), m.set.hide_pointer);
        when(ui, m.set.hide_pointer, |ui| m.set.show_dot ^= self.check(ui, m.lang.text("cursor.dot"), m.set.show_dot));
        m.set.hide_typing ^= self.check(ui, &t(m, "cursor.typing"), m.set.hide_typing);
        m.set.naps ^= self.check(ui, &t(m, "cursor.naps"), m.set.naps);
        self.line(ui);
        if self.check(ui, &t(m, "cursor.sounds"), m.set.sounds) {
            m.set.sounds ^= true;
            self.asks.push(Ask::Sound(Act::Meow));
        }
        ui.add_space(3.0);
        when(ui, m.set.sounds, |ui| {
            let volume = (0.05, 1.0);
            let r = self.kit.slider(ui, m.lang.text("cursor.volume"), Bit::Volume, volume, &mut m.set.sound_volume);
            if r.1 {
                self.asks.push(Ask::Sound(Act::Meow));
            }
        });
        self.line(ui);
        if self.check(ui, &t(m, "cursor.login"), self.at_login) {
            self.asks.push(Ask::AtLogin(!self.at_login));
        }
        self.line(ui);
        self.kit.say(ui, m.lang.text("cursor.reactsTitle"), Words { weight: Weight::Bold, ..NAME });
        ui.add_space(6.0);
        for key in ["click", "drag", "scroll", "volume", "gentle", "hard", "opening", "alone"] {
            self.note(ui, m.lang.text(&format!("reacts.{key}")));
            ui.add_space(-7.0);
        }
        ui.add_space(9.0);
        let keys = match PLATFORM {
            Platform::Windows => "Ctrl + Alt + Shift + C",
            Platform::Mac => "Control-Option-Command-C",
        };
        self.note(ui, &m.lang.fill("cursor.shortcut", &[("keys", keys)]));
        if m.set != before {
            m.touch();
        }
    }
    fn toys(&mut self, ui: &mut Ui, m: &mut Model) {
        let names: Vec<_> =
            Plaything::ALL.iter().map(|p| m.lang.text(&format!("toy.{}", p.name())).to_owned()).collect();
        let tiles = Plaything::ALL.iter().zip(&names);
        let tiles = tiles.map(|(p, label)| Tile { label, face: Face::Toy(*p), on: *p == m.set.toy }).collect();
        if let Some(i) = self.kit.tiles(ui, m.lang.text("toy.title"), 3, tiles) {
            m.set.toy = Plaything::ALL[i];
            if m.set.toy != Plaything::None {
                self.play_toy(m); // Shows it at once.
            }
        }
        self.note(ui, m.lang.text("toy.note"));
    }
}

/// Something that can only be used when something else is switched on.
fn when(ui: &mut Ui, on: bool, add: impl FnOnce(&mut Ui)) {
    let all: Rect = ui.available_rect_before_wrap();
    ui.scope_builder(egui::UiBuilder::new().max_rect(all), |ui| {
        if !on {
            ui.disable();
        }
        faded(ui, if on { 1.0 } else { 0.45 }, add);
    });
}

/// The last emoji of a text. One emoji can be several characters.
fn last(typed: &str) -> String {
    const JOINER: char = '\u{200D}';
    const PICTURE: char = '\u{FE0F}';
    let modifies = |c: char| {
        c == PICTURE
            || c == JOINER
            || ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
            || ('\u{E0020}'..='\u{E007F}').contains(&c)
    };
    let flag = |c: char| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c);
    let mut out = String::new();
    for c in typed.trim().chars() {
        let half = out.chars().count() == 1 && out.chars().all(flag) && flag(c);
        if !(modifies(c) || out.ends_with(JOINER) || half) {
            out.clear();
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::last;

    #[test]
    fn only_the_last_emoji_stays() {
        for (typed, kept) in [
            ("", ""),
            ("🐸", "🐸"),
            ("🐸🦊", "🦊"),
            ("🐸👨‍👩‍👧", "👨‍👩‍👧"),
            ("a❤️", "❤️"),
            ("👍👍🏽", "👍🏽"),
            ("🇫🇷🇯🇵", "🇯🇵"),
            ("🐸ab ", "b"),
        ] {
            assert_eq!(last(typed), kept, "{typed}");
        }
    }
}
