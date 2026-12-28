//! Short sounds for what the cat does. The files are made by promo/sound.py.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use cat_core::pose::Act;

use crate::model::Wish;

macro_rules! files {
    ($($name:literal),+ $(,)?) => {
        const FILES: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../../../Sounds/", $name, ".wav")))),+];
    };
}
files![
    "tap",
    "tap2",
    "roll",
    "purr",
    "fall",
    "voice-cat",
    "voice-fox",
    "voice-bunny",
    "voice-bear",
    "voice-dog",
    "voice-picture",
];

/// A sound without its file: 16 bits, with the channels taking turns.
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    pub channels: u16,
    pub rate: u32,
    pub samples: Vec<i16>,
}

fn load(name: &str) -> Option<Wave> {
    wave(FILES.iter().find(|(n, _)| *n == name)?.1)
}
fn wave(file: &[u8]) -> Option<Wave> {
    let (mut rest, mut format) = (file.strip_prefix(b"RIFF")?.get(8..)?, None);
    loop {
        let (id, size) = (rest.get(..4)?, u32::from_le_bytes(rest.get(4..8)?.try_into().ok()?) as usize);
        let body = rest.get(8..8 + size)?;
        let at = |i: usize| body.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        match id {
            b"fmt " if at(0)? == 1 && at(14)? == 16 => {
                format = Some((at(2)?, u32::from(at(4)?) | u32::from(at(6)?) << 16));
            }
            b"data" => {
                let (channels, rate) = format?;
                let samples = body.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
                return Some(Wave { channels, rate, samples });
            }
            _ => {}
        }
        rest = rest.get(8 + size + size % 2..)?;
    }
}

/// What is sounding right now.
#[derive(Default)]
struct Playing {
    began: HashMap<&'static str, Instant>,
    now: usize,
}
static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);

/// Plays the sound that goes with a move, if there is one and people want to hear it.
pub fn play(act: Act, wish: &Wish) {
    let Some(name) = cat_core::sound::name(act, wish.style.animal).filter(|_| wish.set.sounds) else { return };
    let mut lock = PLAYING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let playing = lock.get_or_insert_default();
    // Holding a volume key must not stutter.
    let again = playing.began.get(name).is_some_and(|t| t.elapsed() < Duration::from_millis(450));
    if playing.now >= 6 || again && !act.is_tap() {
        return;
    }
    playing.began.insert(name, Instant::now());
    playing.now += 1;
    drop(lock);
    let volume = wish.set.sound_volume as f32;
    // Waking the speakers must never stall the cat.
    let sound = move || {
        if let Some(mut w) = load(name) {
            w.samples.iter_mut().for_each(|s| *s = (f32::from(*s) * volume) as i16);
            crate::system::speak(&w);
        }
        if let Some(p) = PLAYING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
            p.now -= 1;
        }
    };
    if std::thread::Builder::new().name("sound".into()).stack_size(256 * 1024).spawn(sound).is_err() {
        PLAYING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_default().now -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_can_be_read() {
        for (name, _) in FILES {
            let w = load(name).unwrap_or_else(|| panic!("{name}"));
            assert!(w.samples.len() > 1000 && (8000..=48000).contains(&w.rate) && w.channels <= 2, "{name}");
            let loud = w.samples.iter().map(|s| s.unsigned_abs()).max();
            assert!(loud > Some(3000), "{name} is silent");
        }
        assert_eq!(wave(b"RIFF"), None);
        assert_eq!(wave(&FILES[0].1[..60]), None);
    }
}
