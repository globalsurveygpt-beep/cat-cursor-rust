//! Films the videos and pictures with the app's own characters. See `HELP`.

mod city;
mod desk;
mod film;
mod heroes;
mod paint;
mod video;
mod words;

use std::ops::Range;
use std::path::{Path, PathBuf};

use film::{Camera, FPS, Film, shoot, sound};
use video::Cut;

const HELP: &str = "\
cargo run --release -p promo -- <what>

  poster <file.png>        all characters
  moves <file.png>         all moves
  video <folder>           shows everything; `cargo run --release -p cat-ui --example window -- <folder>`
                           makes the pictures of the settings that it needs
  desk <folder>            a cat that lives on a desktop
  heroes <folder> [scene]  the superheroes, or only one scene from 0 to 7

The videos end up in the folder as <what>.mp4. They need ffmpeg, Python with numpy, and `desk` needs Chrome.

  --from <s> --to <s>      only a part
  --still <s>              only one picture, <what>.png
  --size <w>x<h>           of `video`: 1080x1080 unless you say something else
  --scale 2                `video` in twice the size
  --shorts                 `video` keeps clear of what YouTube Shorts puts on top";

#[derive(Default)]
struct Asked {
    words: Vec<String>,
    from: Option<f64>,
    to: Option<f64>,
    still: Option<f64>,
    size: Option<(f64, f64)>,
    scale: Option<f64>,
    shorts: bool,
}

fn ask() -> Option<Asked> {
    let (mut a, mut args) = (Asked::default(), std::env::args().skip(1));
    while let Some(w) = args.next() {
        let mut number = || args.next()?.parse().ok();
        match w.as_str() {
            "--from" => a.from = Some(number()?),
            "--to" => a.to = Some(number()?),
            "--still" => a.still = Some(number()?),
            "--scale" => a.scale = Some(number()?),
            "--shorts" => a.shorts = true,
            "--size" => {
                let size = args.next()?;
                let (w, h) = size.split_once('x')?;
                a.size = Some((w.parse().ok()?, h.parse().ok()?));
            }
            _ if w.starts_with('-') => return None,
            _ => a.words.push(w),
        }
    }
    Some(a)
}

impl Asked {
    /// The frames to film out of `long` seconds.
    fn frames(&self, long: f64) -> Range<usize> {
        let frame = |t: f64| (t.clamp(0.0, long) * FPS).round() as usize;
        match self.still {
            Some(t) => frame(t).min(frame(long) - 1)..frame(t).min(frame(long) - 1) + 1,
            None => frame(self.from.unwrap_or(0.0))..frame(self.to.unwrap_or(long)),
        }
    }
    /// Films everything in `parts`, one after the other, or takes the one picture.
    fn film(&self, folder: &Path, script: &str, wav: &str, parts: Vec<Part>) {
        let (name, size) = (&self.words[0], parts[0].size);
        if self.still.is_some() {
            let file = folder.join(format!("{name}.png"));
            return parts[0]
                .shoot(self.frames(parts[0].long), &mut |p| p.save_png(&file).expect("the file can be written"));
        }
        let whole = parts.len() > 1 || self.words.len() < 3;
        if whole {
            sound(script, folder);
        }
        let wav = folder.join(wav);
        let to = folder.join(format!("{name}.mp4"));
        let mut camera = Camera::new(&to, size, whole.then_some(&wav), self.from.unwrap_or(0.0));
        for p in &parts {
            p.shoot(if parts.len() > 1 { 0..(p.long * FPS) as usize } else { self.frames(p.long) }, &mut |p| {
                camera.take(p)
            });
        }
        camera.done();
        println!("{}", to.display());
    }
}

type Take<'a> = &'a mut dyn FnMut(&cat_art::Pixmap);
struct Part {
    long: f64,
    size: (u32, u32),
    #[expect(clippy::type_complexity, reason = "it is used once")]
    shoot: Box<dyn Fn(Range<usize>, Take<'_>)>,
}
impl Part {
    fn new<F: Film + 'static>(long: f64, make: impl Fn() -> F + Sync + 'static) -> Self {
        Self { long, size: make().size(), shoot: Box::new(move |frames, take| shoot(&make, frames, take)) }
    }
    fn shoot(&self, frames: Range<usize>, take: Take<'_>) {
        (self.shoot)(frames, take);
    }
}

fn run(a: &Asked) -> Option<()> {
    let to = PathBuf::from(a.words.get(1)?);
    match a.words[0].as_str() {
        what @ ("poster" | "moves") => video::poster(what == "moves").save_png(to).expect("the file can be written"),
        "video" => {
            let (w, h) = a.size.unwrap_or((1080.0, 1080.0));
            let cut = Cut { w, h, scale: a.scale.unwrap_or(1.0), shorts: a.shorts };
            let shots = video::shots(&to, cut);
            let part = Part::new(video::END, move || video::Video::new(cut, shots.clone()));
            a.film(&to, "sound.py", "mix.wav", vec![part]);
        }
        "desk" => {
            let layers = desk::layers(&to);
            let part = Part::new(desk::END, move || desk::Desk::new(layers.clone()));
            a.film(&to, "desk/sound.py", "desk.wav", vec![part]);
        }
        "heroes" => {
            let scenes = match a.words.get(2) {
                Some(s) => vec![s.parse().ok().filter(|s| *s < heroes::LONG.len())?],
                None => (0..heroes::LONG.len()).collect(),
            };
            let part = |s: usize| {
                let city = heroes::city(s);
                Part::new(heroes::LONG[s], move || heroes::Heroes::new(s, city.clone()))
            };
            a.film(&to, "heroes/sound.py", "heroes.wav", scenes.into_iter().map(part).collect());
        }
        _ => return None,
    }
    Some(())
}

fn main() {
    if ask().filter(|a| !a.words.is_empty()).and_then(|a| run(&a)).is_none() {
        eprintln!("{HELP}");
        std::process::exit(2);
    }
}
