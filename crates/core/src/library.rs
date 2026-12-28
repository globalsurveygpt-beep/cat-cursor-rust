//! What people have chosen and made: the settings, and the collection of styles.

use serde_json::{Map, Value};

use crate::lang::Languages;
use crate::named::named;
use crate::rng::Rng;
use crate::style::{Style, builtins};
use crate::toys::Plaything;

named! {
    /// The two designs of the settings window.
    Look { Yarn = "yarn", Parts = "parts" }
}

impl Look {
    /// The design's main colour.
    pub const fn accent(self) -> &'static str {
        match self {
            Self::Yarn => "C23A54",
            Self::Parts => "E5B437",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The id of the chosen style.
    pub selected: String,
    /// Empty follows the computer.
    pub language: String,
    pub look: Look,
    pub toy: Plaything,
    pub enabled: bool,
    pub hide_pointer: bool,
    pub show_dot: bool,
    pub hide_typing: bool,
    pub naps: bool,
    pub sounds: bool,
    /// Per cent of the drawing's own size.
    pub size: f64,
    pub opacity: f64,
    pub sound_volume: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            selected: "midnight".into(),
            language: String::new(),
            look: Look::Yarn,
            toy: Plaything::Yarn,
            enabled: true,
            hide_pointer: true,
            show_dot: true,
            hide_typing: true,
            naps: true,
            sounds: true,
            size: 72.0,
            opacity: 1.0,
            sound_volume: 0.5,
        }
    }
}

impl Settings {
    /// The same file that the C# app wrote.
    pub fn to_json(&self) -> String {
        let mut m = Map::new();
        let mut put = |k: &str, v: Value| m.insert(k.into(), v);
        put("selected", self.selected.as_str().into());
        put("language", self.language.as_str().into());
        put("look", self.look.name().into());
        put("toy", self.toy.name().into());
        put("enabled", self.enabled.into());
        put("hidePointer", self.hide_pointer.into());
        put("showDot", self.show_dot.into());
        put("hideTyping", self.hide_typing.into());
        put("naps", self.naps.into());
        put("sounds", self.sounds.into());
        put("size", self.size.into());
        put("opacity", self.opacity.into());
        put("soundVolume", self.sound_volume.into());
        Value::Object(m).to_string()
    }
    /// Whatever is missing or makes no sense keeps its usual value.
    pub fn from_json(json: &str) -> Self {
        let (mut s, file) = (Self::default(), serde_json::from_str(json).unwrap_or(Value::Null));
        let text = |k: &str| file.get(k).and_then(Value::as_str);
        let yes = |k: &str, to: &mut bool| *to = file.get(k).and_then(Value::as_bool).unwrap_or(*to);
        let number = |k: &str, to: &mut f64, low: f64, high: f64| {
            *to = file.get(k).and_then(Value::as_f64).unwrap_or(*to).clamp(low, high);
        };
        s.selected = text("selected").map_or(s.selected, Into::into);
        s.language = text("language").map_or(s.language, Into::into);
        s.look = text("look").and_then(Look::from_name).unwrap_or(s.look);
        s.toy = text("toy").and_then(Plaything::from_name).unwrap_or(s.toy);
        yes("enabled", &mut s.enabled);
        yes("hidePointer", &mut s.hide_pointer);
        yes("showDot", &mut s.show_dot);
        yes("hideTyping", &mut s.hide_typing);
        yes("naps", &mut s.naps);
        yes("sounds", &mut s.sounds);
        number("size", &mut s.size, 36.0, 150.0);
        number("opacity", &mut s.opacity, 0.3, 1.0);
        number("soundVolume", &mut s.sound_volume, 0.05, 1.0);
        s
    }
}

/// The built-in styles and those people made. The built-in ones never change.
#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    builtins: Vec<Style>,
    pub custom: Vec<Style>,
    selected: String,
}

impl Library {
    pub fn new(custom: Vec<Style>, selected: &str) -> Self {
        Self { builtins: builtins(), custom, selected: selected.into() }
    }
    /// Reads styles.json. `None` means it is damaged: keep a copy of it before saving over it.
    pub fn read(json: &str, rng: &mut Rng) -> Option<Vec<Style>> {
        let file: Value = serde_json::from_str(json).ok()?;
        Some(file.as_array()?.iter().filter_map(|v| Style::from_json(v, rng)).collect())
    }
    pub fn to_json(&self) -> String {
        Value::Array(self.custom.iter().map(Style::to_json).collect()).to_string()
    }

    pub fn builtins(&self) -> &[Style] {
        &self.builtins
    }
    pub fn all(&self) -> impl Iterator<Item = &Style> {
        self.builtins.iter().chain(&self.custom)
    }
    pub fn is_builtin(&self, id: &str) -> bool {
        self.builtins.iter().any(|b| b.id == id)
    }
    pub fn current(&self) -> &Style {
        let same = |s: &&Style| s.id == self.selected;
        self.custom.iter().find(same).or_else(|| self.builtins.iter().find(same)).unwrap_or(&self.builtins[0])
    }
    pub fn select(&mut self, id: &str) {
        self.selected = id.into();
    }

    /// Changes the current style. Changing a built-in one makes a copy first, so the originals always stay.
    pub fn edit(&mut self, change: impl FnOnce(&mut Style), lang: &Languages, rng: &mut Rng) {
        let old = self.current();
        let mut s = old.clone();
        change(&mut s);
        if s == *old {
            return;
        }
        if self.is_builtin(&s.id) {
            if s.name == old.name {
                s.name = lang.fill("edit.copyName", &[("name", old.title(&self.builtins, lang))]);
            }
            s.id = rng.uuid();
            self.add(s);
        } else if let Some(at) = self.custom.iter_mut().find(|c| c.id == s.id) {
            *at = s;
        }
    }
    pub fn add(&mut self, s: Style) {
        self.selected.clone_from(&s.id);
        self.custom.push(s);
    }
    pub fn duplicate(&mut self, lang: &Languages, rng: &mut Rng) {
        let now = self.current();
        let name = copy_name(now.title(&self.builtins, lang), lang);
        self.add(Style { id: rng.uuid(), name, ..now.clone() });
    }
    pub fn remove(&mut self, id: &str) {
        self.custom.retain(|s| s.id != id);
        if self.selected == id {
            self.selected.clone_from(&self.builtins[0].id);
        }
    }
}

/// "My Fox", and not "My My Fox" for a copy of a copy.
fn copy_name(name: &str, lang: &Languages) -> String {
    let around = lang.text("edit.copyName").split_once("{name}").unwrap_or_default();
    let inside = name.strip_prefix(around.0).and_then(|n| n.strip_suffix(around.1));
    if around != ("", "") && inside.is_some_and(|n| !n.is_empty()) {
        name.into()
    } else {
        lang.fill("edit.copyName", &[("name", name)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Platform;

    fn start() -> (Library, Languages, Rng) {
        (Library::new(vec![], "midnight"), Languages::new(Platform::Windows), Rng::new(1))
    }

    #[test]
    fn editing_a_builtin_makes_one_copy() {
        let (mut l, lang, mut r) = start();
        l.select("marmalade");
        l.edit(|_| {}, &lang, &mut r);
        assert!(l.custom.is_empty(), "nothing changed");
        l.edit(|s| s.fur = "3366FF".into(), &lang, &mut r);
        assert_eq!((l.custom.len(), l.current().name.as_str()), (1, "My Marmalade"));
        l.edit(|s| s.name = "Blue".into(), &lang, &mut r);
        assert_eq!((l.custom.len(), l.current().name.as_str(), l.current().fur.as_str()), (1, "Blue", "3366FF"));
        assert_eq!(l.builtins()[1].fur, "F08C2E");

        let again = Library::new(Library::read(&l.to_json(), &mut r).unwrap(), &l.current().id);
        assert_eq!(again, l, "survives a restart");
        l.remove(&l.current().id.clone());
        assert_eq!((l.custom.len(), l.current().id.as_str()), (0, "midnight"));
    }

    #[test]
    fn a_copy_of_a_copy_keeps_its_name() {
        let (mut l, mut lang, mut r) = start();
        lang.choose("fr", &[""]);
        l.select("bear");
        l.duplicate(&lang, &mut r);
        assert_eq!(l.current().name, "Ours à moi");
        l.duplicate(&lang, &mut r);
        assert_eq!((l.current().name.as_str(), l.custom.len()), ("Ours à moi", 2));
    }

    #[test]
    fn one_bad_style_does_not_cost_the_others() {
        let mut r = Rng::new(1);
        let file = r#"[{"id":"A","name":"One","accessory":"jetpack"}, 5, {"id":"B","name":"Two"}]"#;
        let names: Vec<_> = Library::read(file, &mut r).unwrap().into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["One", "Two"]);
        assert_eq!((Library::read("[{", &mut r), Library::read("{}", &mut r)), (None, None));
    }

    #[test]
    fn settings_survive_a_restart() {
        let s = Settings {
            language: "fr".into(),
            look: Look::Parts,
            toy: Plaything::Fish,
            sounds: false,
            sound_volume: 0.3,
            size: 100.0,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&s.to_json()), s);
        assert_eq!(Settings::from_json("{"), Settings::default());
        let odd = Settings::from_json(r#"{"size":9000,"opacity":0,"naps":"maybe","toy":"laser","sounds":false}"#);
        assert_eq!(odd, Settings { size: 150.0, opacity: 0.3, sounds: false, ..Settings::default() });
    }
}
