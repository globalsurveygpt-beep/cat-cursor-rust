//! Films: every processor core plays the whole story, but only draws its own frames.

use std::io::Write as _;
use std::ops::Range;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::sync_channel;
use std::thread;

use cat_art::Pixmap;
use cat_art::canvas::blank;

pub const FPS: f64 = 60.0;

pub trait Film {
    /// In pixels.
    fn size(&self) -> (u32, u32);
    /// The story goes on by one frame. It is the same every time.
    fn step(&mut self, n: usize);
    fn draw(&mut self, n: usize, to: &mut Pixmap);
}

/// Films the frames and hands them over in order.
pub fn shoot<F: Film>(make: impl Fn() -> F + Sync, frames: Range<usize>, mut take: impl FnMut(&Pixmap)) {
    let cores = thread::available_parallelism().map_or(1, usize::from).min(frames.len().max(1));
    thread::scope(|s| {
        let reels: Vec<_> = (0..cores)
            .map(|core| {
                let (send, reel) = sync_channel(1);
                let (make, frames) = (&make, frames.clone());
                s.spawn(move || {
                    let mut film = make();
                    let (w, h) = film.size();
                    for n in 0..frames.end {
                        film.step(n);
                        if n >= frames.start && n % cores == core {
                            let mut to = blank(w, h);
                            film.draw(n, &mut to);
                            if send.send(to).is_err() {
                                return;
                            }
                        }
                    }
                });
                reel
            })
            .collect();
        for n in frames.clone() {
            take(&reels[n % cores].recv().expect("a core stopped drawing"));
        }
    });
}

/// Makes a video out of frames. ffmpeg has to be installed.
pub struct Camera(std::process::Child);

impl Camera {
    pub fn new(to: &Path, (w, h): (u32, u32), sound: Option<&Path>, from: f64) -> Self {
        let mut c = Command::new("ffmpeg");
        c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-r", "60", "-s", &format!("{w}x{h}")]);
        c.args(["-i", "-"]);
        if let Some(sound) = sound {
            c.args(["-ss", &from.to_string(), "-i"]).arg(sound).args(["-c:a", "aac", "-b:a", "256k", "-shortest"]);
        }
        c.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"]);
        c.args(["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709"]);
        c.args(["-c:v", "libx264", "-preset", "fast", "-crf", "17", "-movflags", "+faststart"]).arg(to);
        Self(c.stdin(Stdio::piped()).spawn().expect("ffmpeg is needed to make videos"))
    }
    pub fn take(&mut self, p: &Pixmap) {
        self.0.stdin.as_mut().expect("it was opened").write_all(p.data()).expect("ffmpeg has stopped");
    }
    pub fn done(mut self) {
        drop(self.0.stdin.take());
        assert!(self.0.wait().is_ok_and(|s| s.success()), "ffmpeg could not make the video");
    }
}

/// Runs one of the scripts that make the sound. They need Python with numpy.
pub fn sound(script: &str, folder: &Path) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join(script);
    let run = |python: &str| Command::new(python).arg(&script).arg(folder).status();
    let done = run("python3").or_else(|_| run("python"));
    assert!(done.is_ok_and(|s| s.success()), "{} needs Python with numpy", script.display());
}
