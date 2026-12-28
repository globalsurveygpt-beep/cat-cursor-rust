//! Which sound goes with which move. The files are in `Sounds/`.

use crate::pose::Act;
use crate::style::Animal;

/// The name of the sound, without its ending. Quiet moves have none.
pub const fn name(act: Act, animal: Animal) -> Option<&'static str> {
    Some(match act {
        Act::LeftPaw | Act::BothPaws => "tap",
        Act::RightPaw => "tap2",
        Act::Roll => "roll",
        Act::Purr => "purr",
        Act::Fall => "fall",
        Act::Meow => match animal {
            Animal::Cat => "voice-cat",
            Animal::Fox => "voice-fox",
            Animal::Bunny => "voice-bunny",
            Animal::Bear => "voice-bear",
            Animal::Dog => "voice-dog",
            Animal::Picture => "voice-picture",
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_there() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Sounds");
        for act in Act::ALL {
            for animal in Animal::ALL {
                let Some(n) = name(*act, *animal) else { continue };
                let file = std::fs::read(format!("{folder}/{n}.wav")).unwrap_or_else(|e| panic!("{n}: {e}"));
                assert!(file.starts_with(b"RIFF") && file.len() > 2000, "{n}");
            }
        }
    }
}
