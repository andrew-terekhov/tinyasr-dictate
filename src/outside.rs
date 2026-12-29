//! The programs this one talks through: pw-record, notify-send and wtype.

use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use crate::config::Notifications;

pub const RATE: usize = 16_000;

/// Raw PCM from the default microphone, on the child's stdout. It ends with the thread that calls this.
pub fn record() -> std::io::Result<Child> {
    let mut c = Command::new("pw-record");
    c.args(["--raw", "--rate", "16000", "--channels", "1", "--format", "s16", "-"]);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // SAFETY: prctl is async-signal-safe.
    unsafe {
        c.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        })
    };
    c.spawn()
}

/// Waits for `child` at most `limit`, then kills it. Whether it ended well.
pub fn wait(child: &mut Child, limit: Duration) -> bool {
    let end = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Types `text` into the focused field.
pub fn type_text(command: &Path, text: &str) -> Result<(), String> {
    let name = command.display();
    let mut c = Command::new(command);
    // after "--" a text that starts with "-" is a text; without a UTF-8 locale wtype cannot read Cyrillic
    c.arg("--").arg(text).env("LC_ALL", "C.UTF-8");
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = c.spawn().map_err(|e| format!("{name}: {e}"))?;
    // measured on an iPhone XR: ~5 ms a character
    let limit = Duration::from_secs(30) + Duration::from_millis(30) * text.chars().count() as u32;
    if wait(&mut child, limit) { Ok(()) } else { Err(format!("{name} failed")) }
}

/// Whether the lock screen of Omarchy is up: what is typed then would land in its password field.
pub fn locked() -> bool {
    let mut c = Command::new("omarchy-shell");
    if std::env::var_os("OMARCHY_PATH").is_none() {
        c.env("OMARCHY_PATH", "/usr/share/omarchy");
    }
    c.args(["lock", "isLocked"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let Ok(mut child) = c.spawn() else { return false }; // not Omarchy
    let mut answer = String::new();
    wait(&mut child, Duration::from_secs(2)) && child.stdout.take().is_some_and(|mut o| o.read_to_string(&mut answer).is_ok()) && answer.trim() == "true"
}

/// A file only the user can read, replaced whole.
pub fn save_private(path: &Path, text: &str) -> std::io::Result<()> {
    let _ = std::fs::remove_file(path);
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?.write_all(text.as_bytes())
}

/// One notification whose text changes. A thread of its own sends it: a slow notification service delays nothing.
pub struct Notifier {
    which: Notifications,
    tx: Sender<(String, String, u32)>,
    done: Receiver<()>,
}

impl Notifier {
    pub fn new(which: Notifications) -> Notifier {
        let (tx, rx) = mpsc::channel::<(String, String, u32)>();
        let (done_tx, done) = mpsc::channel();
        std::thread::spawn(move || {
            let mut id = String::new();
            for (title, body, ms) in rx {
                let mut c = Command::new("notify-send");
                // the session may have no locale, and then notify-send refuses Cyrillic
                c.env("LC_ALL", "C.UTF-8");
                c.args(["-p", "-e", "-a", "Dictation", "-i", "audio-input-microphone", "-t", &ms.to_string()]);
                if !id.is_empty() {
                    c.args(["-r", &id]);
                }
                c.arg("--").arg(title).arg(body).stdin(Stdio::null()).stderr(Stdio::null());
                if let Ok(o) = c.output() {
                    let new = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if !new.is_empty() && new.bytes().all(|b| b.is_ascii_digit()) {
                        id = new;
                    }
                }
            }
            let _ = done_tx.send(());
        });
        Notifier { which, tx, done }
    }

    /// What is going on.
    pub fn state(&self, title: &str, body: &str, seconds: f32) {
        if self.which == Notifications::All {
            self.show(title, body, seconds);
        }
    }

    /// What went wrong.
    pub fn error(&self, title: &str, body: &str, seconds: f32) {
        if self.which != Notifications::None {
            self.show(title, body, seconds);
        }
    }

    fn show(&self, title: &str, body: &str, seconds: f32) {
        let _ = self.tx.send((title.into(), body.into(), (seconds * 1000.0) as u32));
    }

    /// Lets the last one out, for a few seconds at most.
    pub fn close(self) {
        drop(self.tx);
        let _ = self.done.recv_timeout(Duration::from_secs(5));
    }
}
