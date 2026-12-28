//! Plays a sound to its end. Every sound has its own thread, so waiting here is fine.

use std::time::Duration;

use objc2::AnyThread as _;
use objc2_avf_audio::AVAudioPlayer;
use objc2_foundation::NSData;

use crate::sounds::Wave;

/// The players want a whole file.
fn file(w: &Wave) -> Vec<u8> {
    let (size, align) = (size_of_val(&w.samples[..]) as u32, w.channels * 2);
    let mut f = Vec::with_capacity(size as usize + 44);
    f.extend(b"RIFF");
    f.extend((size + 36).to_le_bytes());
    f.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    f.extend(w.channels.to_le_bytes());
    f.extend(w.rate.to_le_bytes());
    f.extend((w.rate * u32::from(align)).to_le_bytes());
    f.extend(align.to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(b"data");
    f.extend(size.to_le_bytes());
    f.extend(w.samples.iter().flat_map(|s| s.to_le_bytes()));
    f
}

pub fn speak(w: &Wave) {
    // SAFETY: the player is only used by this thread, and stays alive until the sound has ended.
    unsafe {
        let Ok(player) = AVAudioPlayer::initWithData_error(AVAudioPlayer::alloc(), &NSData::from_vec(file(w))) else {
            return;
        };
        if player.play() {
            std::thread::sleep(Duration::from_secs_f64(player.duration() + 0.15));
            // The speakers may have needed a moment to wake up.
            for _ in 0..40 {
                if !player.isPlaying() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_understand_our_files() {
        let w = Wave { channels: 2, rate: 44_100, samples: vec![0; 8820] };
        // SAFETY: only used here.
        let long = unsafe {
            let p = AVAudioPlayer::initWithData_error(AVAudioPlayer::alloc(), &NSData::from_vec(file(&w)));
            p.expect("a good file").duration()
        };
        assert!((long - 0.1).abs() < 1e-3, "{long}");
    }
}
