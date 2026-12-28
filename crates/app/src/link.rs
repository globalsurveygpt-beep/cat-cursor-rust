//! The settings run as a second process, so that they cost nothing while they are closed. The two halves of the app
//! talk through the second one's input and output, one line of JSON for each message.

use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};

use cat_core::pose::Act;
use serde_json::{Value, json};

/// One message, in either direction.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// Something was changed. Both texts are what would be written into the files.
    State { settings: String, styles: String },
    /// A language was added or removed.
    Languages,
    /// Let people hear this.
    Sound(Act),
    /// Come to the front.
    Show,
    /// Close the whole app.
    Quit,
}

impl Say {
    pub fn line(&self) -> String {
        let v = match self {
            Self::State { settings, styles } => json!({ "settings": settings, "styles": styles }),
            Self::Languages => json!("languages"),
            Self::Sound(act) => json!({ "sound": act.name() }),
            Self::Show => json!("show"),
            Self::Quit => json!("quit"),
        };
        format!("{v}\n")
    }
    pub fn read(line: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(line).ok()?;
        match v.as_str() {
            Some("languages") => return Some(Self::Languages),
            Some("show") => return Some(Self::Show),
            Some("quit") => return Some(Self::Quit),
            _ => {}
        }
        if let Some(act) = v.get("sound") {
            return Act::from_name(act.as_str()?).map(Self::Sound);
        }
        let text = |k: &str| Some(v.get(k)?.as_str()?.to_owned());
        Some(Self::State { settings: text("settings")?, styles: text("styles")? })
    }
}

/// The settings, seen from the main half.
pub struct Child {
    process: std::process::Child,
    to: ChildStdin,
    from: Receiver<Say>,
}

impl Child {
    /// Opens the settings. `wake` is called from another thread whenever they say something, and when they close.
    pub fn start(wake: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        let exe = std::env::current_exe()?;
        let mut process = Command::new(exe).arg("--settings").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let (Some(to), Some(out)) = (process.stdin.take(), process.stdout.take()) else {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        };
        let (send, from) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Some(s) = Say::read(&line) {
                    _ = send.send(s);
                    wake();
                }
            }
            wake();
        });
        Ok(Self { process, to, from })
    }
    pub fn id(&self) -> u32 {
        self.process.id()
    }
    pub fn alive(&mut self) -> bool {
        matches!(self.process.try_wait(), Ok(None))
    }
    pub fn say(&mut self, s: &Say) {
        _ = self.to.write_all(s.line().as_bytes()).and_then(|()| self.to.flush());
    }
    /// Everything that was said since the last time.
    pub fn heard(&self) -> Vec<Say> {
        self.from.try_iter().collect()
    }
    /// Closes the settings, and waits a moment until they are gone.
    pub fn end(self) {
        let Self { mut process, to, .. } = self;
        // They close when nobody talks to them any more.
        drop(to);
        for _ in 0..60 {
            if !matches!(process.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        _ = process.kill();
        _ = process.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_arrive_as_they_were_sent() {
        let state = Say::State { settings: r#"{"size":72.0}"#.into(), styles: "[{\"name\":\"Ж\\n\"}]".into() };
        for s in [state, Say::Languages, Say::Sound(Act::BothPaws), Say::Show, Say::Quit] {
            let line = s.line();
            assert_eq!(line.matches('\n').count(), 1, "one line: {line}");
            assert_eq!(Say::read(&line), Some(s));
        }
        for odd in ["", "{}", "3", r#"{"sound":"bark"}"#, r#"{"settings":3,"styles":"[]"}"#] {
            assert_eq!(Say::read(odd), None);
        }
    }
}
