//! Languages. Each is one file of texts: `Languages/*.json` inside the app, or one somebody added themselves.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

/// Files that people add may not be longer than this.
pub const MAX_FILE: usize = 1_000_000;

const ENGLISH: &str = include_str!("../../../Languages/en.json");
const SHIPPED: [(&str, &str); 4] = [
    ("es", include_str!("../../../Languages/es.json")),
    ("fr", include_str!("../../../Languages/fr.json")),
    ("ja", include_str!("../../../Languages/ja.json")),
    ("zh-Hans", include_str!("../../../Languages/zh-Hans.json")),
];

type Texts = HashMap<String, String>;

/// Some words differ between the two systems: "key.mac" wins over "key" on a Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Mac,
}

impl Platform {
    const fn ending(self) -> &'static str {
        match self {
            Self::Windows => ".windows",
            Self::Mac => ".mac",
        }
    }
}

/// Why a language file cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    BadJson,
    Empty,
}

impl Problem {
    /// The text that explains it.
    pub const fn key(self) -> &'static str {
        match self {
            Self::BadJson => "language.badJson",
            Self::Empty => "language.badEmpty",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Language {
    /// The code for our own, "added/" and the file's name for others.
    pub id: String,
    pub code: String,
    pub name: String,
    pub author: String,
    pub texts: Texts,
}

impl Language {
    /// Anyone can write one of these files, so nothing in it is trusted:
    /// wrong kinds, huge texts and lost {words} are left out.
    fn read(json: &str, id: &str, english: Option<&Texts>) -> Result<Self, Problem> {
        if json.len() >= MAX_FILE {
            return Err(Problem::BadJson);
        }
        let v: Value = serde_json::from_str(json.trim_start_matches('\u{FEFF}')).map_err(|_| Problem::BadJson)?;
        let file = v.as_object().ok_or(Problem::BadJson)?;
        let line = |k: &str| -> String {
            let s: String =
                file.get(k).and_then(Value::as_str).unwrap_or("").chars().filter(|c| !c.is_control()).collect();
            s.trim().chars().take(40).collect()
        };
        let good = |k: &str, s: &str| {
            let Some(english) = english else { return true };
            let Some(like) = english.get(k).or_else(|| english.get(base(k))) else { return false };
            !s.trim().is_empty() && s.chars().count() <= 600 && slots(like).is_subset(&slots(s))
        };
        let texts: Texts = file
            .get("texts")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| v.as_str().filter(|s| good(k, s)).map(|s| (k.clone(), s.to_owned())))
            .collect();
        let l = Self { id: id.into(), code: line("code"), name: line("language"), author: line("author"), texts };
        if l.name.is_empty() || l.texts.is_empty() { Err(Problem::Empty) } else { Ok(l) }
    }
    /// Somebody added it, and it can be removed again.
    pub fn is_added(&self) -> bool {
        self.id.starts_with("added/")
    }
    /// How many texts it has. Those for one system only don't count.
    pub fn done(&self) -> usize {
        self.texts.keys().filter(|k| base(k) == *k).count()
    }
    /// The name of its file: letters and digits only, so it can never leave its folder.
    fn file_name(&self) -> String {
        let first = if self.code.is_empty() { &self.name } else { &self.code };
        let parts = [first, &self.author].map(|s| s.chars().filter(|c| c.is_alphanumeric() || *c == '-').collect());
        let name = parts.into_iter().filter(|s: &String| !s.is_empty()).collect::<Vec<_>>().join("-");
        format!("{}.json", if name.is_empty() { "language" } else { &name })
    }
}

/// The key without the system at its end.
fn base(key: &str) -> &str {
    key.strip_suffix(".mac").or_else(|| key.strip_suffix(".windows")).unwrap_or(key)
}

/// Splits a text at its {words}: the text before each one, and the word itself.
fn split(s: &str) -> (Vec<(&str, &str)>, &str) {
    let (mut parts, mut done, mut from) = (Vec::new(), 0, 0);
    while let Some(open) = s[from..].find('{').map(|i| from + i) {
        let word = &s[open + 1..];
        let long = word.bytes().take_while(u8::is_ascii_lowercase).count();
        if long > 0 && word[long..].starts_with('}') {
            parts.push((&s[done..open], &word[..long]));
            done = open + long + 2;
            from = done;
        } else {
            from = open + 1;
        }
    }
    (parts, &s[done..])
}
fn slots(s: &str) -> HashSet<&str> {
    split(s).0.into_iter().map(|(_, word)| word).collect()
}

/// Lower case, with every kind of Chinese as either Simplified or Traditional.
fn plain(code: &str) -> String {
    let c = code.replace('_', "-").to_lowercase();
    if c != "zh" && !c.starts_with("zh-") {
        return c;
    }
    let traditional = c.contains("hant") || !c.contains("hans") && ["-tw", "-hk", "-mo"].iter().any(|e| c.ends_with(e));
    if traditional { "zh-hant" } else { "zh-hans" }.into()
}
fn root(plain: &str) -> &str {
    if plain.starts_with("zh") { plain } else { plain.split('-').next().unwrap_or(plain) }
}

/// Every language the app knows, and the one in use.
#[derive(Clone, Debug)]
pub struct Languages {
    platform: Platform,
    /// English first, then by name.
    all: Vec<Language>,
    now: String,
}

impl Languages {
    pub fn new(platform: Platform) -> Self {
        let english = Language::read(ENGLISH, "en", None).expect("en.json is part of the app");
        let mut all = vec![english];
        for (id, json) in SHIPPED {
            all.push(Language::read(json, id, Some(&all[0].texts)).expect("checked by the tests"));
        }
        let mut l = Self { platform, all, now: "en".into() };
        l.sort();
        l
    }
    fn sort(&mut self) {
        self.all[1..].sort_by_cached_key(|l| l.name.to_lowercase());
    }
    pub fn all(&self) -> &[Language] {
        &self.all
    }
    pub fn english(&self) -> &Language {
        &self.all[0]
    }
    pub fn now(&self) -> &Language {
        self.all.iter().find(|l| l.id == self.now).unwrap_or(&self.all[0])
    }

    /// Switches to a language. An unknown one, such as "", follows the computer, whose own languages are in `wanted`.
    pub fn choose<S: AsRef<str>>(&mut self, id: &str, wanted: &[S]) {
        let known = self.all.iter().find(|l| l.id == id);
        self.now = known.or_else(|| self.find(wanted)).unwrap_or(&self.all[0]).id.clone();
    }
    /// The first of the computer's languages that we have. Simplified and Traditional Chinese are never mixed up.
    pub fn find<S: AsRef<str>>(&self, wanted: &[S]) -> Option<&Language> {
        wanted.iter().map(|w| plain(w.as_ref())).filter(|w| !w.is_empty()).find_map(|w| {
            let same = self.all.iter().find(|l| plain(&l.code) == w);
            same.or_else(|| self.all.iter().find(|l| !l.code.is_empty() && root(&plain(&l.code)) == root(&w)))
        })
    }

    /// Takes in a file that somebody added earlier.
    pub fn load(&mut self, file_name: &str, json: &str) -> Result<(), Problem> {
        let l = Language::read(json, &format!("added/{file_name}"), Some(&self.all[0].texts))?;
        self.all.retain(|x| x.id != l.id);
        self.all.push(l);
        self.sort();
        Ok(())
    }
    /// Checks a new file. Returns the language's id, and the name to keep the file under.
    /// A newer file by the same author replaces the old one.
    pub fn add(&mut self, json: &str) -> Result<(String, String), Problem> {
        let file = Language::read(json, "", Some(&self.all[0].texts))?.file_name();
        self.load(&file, json)?;
        Ok((format!("added/{file}"), file))
    }
    /// Our own languages always stay.
    pub fn remove(&mut self, id: &str) {
        self.all.retain(|l| l.id != id || !l.is_added());
    }
    /// The English file, ready to be translated.
    pub fn template() -> String {
        ENGLISH
            .replace("\"language\": \"English\"", "\"language\": \"My language\"")
            .replace("\"code\": \"en\"", "\"code\": \"\"")
            .replace("\"author\": \"brocketdesign\"", "\"author\": \"\"")
    }

    /// The text for a key in the chosen language, or in English.
    pub fn get(&self, key: &str) -> Option<&str> {
        let special = format!("{key}{}", self.platform.ending());
        [self.now(), self.english()]
            .into_iter()
            .find_map(|l| l.texts.get(&special).or_else(|| l.texts.get(key)))
            .map(String::as_str)
    }
    /// The same, or the key itself if there is no such text.
    pub fn text<'a>(&'a self, key: &'a str) -> &'a str {
        self.get(key).unwrap_or(key)
    }
    /// Fills in the {words}: pairs of a word, and what to put there.
    pub fn fill(&self, key: &str, words: &[(&str, &str)]) -> String {
        let (parts, end) = split(self.text(key));
        let mut out = String::new();
        for (before, word) in parts {
            out += before;
            match words.iter().find(|(w, _)| *w == word) {
                Some((_, value)) => out += value,
                None => out += &format!("{{{word}}}"),
            }
        }
        out + end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::Act;
    use crate::style::{Accessory, Animal, Pattern, Power, builtins};
    use crate::toys::Plaything;

    fn languages() -> Languages {
        Languages::new(Platform::Windows)
    }
    fn found(l: &Languages, wanted: &[&str]) -> Option<String> {
        l.find(wanted).map(|l| l.id.clone())
    }

    #[test]
    fn ships_five_complete_languages() {
        let l = languages();
        let names: Vec<_> = l.all().iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["English", "Español", "Français", "日本語", "简体中文"]);
        for l in &l.all()[1..] {
            let gone: Vec<_> = languages()
                .english()
                .texts
                .keys()
                .filter(|k| base(k) == *k && !l.texts.contains_key(*k))
                .cloned()
                .collect();
            assert!(gone.is_empty(), "{}: {gone:?}", l.id);
        }
    }

    #[test]
    fn everything_with_a_name_has_a_text() {
        let l = languages();
        let of = |kind: &str, names: Vec<&str>| names.iter().map(|n| format!("{kind}.{n}")).collect::<Vec<_>>();
        let keys = [
            of("move", Act::ALL.iter().map(|x| x.name()).collect()),
            of("toy", Plaything::ALL.iter().map(|x| x.name()).collect()),
            of("animal", Animal::ALL.iter().map(|x| x.name()).collect()),
            of("pattern", Pattern::ALL.iter().map(|x| x.name()).collect()),
            of("wear", Accessory::ALL.iter().map(|x| x.name()).collect()),
            of("power", Power::ALL.iter().map(|x| x.name()).collect()),
            of("style", builtins().iter().map(|x| x.id.as_str()).collect()),
        ];
        let missing: Vec<_> = keys.iter().flatten().filter(|k| l.get(k).is_none()).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn words_differ_between_the_systems() {
        let (win, mac) = (languages(), Languages::new(Platform::Mac));
        assert_eq!((win.text("menu.off"), mac.text("menu.off")), ("Turn off", "Turn Off"));
        assert_eq!((win.text("cursor.login"), mac.text("cursor.login")), ("Open when I sign in", "Open when I log in"));
        for s in builtins() {
            assert_eq!((s.title(&builtins(), &win), s.says(&win)), (s.name.as_str(), s.word.as_str()));
        }
    }

    #[test]
    fn follows_the_computer() {
        let l = languages();
        for (wanted, id) in [
            (&["fr-CA"][..], Some("fr")),
            (&["zh-CN"], Some("zh-Hans")),
            (&["zh-Hans-SG"], Some("zh-Hans")),
            (&["es_MX"], Some("es")),
            (&["ja"], Some("ja")),
            (&["xx", "ja-JP"], Some("ja")),
            (&["en-GB", "fr"], Some("en")),
            (&[""], None),
            (&["zh-Hant-TW"], None),
            (&["zh-HK"], None),
        ] {
            assert_eq!(found(&l, wanted).as_deref(), id, "{wanted:?}");
        }
    }

    #[test]
    fn own_names_and_words_are_not_translated() {
        let mut l = languages();
        l.choose("fr", &[""]);
        let all = builtins();
        let mut own = all[8].clone();
        assert_eq!((own.title(&all, &l), own.says(&l)), ("Ours", "GROAR !"));
        own.id = "X".into();
        own.word = "Hello".into();
        assert_eq!((own.title(&all, &l), own.says(&l)), ("Bear", "Hello"));
        assert_eq!(l.fill("delete.ask", &[("name", "{name} $1")]), "Supprimer « {name} $1 » ?");
    }

    #[test]
    fn keeps_only_the_good_lines_of_a_file() {
        let l = languages();
        let read = |s: &str| Language::read(s, "t", Some(&l.english().texts));
        let bits = read(
            r#"{"language":"Test","code":"xx","texts":{"tab.style":"Look","delete.ask":"Gone?","nonsense":"x","tab.cursor":5,"edit.nose":" ","menu.off.mac":"Uit"}}"#,
        );
        let expected = [("tab.style", "Look"), ("menu.off.mac", "Uit")].map(|(a, b)| (a.to_owned(), b.to_owned()));
        assert_eq!(bits.unwrap().texts, Texts::from(expected));
        for (file, problem) in [
            ("{", Problem::BadJson),
            ("[]", Problem::BadJson),
            (r#"{"texts":{"tab.style":"x"}}"#, Problem::Empty),
            (r#"{"language":"A","texts":{}}"#, Problem::Empty),
        ] {
            assert_eq!(read(file), Err(problem), "{file}");
        }
        let again = read(&Languages::template()).unwrap();
        assert_eq!((again.texts.len(), again.name.as_str()), (l.english().texts.len(), "My language"));
    }

    #[test]
    fn somebodys_own_language_works() {
        let mut l = languages();
        let file = r#"{"language":"Nederlands","code":"nl","author":"../../An na","texts":{"tab.style":"Stijl"}}"#;
        let (id, name) = l.add(file).unwrap();
        assert_eq!((id.as_str(), name.as_str()), ("added/nl-Anna.json", "nl-Anna.json"));
        assert_eq!(l.add(file).unwrap().0, id);
        assert_eq!(l.all().len(), 6, "adding it again replaces it");
        l.choose(&id, &[""]);
        assert_eq!((l.text("tab.style"), l.text("tab.cursor")), ("Stijl", "Cursor"));
        assert_eq!((found(&l, &["nl-BE"]), l.now().done()), (Some(id.clone()), 1));
        l.remove("fr");
        l.remove(&id);
        assert_eq!((l.all().len(), l.now().id.as_str()), (5, "en"));
    }

    #[test]
    fn finds_words_in_brackets() {
        assert_eq!(split("a {b} {} {C} {{d}e"), (vec![("a ", "b"), (" {} {C} {", "d")], "e"));
        assert_eq!(slots("é{x}{x}"), HashSet::from(["x"]));
    }
}
