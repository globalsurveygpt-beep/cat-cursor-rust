//! Presses everything there is in the settings, the way a screen reader does it, and looks at what happens.

use std::path::PathBuf;

use cat_core::library::Look;
use cat_core::pose::Act;
use cat_core::style::{Accessory, Animal, Power};
use cat_ui::Ask;
use cat_ui::egui::accesskit::{Action, ActionData, ActionRequest, Node, NodeId, Role, TreeId};
use cat_ui::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use cat_ui::model::Model;
use cat_ui::paper::Paper;
use cat_ui::studio::{CURSOR, SIZE, Studio, TABS};

struct App {
    paper: Paper,
    s: Studio,
    m: Model,
    home: PathBuf,
}

impl App {
    fn new(name: &str) -> Self {
        let home = std::env::temp_dir().join(format!("catcursor-ui-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&home);
        let m = Model::load(&home, vec!["en".into()]);
        let mut app = Self { paper: Paper::new(SIZE, 1.0), s: Studio::new(&m), m, home };
        app.frames(3);
        app
    }
    fn frames(&mut self, n: u32) {
        self.paper.studio(&mut self.s, &mut self.m, n);
    }
    fn all(&self, wanted: fn(&Node) -> bool) -> Vec<(NodeId, String)> {
        let nodes = self.paper.nodes();
        let good = nodes.iter().filter(|(_, n)| wanted(n) && !n.is_disabled());
        good.map(|(id, n)| (*id, n.label().unwrap_or_default().to_owned())).collect()
    }
    fn buttons(&self) -> Vec<(NodeId, String)> {
        self.all(|n| matches!(n.role(), Role::Button | Role::CheckBox))
    }
    fn ask(&mut self, target_node: NodeId, action: Action, data: Option<ActionData>) {
        let request = ActionRequest { action, target_tree: TreeId::ROOT, target_node, data };
        self.paper.events.push(Event::AccessKitActionRequest(request));
        self.frames(2);
    }
    /// Presses whatever has this name.
    fn press(&mut self, name: &str) {
        let all = self.buttons();
        let hit = all.iter().find(|(_, n)| n == name).unwrap_or_else(|| panic!("no {name} among {all:?}"));
        self.ask(hit.0, Action::Click, None);
    }
    fn mouse(&mut self, at: Pos2, pressed: Option<bool>) {
        self.paper.events.push(match pressed {
            None => Event::PointerMoved(at),
            Some(pressed) => {
                Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
            }
        });
        self.frames(1);
    }
    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            let modifiers = Modifiers::NONE;
            self.paper.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
        self.frames(2);
    }
}
impl Drop for App {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.home);
    }
}

#[test]
fn every_button_works() {
    let mut app = App::new("buttons");
    let mut pressed = 0;
    for look in Look::ALL {
        for tab in 0..TABS.len() {
            (app.m.set.look, app.s.tab) = (*look, tab);
            app.m.select("tuxedo");
            app.frames(2);
            // Some buttons appear or go when others are pressed, so they are found by their names.
            let names: Vec<_> = app.buttons().into_iter().map(|(_, n)| n).collect();
            assert!(names.iter().all(|n| !n.is_empty()), "everything has a name: {names:?}");
            for name in names {
                (app.m.set.look, app.s.tab) = (*look, tab);
                app.frames(1);
                if let Some((id, _)) = app.buttons().into_iter().find(|(_, n)| *n == name) {
                    app.ask(id, Action::Click, None);
                    pressed += 1;
                }
                // Whatever has opened gets closed again.
                app.key(Key::Escape);
            }
            app.m.library.custom.clear();
            app.m.set.enabled = true;
        }
    }
    assert!(pressed > 500, "{pressed}");
}

#[test]
fn buttons_do_what_they_say() {
    let mut app = App::new("meaning");
    app.press("Run");
    assert_eq!((app.s.stage.act, app.s.asks.last()), (Act::Run, Some(&Ask::Sound(Act::Run))));
    app.press("Show bones");
    assert!(app.s.stage.bones);

    app.press("Fox");
    app.press("Character: Bunny");
    assert_eq!((app.m.library.current().animal, app.m.library.custom.len()), (Animal::Bunny, 1));
    app.press("Main colour #3E86D0");
    let s = app.m.library.current();
    assert_eq!((s.fur.as_str(), s.word.as_str(), s.fluff), ("3E86D0", "SQUEAK!", 1.0));
    assert_eq!(app.m.library.custom.len(), 1, "one copy is enough");

    app.press("Extras");
    app.press("Wearing: Bow");
    app.press("Power: Fire");
    let s = app.m.library.current();
    assert_eq!((s.accessory, s.hero), (Accessory::Bow, Power::Fire));

    app.press("Face");
    let nose = app.m.library.current().nose;
    app.press("Nose");
    assert_ne!(app.m.library.current().nose, nose);

    app.press("Copy this style");
    app.press("Surprise me");
    assert_eq!(app.m.library.custom.len(), 3);
    app.press("Delete");
    assert_eq!(app.s.asks.last(), Some(&Ask::Delete(app.m.library.current().id.clone())), "asks first");

    app.press("Look of the settings: Cat parts");
    assert_eq!(app.m.set.look, Look::Parts);
    app.press("Cat Cursor");
    assert!(!app.m.set.enabled);

    app.press("Coat");
    app.press("Character: Picture / emoji");
    assert_eq!(app.m.library.current().animal, Animal::Picture);
    app.press("Use my own picture…");
    assert_eq!(app.s.asks.last(), Some(&Ask::Picture));
    let tabs =
        |app: &App| app.buttons().iter().filter(|(_, n)| ["Face", "Shape", "Extras"].contains(&n.as_str())).count();
    assert_eq!(tabs(&app), 0, "a picture has no face to change");
    app.press("Bear");
    assert_eq!(tabs(&app), 3);
}

#[test]
fn the_cursor_tab() {
    let mut app = App::new("cursor");
    app.paper.size = vec2(SIZE.x, 1400.0);
    app.s.tab = CURSOR;
    app.frames(2);
    app.press("When you are away, it plays with: Feather");
    assert_eq!((app.m.set.toy.name(), app.s.stage.act), ("feather", Act::Play), "shows it at once");
    for name in ["Step aside while I type", "Nap when I'm away", "Sound effects", "Show a dot where you click"] {
        app.press(name);
    }
    let set = &app.m.set;
    assert_eq!((set.hide_typing, set.naps, set.sounds, set.show_dot), (false, false, false, false));
    let sliders = |app: &App| app.all(|n| n.role() == Role::Slider).len();
    assert_eq!(sliders(&app), 2, "without sounds there is no volume to change");
    app.press("Sound effects");
    assert_eq!(sliders(&app), 3);
    app.press("Hide the normal arrow");
    assert!(app.buttons().iter().all(|(_, n)| !n.starts_with("Show a dot")), "the arrow needs no dot");
    let login = if cfg!(target_os = "macos") { "Open when I log in" } else { "Open when I sign in" };
    app.press(login);
    assert_eq!(app.s.asks.last(), Some(&Ask::AtLogin(true)));
}

#[test]
fn every_slider_moves() {
    let mut app = App::new("sliders");
    app.paper.size = vec2(SIZE.x, 1400.0);
    let mut moved = 0;
    for look in Look::ALL {
        for tab in 0..TABS.len() {
            (app.m.set.look, app.s.tab) = (*look, tab);
            app.m.select("marmalade");
            app.frames(2);
            for (id, name) in app.all(|n| n.role() == Role::Slider) {
                let value = |app: &App| {
                    let nodes = app.paper.nodes();
                    let n = nodes.iter().find(|(i, _)| *i == id).map(|(_, n)| n.clone()).expect("it is still there");
                    (n.numeric_value().unwrap(), n.min_numeric_value().unwrap(), n.max_numeric_value().unwrap())
                };
                let (_, low, high) = value(&app);
                for to in [high, low] {
                    app.ask(id, Action::SetValue, Some(ActionData::NumericValue(to)));
                    assert!((value(&app).0 - to).abs() < 1e-4, "{name} to {to}, is {:?}", value(&app));
                }
                app.ask(id, Action::Increment, None);
                assert!(value(&app).0 > low, "{name}");
                moved += 1;
            }
        }
    }
    assert_eq!(moved, 22);
    assert!(app.m.news());
}

#[test]
fn the_mouse_and_the_keyboard() {
    let mut app = App::new("mouse");
    app.s.tab = CURSOR;
    app.frames(2);
    // "Size" is the first slider. Its handle can be taken anywhere without a jump.
    let nodes = app.paper.nodes();
    let slider = nodes.iter().find(|(_, n)| n.role() == Role::Slider).and_then(|(_, n)| n.bounds()).unwrap();
    let (y, run) = (((slider.y0 + slider.y1) / 2.0) as f32, (slider.x1 - slider.x0) as f32 - 36.0);
    let x = slider.x0 as f32 + 18.0 + run * (72.0 - 36.0) / 114.0;
    let size = |app: &App| app.m.set.size;
    app.mouse(pos2(x + 6.0, y), None);
    app.mouse(pos2(x + 6.0, y), Some(true));
    assert!((size(&app) - 72.0).abs() < 0.5, "{}", size(&app));
    app.mouse(pos2(x + 6.0 + run / 4.0, y), None);
    assert!((size(&app) - 72.0 - 114.0 / 4.0).abs() < 0.5, "{}", size(&app));
    app.mouse(pos2(x + 6.0 + run / 4.0, y), Some(false));
    let was = size(&app);
    app.key(Key::ArrowLeft);
    assert!((was - size(&app) - 114.0 / 50.0).abs() < 1e-6, "keys move the slider that was used last");

    // Typing a name makes a copy, and goes on in the same field.
    app.s.tab = 0;
    app.frames(2);
    let field = app.all(|n| n.role() == Role::TextInput)[0].clone();
    assert_eq!(field.1, "Name");
    app.ask(field.0, Action::Focus, None);
    app.key(Key::End);
    for letter in ["!", "🐸"] {
        app.paper.events.push(Event::Text(letter.into()));
        app.frames(2);
    }
    assert_eq!((app.m.library.current().name.as_str(), app.m.library.custom.len()), ("Midnight!🐸", 1));

    // The preview can be turned.
    let was = app.s.stage.anim.heading;
    app.mouse(pos2(250.0, 200.0), None);
    app.mouse(pos2(250.0, 200.0), Some(true));
    app.mouse(pos2(300.0, 200.0), None);
    app.mouse(pos2(300.0, 200.0), Some(false));
    assert!((app.s.stage.anim.heading - was).abs() > 0.3);
}

#[test]
fn languages() {
    let mut app = App::new("languages");
    let all: Vec<_> = app.m.lang.all().iter().map(|l| (l.id.clone(), l.name.clone())).collect();
    for (id, name) in &all {
        let open = format!("{}: {}", app.m.lang.text("language.title"), app.m.lang.now().name);
        let before = app.buttons().len();
        app.press(&open);
        app.frames(2);
        // One card for each, "same as the computer", and what can be done with files.
        assert_eq!(app.buttons().len() - before, all.len() + 1 + 2);
        app.press(name);
        app.frames(2);
        assert_eq!((app.m.set.language.as_str(), &app.m.lang.now().id), (id.as_str(), id));
        assert_eq!(app.buttons().len(), before, "it closes by itself");
        assert!(app.m.library.custom.is_empty(), "the words of another language change no style");
        for tab in 0..TABS.len() {
            app.s.tab = tab;
            app.frames(2);
        }
        app.s.tab = 0;
        app.frames(2);
    }
}
