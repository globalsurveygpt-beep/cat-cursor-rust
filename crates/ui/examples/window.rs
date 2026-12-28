//! Pictures of the settings, painted without a window: `cargo run -p cat-ui --example window -- <folder>`

use std::path::Path;

use cat_core::library::Look;
use cat_core::pose::Act;
use cat_ui::egui::accesskit::{Action, ActionRequest, TreeId};
use cat_ui::egui::{Color32, Event, Vec2, vec2};
use cat_ui::menu::Menu;
use cat_ui::model::Model;
use cat_ui::paper::Paper;
use cat_ui::studio::{SIZE, Studio, TABS};

struct Shot {
    name: String,
    look: Look,
    language: String,
    tab: usize,
    style: &'static str,
    size: Vec2,
    act: Act,
    /// The start of the name of a button to press first.
    press: &'static str,
    /// Pixels per point.
    sharp: f32,
}

fn take(folder: &Path, home: &Path, n: usize, shot: &Shot) {
    let home = home.join(n.to_string());
    let mut m = Model::load(&home, vec!["en".into()]);
    (m.set.look, m.set.language) = (shot.look, shot.language.clone());
    m.speak();
    m.select(shot.style);
    let (mut paper, mut s) = (Paper::new(shot.size, shot.sharp), Studio::new(&m));
    s.tab = shot.tab;
    s.stage.play(shot.act, m.set.toy);
    paper.studio(&mut s, &mut m, 30);
    let nodes = paper.nodes();
    if let Some((id, _)) = nodes.iter().find(|(_, n)| !shot.press.is_empty() && n.label() == Some(shot.press)) {
        let ask = ActionRequest { action: Action::Click, target_tree: TreeId::ROOT, target_node: *id, data: None };
        paper.events.push(Event::AccessKitActionRequest(ask));
    }
    paper.studio(&mut s, &mut m, 25);
    paper.picture().save_png(folder.join(format!("{}.png", shot.name))).expect("writing");
}

/// The menu of the Mac, on something like a desktop.
fn menu(folder: &Path, home: &Path, look: Look, language: &str, style: &str, on: bool) {
    let name = format!("menu-{}-{language}-{style}", look.name());
    let mut m = Model::load(&home.join(&name), vec!["en".into()]);
    (m.set.look, m.set.language, m.set.enabled) = (look, language.into(), on);
    m.speak();
    m.select(style);
    let (mut paper, mut menu) = (Paper::new(cat_ui::menu::SIZE, 2.0), Menu::new(&m));
    menu.kit.pics.patience = std::time::Duration::from_secs(60);
    for _ in 0..40 {
        paper.frame(|ui| {
            ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(120, 160, 190));
            menu.show(ui, &mut m, false);
        });
    }
    paper.picture().save_png(folder.join(format!("{name}.png"))).expect("writing");
}

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "target/window".into());
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).expect("a folder for the pictures");
    let home = std::env::temp_dir().join(format!("catcursor-window-{}", std::process::id()));

    let on = ["bear", "fox", "marmalade", "santa", "voltpaw", "smoke"];
    let acts = [Act::Idle, Act::Meow, Act::Purr, Act::Play, Act::Run, Act::Sleep];
    let mut shots = Vec::new();
    for look in [Look::Yarn, Look::Parts] {
        for tab in 0..TABS.len() {
            let name = format!("window-{}-{}", look.name(), TABS[tab].0);
            let (language, press) = (String::from("en"), "");
            shots.push(Shot {
                name,
                look,
                language,
                tab,
                style: on[tab],
                size: SIZE,
                act: acts[tab],
                press,
                sharp: 1.0,
            });
        }
        for (name, press) in [("languages", "Language: English"), ("colours", "Main colour: Any other colour")] {
            let name = format!("window-{}-{name}", look.name());
            let language = String::from("en");
            shots.push(Shot {
                name,
                look,
                language,
                tab: 0,
                style: "frog",
                size: SIZE,
                act: Act::Meow,
                press,
                sharp: 1.0,
            });
            if let Some(s) = shots.last_mut().filter(|s| s.name.ends_with("colours")) {
                s.style = "fox";
            }
        }
    }
    for id in ["fr", "es", "ja", "zh-Hans"] {
        for tab in [0, 5] {
            let (name, language) = (format!("window-{id}-{tab}"), String::from(id));
            let size = vec2(SIZE.x, 1150.0);
            shots.push(Shot {
                name,
                look: Look::Yarn,
                language,
                tab,
                style: "bunny",
                size,
                act: Act::Meow,
                press: "",
                sharp: 1.0,
            });
        }
    }
    // For the video in `promo/`.
    let film =
        [("marmalade", 0, Look::Yarn), ("bunny", 3, Look::Yarn), ("fox", 2, Look::Parts), ("voltpaw", 1, Look::Yarn)];
    for (i, (style, tab, look)) in film.into_iter().enumerate() {
        let (name, language) = (format!("ui{}", i + 1), String::from("en"));
        shots.push(Shot { name, look, language, tab, style, size: SIZE, act: Act::Walk, press: "", sharp: 2.0 });
    }
    let menus = [
        (Look::Yarn, "en", "marmalade", true),
        (Look::Parts, "en", "midnight", true),
        (Look::Yarn, "fr", "voltpaw", true),
        (Look::Parts, "es", "frog", false),
        (Look::Yarn, "ja", "bunny", true),
    ];
    for (look, language, style, on) in menus {
        menu(folder, &home, look, language, style, on);
    }
    // They don't depend on each other.
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get().min(4)) {
            s.spawn(|| {
                while let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                    && let Some(shot) = shots.get(n)
                {
                    take(folder, &home, n, shot);
                }
            });
        }
    });
    _ = std::fs::remove_dir_all(home);
}
