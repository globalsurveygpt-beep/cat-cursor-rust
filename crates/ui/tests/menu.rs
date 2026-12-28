//! Presses everything there is in the menu of the Mac.

use cat_core::pose::Act;
use cat_ui::egui::accesskit::{Action, ActionRequest, NodeId, TreeId};
use cat_ui::egui::{Event, Key, Modifiers};
use cat_ui::menu::{Menu, Pick, SIZE};
use cat_ui::model::Model;
use cat_ui::paper::Paper;

struct App {
    paper: Paper,
    menu: Menu,
    m: Model,
    picks: Vec<Pick>,
}

impl App {
    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            let (menu, m, picks) = (&mut self.menu, &mut self.m, &mut self.picks);
            // The first try of a frame may be thrown away.
            let mut pick = None;
            self.paper.frame(|ui| pick = menu.show(ui, m, false).or(pick));
            picks.extend(pick);
        }
    }
    fn press(&mut self, name: &str) -> bool {
        let nodes = self.paper.nodes();
        let hit = nodes.iter().find(|(_, n)| n.label() == Some(name) && !n.is_disabled());
        let Some(target_node) = hit.map(|(id, _): &(NodeId, _)| *id) else { return false };
        let ask = ActionRequest { action: Action::Click, target_tree: TreeId::ROOT, target_node, data: None };
        self.paper.events.push(Event::AccessKitActionRequest(ask));
        self.frames(2);
        true
    }
    fn key(&mut self, key: Key) {
        let modifiers = Modifiers::COMMAND;
        self.paper.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
        self.frames(1);
    }
}

#[test]
fn everything_in_it_works() {
    let home = std::env::temp_dir().join(format!("catcursor-menu-{}", std::process::id()));
    let m = Model::load(&home, vec!["en".into()]);
    let mut app = App { paper: Paper::new(SIZE, 1.0), menu: Menu::new(&m), m, picks: Vec::new() };
    app.frames(3);

    assert!(app.press("Marmalade"));
    assert!(app.m.news());
    assert_eq!(app.m.library.current().id, "marmalade");
    let sounds = app.m.lang.text("menu.sounds").to_owned();
    assert!(app.press(&sounds) && !app.m.set.sounds);
    let throw = app.m.lang.text("menu.yarnThrow").to_owned();
    for name in [&throw, app.m.lang.text("menu.customize"), app.m.lang.text("menu.quit")].map(str::to_owned) {
        assert!(app.press(&name), "{name}");
    }
    assert_eq!(app.picks, [Pick::Sound(Act::Meow), Pick::Yarn, Pick::Customize, Pick::Quit]);
    app.picks.clear();
    app.key(Key::Comma);
    app.key(Key::Q);
    assert_eq!(app.picks, [Pick::Customize, Pick::Quit]);

    assert!(app.press("Cat Cursor") && !app.m.set.enabled);
    assert!(!app.press(&throw), "without a cat there is nobody to play");
    _ = std::fs::remove_dir_all(home);
}
