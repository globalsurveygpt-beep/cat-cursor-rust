//! What people have chosen, where it is kept, and what the cat has to know of it.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use cat_core::lang::{Languages, Platform};
use cat_core::library::{Library, Settings};
use cat_core::rng::Rng;
use cat_core::style::{Animal, Style};

/// The app is only made for these two. Elsewhere, only its parts are tested.
pub const PLATFORM: Platform = if cfg!(target_os = "macos") { Platform::Mac } else { Platform::Windows };

/// How long after the last change everything is written down.
pub const SAVE_AFTER: std::time::Duration = std::time::Duration::from_millis(400);

/// Where the languages are that people have added. The older apps gave the folder these names.
const LANGUAGES: &str = if cfg!(target_os = "macos") { "Languages" } else { "languages" };

/// What the cat on the screen needs to know.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    pub set: Settings,
    pub style: Style,
    /// What it shouts, and in which language.
    pub says: String,
    pub code: String,
}

pub struct Model {
    pub folder: PathBuf,
    pub set: Settings,
    pub library: Library,
    pub lang: Languages,
    pub rng: Rng,
    /// The languages of the computer, best one first.
    pub wanted: Vec<String>,
    changed: Option<Instant>,
    news: bool,
}

/// A number to start random things with.
pub fn seed() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    now.as_nanos() as u64 ^ u64::from(std::process::id()) << 40
}

impl Model {
    /// Reads everything in the folder. Whatever is missing or damaged keeps its usual value.
    pub fn load(folder: &Path, wanted: Vec<String>) -> Self {
        let _ = fs::create_dir_all(folder);
        cat_art::sticker::pictures_in(folder);
        let set = Settings::from_json(&fs::read_to_string(folder.join("settings.json")).unwrap_or_default());
        let mut m = Self {
            folder: folder.to_owned(),
            library: Library::new(Vec::new(), &set.selected),
            set,
            lang: Languages::new(PLATFORM),
            rng: Rng::new(seed()),
            wanted,
            changed: None,
            news: false,
        };
        m.read_languages();
        let file = folder.join("styles.json");
        if let Ok(json) = fs::read_to_string(&file) {
            match Library::read(&json, &mut m.rng) {
                Some(custom) => m.library.custom = custom,
                // Somebody may still be able to repair it.
                None => {
                    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                    let _ = fs::copy(&file, folder.join(format!("styles-unreadable-{now}.json")));
                }
            }
        }
        m
    }

    /// Looks for languages that people have added.
    pub fn read_languages(&mut self) {
        self.lang = Languages::new(PLATFORM);
        let files = fs::read_dir(self.folder.join(LANGUAGES)).into_iter().flatten().flatten();
        let mut files: Vec<_> =
            files.map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        files.sort();
        for file in files {
            let small = fs::metadata(&file).is_ok_and(|m| m.len() < cat_core::lang::MAX_FILE as u64);
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            if let Some(json) = small.then(|| fs::read_to_string(&file).ok()).flatten() {
                // One that can't be used is left where it is.
                let _ = self.lang.load(&name, &json);
            }
        }
        self.speak();
    }
    /// Chooses the language that the settings ask for.
    pub fn speak(&mut self) {
        self.lang.choose(&self.set.language, &self.wanted);
    }

    /// Everything in one line, for the other half of the app.
    pub fn state(&self) -> (String, String) {
        (self.set.to_json(), self.library.to_json())
    }
    /// Takes over what the other half says.
    pub fn accept(&mut self, settings: &str, styles: &str) {
        self.set = Settings::from_json(settings);
        if let Some(custom) = Library::read(styles, &mut self.rng) {
            self.library.custom = custom;
        }
        self.library.select(&self.set.selected);
        self.speak();
        self.touch();
    }

    /// Call it after every change. The files are written a moment later.
    pub fn touch(&mut self) {
        self.set.selected.clone_from(&self.library.current().id);
        self.changed = Some(Instant::now());
        self.news = true;
    }
    /// Whether anything was changed since the last time somebody asked.
    pub fn news(&mut self) -> bool {
        std::mem::take(&mut self.news)
    }
    /// How long until something has to be saved.
    pub fn due(&self) -> Option<std::time::Duration> {
        self.changed.map(|t| SAVE_AFTER.saturating_sub(t.elapsed()))
    }
    pub fn save(&mut self) {
        // A full disk or a locked file is tried again at the next change.
        let _ = write(&self.folder.join("settings.json"), &self.set.to_json());
        let _ = write(&self.folder.join("styles.json"), &self.library.to_json());
        self.changed = None;
    }

    pub fn wish(&self) -> Wish {
        let style = self.library.current().clone();
        Wish {
            set: self.set.clone(),
            says: style.says(&self.lang).to_owned(),
            code: self.lang.now().code.clone(),
            style,
        }
    }
    pub fn select(&mut self, id: &str) {
        self.library.select(id);
        self.touch();
    }
    /// Changes the current style. The built-in ones stay as they are: those are copied first.
    pub fn edit(&mut self, change: impl FnOnce(&mut Style)) {
        self.library.edit(change, &self.lang, &mut self.rng);
        self.touch();
    }
    pub fn duplicate(&mut self) {
        self.library.duplicate(&self.lang, &mut self.rng);
        self.touch();
    }
    pub fn surprise(&mut self) {
        self.library.add(Style::surprise(&mut self.rng, &self.lang));
        self.touch();
    }
    pub fn remove(&mut self, id: &str) {
        self.library.remove(id);
        self.touch();
    }
    /// Copies a picture into our folder, and turns the character into it.
    pub fn use_picture(&mut self, file: &Path) -> std::io::Result<()> {
        let ending = file.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let name = self.rng.uuid() + &ending;
        fs::copy(file, self.folder.join(&name))?;
        self.edit(|s| (s.animal, s.image_file) = (Animal::Picture, Some(name)));
        Ok(())
    }

    pub fn use_language(&mut self, id: &str) {
        self.set.language = id.into();
        self.speak();
        self.touch();
    }
    /// Keeps a language file that somebody made, and speaks it. Returns what to tell people.
    pub fn add_language(&mut self, file: &Path) -> std::io::Result<String> {
        let small = fs::metadata(file)?.len() < cat_core::lang::MAX_FILE as u64;
        let json = if small { fs::read(file)? } else { Vec::new() };
        let json = String::from_utf8_lossy(&json).into_owned();
        Ok(match self.lang.add(&json) {
            Ok((id, name)) => {
                let folder = self.folder.join(LANGUAGES);
                fs::create_dir_all(&folder)?;
                write(&folder.join(name), &json)?;
                self.use_language(&id);
                let (l, all) = (self.lang.now(), self.lang.english());
                let (done, total) = (l.done().to_string(), all.done().to_string());
                self.lang.fill("language.added", &[("name", &l.name), ("done", &done), ("total", &total)])
            }
            Err(e) => self.lang.fill("language.bad", &[("reason", self.lang.text(e.key()))]),
        })
    }
    /// Goes back to the computer's language. The file is kept under another ending, so a mistake can be undone.
    pub fn remove_language(&mut self) -> std::io::Result<()> {
        let id = self.lang.now().id.clone();
        if let Some(name) = id.strip_prefix("added/") {
            let file = self.folder.join(LANGUAGES).join(name);
            fs::rename(&file, file.with_extension("json.removed"))?;
            self.lang.remove(&id);
            self.use_language("");
        }
        Ok(())
    }

    /// The name of a style in the language of the app.
    pub fn title<'a>(&'a self, s: &'a Style) -> &'a str {
        s.title(self.library.builtins(), &self.lang)
    }
}

/// Writes a file so that there is always a whole one, even if the computer goes off in the middle.
pub fn write(file: &Path, text: &str) -> std::io::Result<()> {
    let mut new = file.as_os_str().to_owned();
    new.push(".new");
    fs::write(&new, text)?;
    fs::rename(&new, file)
}

/// Where everything is kept. Tests set CATCURSOR_DIR and get their own settings, so they never touch the real ones.
pub fn folder() -> PathBuf {
    if let Some(own) = std::env::var_os("CATCURSOR_DIR") {
        return own.into();
    }
    let home = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_default());
    match PLATFORM {
        Platform::Windows => home("APPDATA").join("Cat Cursor"),
        Platform::Mac => home("HOME").join("Library/Application Support/Cat Cursor"),
    }
}

/// Adds a line to errors.txt, which people can send along when something went wrong.
pub fn note(what: &str) {
    use std::io::Write as _;
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let file = fs::OpenOptions::new().create(true).append(true).open(folder().join("errors.txt"));
    let _ = file.and_then(|mut f| writeln!(f, "{} v{} {what}\n", date(seconds), env!("CARGO_PKG_VERSION")));
}
/// A date and time in UTC, such as 2026-12-28 04:03:49.
fn date(seconds: u64) -> String {
    let (days, s) = ((seconds / 86400) as i64, seconds % 86400);
    // Howard Hinnant's civil_from_days, for days since 1970.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{day:02} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("catcursor-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01 00:00:00");
        assert_eq!(date(1_709_164_799), "2024-02-28 23:59:59");
        assert_eq!(date(1_709_164_800), "2024-02-29 00:00:00");
        assert_eq!(date(1_798_430_629), "2026-12-28 04:03:49");
    }

    #[test]
    fn everything_survives_a_restart() {
        let folder = fresh("restart");
        let mut m = Model::load(&folder, vec!["fr-FR".into()]);
        assert_eq!(m.lang.now().code, "fr", "follows the computer");
        m.select("fox");
        m.library.edit(|s| s.fur = "112233".into(), &m.lang, &mut m.rng);
        (m.set.size, m.set.language) = (99.0, "es".into());
        m.speak();
        m.touch();
        assert!(m.due().is_some());
        m.save();
        assert!(m.due().is_none());
        let again = Model::load(&folder, vec!["fr-FR".into()]);
        assert_eq!((again.set, again.lang.now().code.as_str()), (m.set, "es"));
        assert_eq!(again.library.current().fur, "112233");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn damaged_styles_are_kept_aside() {
        let folder = fresh("damaged");
        fs::create_dir_all(folder.join(LANGUAGES)).unwrap();
        fs::write(folder.join("styles.json"), "[{").unwrap();
        fs::write(folder.join(LANGUAGES).join("broken.json"), "{").unwrap();
        let m = Model::load(&folder, vec![]);
        assert_eq!((m.library.custom.len(), m.library.current().id.as_str()), (0, "midnight"));
        let kept = fs::read_dir(&folder).unwrap().flatten();
        assert!(kept.map(|f| f.file_name()).any(|n| n.to_string_lossy().starts_with("styles-unreadable-")));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn languages_and_pictures_are_taken_in() {
        let folder = fresh("languages");
        let mut m = Model::load(&folder, vec!["en".into()]);
        let ours = m.lang.all().len();
        let file = folder.join("mine.json");
        fs::write(&file, "nothing").unwrap();
        assert!(m.add_language(&file).unwrap().contains("JSON"));
        assert!(m.add_language(&folder.join("missing")).is_err());
        fs::write(&file, Languages::template().replace("My language", "Meowish").replace("\"Cursor\"", "\"Mrr\""))
            .unwrap();
        let said = m.add_language(&file).unwrap();
        assert!(said.contains("Meowish"), "{said}");
        assert_eq!((m.lang.now().name.as_str(), m.lang.text("tab.cursor")), ("Meowish", "Mrr"));
        assert!(m.news() && !m.news());

        let again = |m: &Model| Model::load(&folder, m.wanted.clone()).lang.all().len();
        assert_eq!(again(&m), ours + 1, "it is still there after a restart");
        m.remove_language().unwrap();
        assert_eq!((m.lang.now().name.as_str(), again(&m)), ("English", ours));
        m.remove_language().unwrap();
        assert_eq!(m.lang.all().len(), ours, "ours always stay");

        let picture = folder.join("me.png");
        fs::write(&picture, "not checked here").unwrap();
        m.use_picture(&picture).unwrap();
        let s = m.library.current();
        assert_eq!(s.animal, Animal::Picture);
        assert!(folder.join(s.image_file.as_ref().unwrap()).exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_other_half_is_heard() {
        let (one, two) = (fresh("one"), fresh("two"));
        let (mut a, mut b) = (Model::load(&one, vec![]), Model::load(&two, vec![]));
        a.select("bear");
        a.library.edit(|s| s.name = "Bruno".into(), &a.lang, &mut a.rng);
        (a.set.sounds, a.set.language) = (false, "ja".into());
        a.touch();
        let (settings, styles) = a.state();
        b.accept(&settings, &styles);
        a.speak();
        assert_eq!(a.wish(), b.wish());
        assert_eq!((b.library.current().name.as_str(), b.lang.now().code.as_str()), ("Bruno", "ja"));
        for f in [one, two] {
            fs::remove_dir_all(f).unwrap();
        }
    }
}
