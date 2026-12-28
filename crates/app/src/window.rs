//! The settings window. It runs as its own process, talks to the cat through `link`, and is drawn by the same
//! graphics card code as the cat.

use std::io::BufRead as _;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cat_art::still;
use cat_gpu::{Area, Gpu};
use cat_ui::egui::{self, ViewportId};
use cat_ui::studio::{LEAST, SIZE, Studio};
use cat_ui::{Ask, fonts};
use egui_winit::accesskit_winit;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Theme, Window, WindowId};

use crate::link::Say;
use crate::model::{self, Model, PLATFORM};
use crate::painter::Painter;
use crate::system::{self, Surface};

pub enum Wake {
    Said(Say),
    /// The other half is gone.
    Alone,
    /// Text that the window library doesn't hear.
    Typed(String),
    /// Something was picked in the menu bar of a Mac.
    #[cfg(target_os = "macos")]
    Bar(system::Bar),
    Access(accesskit_winit::Event),
}
impl From<accesskit_winit::Event> for Wake {
    fn from(e: accesskit_winit::Event) -> Self {
        Self::Access(e)
    }
}

/// The shortest time between two pictures: while the window is used, and otherwise. The first one halves the work on
/// screens that show 120 or more pictures a second.
const LIVELY: Duration = Duration::from_millis(9);
const CALM: Duration = Duration::from_millis(33);
/// Without a graphics card the processor draws every picture, and that is hard work. While nobody touches the window,
/// it makes fewer of them.
const RARE: Duration = Duration::from_millis(66);

/// Everything that is lost together with the graphics card.
struct Pane {
    window: Arc<Window>,
    gpu: Gpu,
    surface: Surface,
    painter: Painter,
    state: egui_winit::State,
    ctx: egui::Context,
}

struct App {
    model: Model,
    studio: Studio,
    pane: Option<Pane>,
    proxy: EventLoopProxy<Wake>,
    /// The character that the icon in the taskbar shows, and when to look again.
    icon: String,
    icon_due: Option<Instant>,
    focused: bool,
    /// When somebody last did something in the window.
    touched: Instant,
    /// Nothing of the window can be seen.
    covered: bool,
    lost: u32,
    failed: bool,
}

fn say(s: &Say) {
    use std::io::Write as _;
    let mut out = std::io::stdout();
    _ = out.write_all(s.line().as_bytes()).and_then(|()| out.flush());
}

impl Pane {
    fn new(on: &ActiveEventLoop, window: Arc<Window>, proxy: EventLoopProxy<Wake>) -> Result<Self, String> {
        let gpu = Gpu::new().map_err(|e| e.to_string())?;
        let surface = Surface::new(&gpu, &window)?;
        let ctx = egui::Context::default();
        fonts::install(&ctx);
        let k = window.scale_factor() as f32;
        let mut state = egui_winit::State::new(ctx.clone(), ViewportId::ROOT, on, Some(k), None, Some(8192));
        state.init_accesskit(on, &window, proxy);
        Ok(Self { window, gpu, surface, painter: Painter::default(), state, ctx })
    }

    /// One picture. Returns how long the next one may wait.
    fn paint(&mut self, on: &ActiveEventLoop, studio: &mut Studio, m: &mut Model) -> Result<Duration, String> {
        let input = self.state.take_egui_input(&self.window);
        let mut out = self.ctx.run_ui(input, |ui| studio.show(ui, m));
        self.state.handle_platform_output_with_event_loop(&self.window, on, out.platform_output);
        let textures = std::mem::take(&mut out.textures_delta);
        for (id, d) in textures.set.iter().flat_map(|(id, all)| all.iter().map(move |d| (*id, d))) {
            self.painter.learn(&self.gpu, id, d)?;
        }
        let size = self.window.inner_size();
        let (w, h, k) = (size.width as i32, size.height as i32, out.pixels_per_point);
        if w > 0 && h > 0 {
            let parts = Painter::parts(self.ctx.tessellate(out.shapes, k), k, Area::new(0, 0, w, h));
            let page = studio.kit.skin.page().to_array().map(|c| f32::from(c) / 255.0);
            self.surface.paint(&self.gpu, (size.width, size.height), page, &self.painter.jobs(&parts))?;
        }
        textures.free.iter().for_each(|id| self.painter.forget(*id));
        Ok(out.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay))
    }
}

impl App {
    fn open(&mut self, on: &ActiveEventLoop) -> Result<(), String> {
        let screen = on.primary_monitor().or_else(|| on.available_monitors().next());
        let mut size = LogicalSize::new(f64::from(SIZE.x), f64::from(SIZE.y));
        let mut how =
            Window::default_attributes().with_title("Cat Cursor").with_visible(false).with_theme(Some(Theme::Light));
        if let Some(s) = screen {
            let (k, room) = (s.scale_factor(), s.size());
            // Leaves room for the title and the taskbar.
            let most = room.to_logical::<f64>(k);
            size.width = size.width.min(most.width - 20.0).max(f64::from(LEAST.x));
            size.height = size.height.min(most.height - 90.0).max(400.0);
            let own: PhysicalSize<i32> = size.to_physical(k);
            let left = s.position().x + (room.width as i32 - own.width) / 2;
            let top = s.position().y + ((room.height as i32 - own.height) / 2 - (24.0 * k) as i32).max(0);
            how = how.with_position(PhysicalPosition::new(left, top));
        }
        let least = LogicalSize::new(f64::from(LEAST.x), f64::from(LEAST.y).min(size.height));
        let how = system::dressed(how.with_inner_size(size).with_min_inner_size(least));
        let window = on.create_window(how).map_err(|e| e.to_string())?;
        self.pane = Some(Pane::new(on, Arc::new(window), self.proxy.clone())?);
        self.draw_icon();
        self.follow_language();
        // Drawn once before it is seen, so that it never flashes white.
        self.paint(on);
        if let Some(p) = &self.pane {
            p.window.set_visible(true);
            p.window.focus_window();
        }
        Ok(())
    }

    fn paint(&mut self, on: &ActiveEventLoop) {
        let Some(p) = &mut self.pane else { return };
        if self.covered || p.window.is_minimized() == Some(true) {
            return on.set_control_flow(ControlFlow::Wait);
        }
        let began = Instant::now();
        match p.paint(on, &mut self.studio, &mut self.model) {
            Ok(wait) => {
                self.lost = 0;
                let used = self.focused && self.touched.elapsed().as_secs() < 2;
                let least = match (p.gpu.is_slow(), self.focused) {
                    (true, _) if !used => RARE,
                    (false, true) => LIVELY,
                    _ => CALM,
                };
                let next = began.checked_add(wait.max(least));
                on.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
            }
            Err(why) => self.recover(on, &why),
        }
        if self.model.news() {
            let (settings, styles) = self.model.state();
            say(&Say::State { settings, styles });
            self.icon_due = Some(Instant::now() + Duration::from_millis(300));
            self.follow_language();
        }
        if self.icon_due.is_some_and(|t| t <= Instant::now()) {
            self.draw_icon();
        }
        for a in std::mem::take(&mut self.studio.asks) {
            self.act(a);
        }
    }
    /// The graphics card was changed or its driver updated. Starts anew with what is on the screen now.
    fn recover(&mut self, on: &ActiveEventLoop, why: &str) {
        model::note(why);
        self.lost += 1;
        let Some(old) = self.pane.take().filter(|_| self.lost < 5) else { return self.fail(on, why) };
        let window = old.window.clone();
        drop(old);
        std::thread::sleep(Duration::from_millis(200));
        self.studio.start_over();
        match Pane::new(on, window, self.proxy.clone()) {
            Ok(p) => {
                p.window.request_redraw();
                self.pane = Some(p);
            }
            Err(e) => self.fail(on, &e),
        }
    }
    fn fail(&mut self, on: &ActiveEventLoop, why: &str) {
        model::note(why);
        system::message(&self.model.lang.fill("error.stopped", &[("reason", why)]));
        self.failed = true;
        on.exit();
    }

    /// What the system draws in our name has the colour and the language of the window.
    fn follow_language(&self) {
        if let Some(p) = &self.pane {
            system::dress(&p.window, &self.model, &self.proxy);
        }
    }
    fn draw_icon(&mut self) {
        self.icon_due = None;
        let (s, look) = (self.model.library.current(), self.model.set.look);
        let now = format!("{look:?} {}", cat_ui::kit::looks(s));
        let Some(p) = self.pane.as_ref().filter(|_| now != self.icon) else { return };
        system::window_icon(&p.window, |px| still::app_icon(s, px, look, PLATFORM));
        self.icon = now;
    }

    fn tell(&self, text: &str) {
        self.dialog(rfd::MessageDialog::new().set_title("Cat Cursor").set_description(text));
    }
    fn dialog(&self, d: rfd::MessageDialog) -> rfd::MessageDialogResult {
        match &self.pane {
            Some(p) => d.set_parent(&p.window).show(),
            None => d.show(),
        }
    }
    fn file(&self, title: &str) -> rfd::FileDialog {
        let d = rfd::FileDialog::new().set_title(self.model.lang.text(title));
        match &self.pane {
            Some(p) => d.set_parent(&p.window),
            None => d,
        }
    }

    fn act(&mut self, a: Ask) {
        let m = &mut self.model;
        match a {
            Ask::Sound(act) => say(&Say::Sound(act)),
            Ask::Delete(id) => {
                let Some(s) = m.library.all().find(|s| s.id == id) else { return };
                let ask = m.lang.fill("delete.ask", &[("name", m.title(s))]);
                let text = format!("{ask} {}", m.lang.text("delete.warning"));
                let ask = rfd::MessageDialog::new().set_title(m.lang.text("delete.title")).set_description(text);
                let ask = ask.set_level(rfd::MessageLevel::Warning);
                if self.dialog(ask.set_buttons(rfd::MessageButtons::OkCancel)) == rfd::MessageDialogResult::Ok {
                    self.model.remove(&id);
                }
            }
            Ask::EmojiList => system::emoji_list(),
            Ask::Picture => {
                let name = m.lang.text("picture.files").to_owned();
                let Some(file) = self.file("picture.pick").add_filter(name, cat_ui::PICTURES).pick_file() else {
                    return;
                };
                if !cat_art::sticker::opens(&file) {
                    return self.tell(self.model.lang.text("picture.bad"));
                }
                if let Err(e) = self.model.use_picture(&file) {
                    self.tell(&e.to_string());
                }
            }
            Ask::AddLanguage => {
                let Some(file) = self.file("language.pick").add_filter("JSON", &["json"]).pick_file() else { return };
                let said = self.model.add_language(&file);
                say(&Say::Languages);
                self.tell(&said.unwrap_or_else(|e| e.to_string()));
            }
            Ask::CreateLanguage => {
                let d = self.file("language.create").add_filter("JSON", &["json"]).set_file_name("my-language.json");
                let Some(file) = d.save_file() else { return };
                match std::fs::write(&file, cat_core::lang::Languages::template()) {
                    Ok(()) => {
                        system::reveal(&file);
                        self.tell(self.model.lang.text("language.created"));
                    }
                    Err(e) => self.tell(&e.to_string()),
                }
            }
            Ask::RemoveLanguage => {
                let done = m.remove_language();
                say(&Say::Languages);
                if let Err(e) = done {
                    self.tell(&e.to_string());
                }
            }
            Ask::AtLogin(on) => {
                if let Err(e) = system::set_at_login(on) {
                    self.tell(&self.model.lang.fill("cursor.loginRefused", &[("reason", &e)]));
                }
                self.studio.at_login = system::at_login();
            }
        }
        if let Some(p) = &self.pane {
            p.window.request_redraw();
        }
    }
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, on: &ActiveEventLoop) {
        if self.pane.is_none()
            && let Err(e) = self.open(on)
        {
            self.fail(on, &e);
        }
    }
    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(p)) = (cause, &self.pane) {
            p.window.request_redraw();
        }
    }
    fn window_event(&mut self, on: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let Some(p) = &mut self.pane else { return };
        let asked = p.state.on_window_event(&p.window, &e).repaint;
        match e {
            WindowEvent::CloseRequested => on.exit(),
            WindowEvent::RedrawRequested => return self.paint(on),
            WindowEvent::Focused(now) => self.focused = now,
            WindowEvent::Occluded(now) => {
                self.covered = now;
                p.window.request_redraw();
            }
            _ => {}
        }
        if asked {
            self.touched = Instant::now();
            p.window.request_redraw();
        }
    }
    fn user_event(&mut self, on: &ActiveEventLoop, e: Wake) {
        let Some(p) = &mut self.pane else { return };
        match e {
            Wake::Alone => on.exit(),
            Wake::Said(Say::Show) => {
                p.window.set_minimized(false);
                p.window.set_visible(true);
                p.window.focus_window();
            }
            Wake::Said(Say::State { settings, styles }) => {
                self.model.accept(&settings, &styles);
                self.model.news();
                self.icon_due = Some(Instant::now());
                system::dress(&p.window, &self.model, &self.proxy);
            }
            #[cfg(target_os = "macos")]
            Wake::Bar(system::Bar::Quit) => say(&Say::Quit),
            #[cfg(target_os = "macos")]
            Wake::Bar(system::Bar::Edit(what)) => {
                let all: Vec<_> = what.events(|| p.state.clipboard_text());
                p.state.egui_input_mut().events.extend(all);
            }
            Wake::Typed(text) => p.state.egui_input_mut().events.push(egui::Event::Text(text)),
            Wake::Said(_) => {}
            Wake::Access(e) => match e.window_event {
                accesskit_winit::WindowEvent::ActionRequested(r) => p.state.on_accesskit_action_request(r),
                accesskit_winit::WindowEvent::InitialTreeRequested => p.ctx.enable_accesskit(),
                accesskit_winit::WindowEvent::AccessibilityDeactivated => p.ctx.disable_accesskit(),
            },
        }
        p.window.request_redraw();
    }
}

pub fn run() -> ExitCode {
    std::panic::set_hook(Box::new(|what| model::note(&what.to_string())));
    let mut builder = EventLoop::<Wake>::with_user_event();
    system::prepare(&mut builder);
    let events = match builder.build() {
        Ok(e) => e,
        Err(e) => {
            model::note(&e.to_string());
            return ExitCode::FAILURE;
        }
    };
    let proxy = events.create_proxy();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if let Some(s) = Say::read(&line) {
                _ = proxy.send_event(Wake::Said(s));
            }
        }
        _ = proxy.send_event(Wake::Alone);
    });
    let model = Model::load(&model::folder(), system::languages());
    let mut studio = Studio::new(&model);
    (studio.kit.calm, studio.at_login) = (system::calm(), system::at_login());
    let (proxy, icon) = (events.create_proxy(), String::new());
    let mut app = App {
        model,
        studio,
        pane: None,
        proxy,
        icon,
        icon_due: None,
        focused: true,
        touched: Instant::now(),
        covered: false,
        lost: 0,
        failed: false,
    };
    if let Err(e) = events.run_app(&mut app) {
        model::note(&e.to_string());
        return ExitCode::FAILURE;
    }
    if app.failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
