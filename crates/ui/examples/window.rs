//! Pictures of the settings, painted without a window: `cargo run -p cat-ui --example window -- <folder>`

use std::path::Path;

use cat_core::library::Look;
use cat_core::pose::Act;
use cat_ui::egui::accesskit::{Action, ActionRequest, TreeId};
use cat_ui::egui::{Event, Vec2, vec2};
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
}

fn take(folder: &Path, home: &Path, n: usize, shot: &Shot) {
    let home = home.join(n.to_string());
    let mut m = Model::load(&home, vec!["en".into()]);
    (m.set.look, m.set.language) = (shot.look, shot.language.clone());
    m.speak();
    m.select(shot.style);
    let (mut paper, mut s) = (Paper::new(shot.size, 1.0), Studio::new(&m));
    s.tab = shot.tab;
    s.stage.play(shot.act, m.set.toy);
    paper.studio(&mut s, &mut m, 30);
    let nodes = paper.nodes();
    if let Some((id, _)) = nodes.iter().find(|(_, n)| !shot.press.is_empty() && n.label() == Some(shot.press)) {
        let ask = ActionRequest { action: Action::Click, target_tree: TreeId::ROOT, target_node: *id, data: None };
        paper.events.push(Event::AccessKitActionRequest(ask));
    }
    paper.studio(&mut s, &mut m, 25);
    paper.picture().save_png(folder.join(format!("window-{}.png", shot.name))).expect("writing");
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
            let name = format!("{}-{}", look.name(), TABS[tab].0);
            let (language, press) = (String::from("en"), "");
            shots.push(Shot { name, look, language, tab, style: on[tab], size: SIZE, act: acts[tab], press });
        }
        for (name, press) in [("languages", "Language: English"), ("colours", "Main colour: Any other colour")] {
            let name = format!("{}-{name}", look.name());
            let language = String::from("en");
            shots.push(Shot { name, look, language, tab: 0, style: "frog", size: SIZE, act: Act::Meow, press });
            if let Some(s) = shots.last_mut().filter(|s| s.name.ends_with("colours")) {
                s.style = "fox";
            }
        }
    }
    for id in ["fr", "es", "ja", "zh-Hans"] {
        for tab in [0, 5] {
            let (name, language) = (format!("{id}-{tab}"), String::from(id));
            let size = vec2(SIZE.x, 1150.0);
            shots.push(Shot { name, look: Look::Yarn, language, tab, style: "bunny", size, act: Act::Meow, press: "" });
        }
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
