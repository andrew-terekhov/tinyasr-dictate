//! One recording at a time. `start` leaves a background process that records, recognizes, types and ends. It holds a
//! lock for as long as it lives (so a second one cannot start, and a crash frees it) and listens on a socket.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::config::{Config, Notifications};
use crate::outside::{self, Notifier, RATE};
use crate::recognize::Recognizer;
use crate::text;

/// Recorded on after `stop`: the last word is often still being said, and pw-record hands audio over in blocks.
const TAIL: Duration = Duration::from_millis(250);

/// Bytes handed on at a time: a quarter of a second.
const BLOCK: usize = RATE / 2;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Recording,
    Recognizing,
    Typing,
    Cancelled,
    Over,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Recording => "recording",
            State::Recognizing => "recognizing",
            State::Typing => "typing",
            State::Cancelled | State::Over => "", // as if nobody answered
        }
    }
}

enum Event {
    Stop,
    Cancel,
    /// pw-record is over; how many bytes came.
    Recorded(usize),
    /// Text that will not change any more: a sentence, or all of it.
    Piece(String),
    /// Nothing more comes.
    Finished(Result<(), String>),
}

fn dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()).ok_or("XDG_RUNTIME_DIR is not set")?;
    let d = PathBuf::from(base).join("tinyasr-dictate");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    Ok(d)
}

/// What the background process says to `command`; None when there is none.
fn ask(command: &str) -> Result<Option<String>, String> {
    let Ok(mut s) = UnixStream::connect(dir()?.join("socket")) else { return Ok(None) };
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let mut answer = String::new();
    if writeln!(s, "{command}").is_err() || s.read_to_string(&mut answer).is_err() {
        return Ok(None);
    }
    let answer = answer.trim().to_string();
    Ok((!answer.is_empty()).then_some(answer))
}

fn lock() -> Result<Option<File>, String> {
    let path = dir()?.join("lock");
    let f = std::fs::OpenOptions::new().write(true).create(true).truncate(false).mode(0o600).open(&path);
    let f = f.map_err(|e| format!("{}: {e}", path.display()))?;
    // SAFETY: the descriptor is open.
    Ok((unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(f))
}

pub fn status() -> Result<(), String> {
    println!("{}", ask("status")?.as_deref().unwrap_or("idle"));
    Ok(())
}

pub fn stop() -> Result<(), String> {
    println!("{}", ask("stop")?.as_deref().unwrap_or("idle"));
    Ok(())
}

pub fn cancel() -> Result<(), String> {
    println!("{}", ask("cancel")?.as_deref().unwrap_or("idle"));
    Ok(())
}

pub fn toggle() -> Result<(), String> {
    match ask("toggle")? {
        Some(state) => println!("{state}"),
        None => return start(),
    }
    Ok(())
}

pub fn start() -> Result<(), String> {
    let config = Config::load().inspect_err(|e| {
        let n = Notifier::new(Notifications::Errors);
        n.error("Dictation settings are wrong", e, 10.0);
        n.close();
    })?;
    for _ in 0..40 {
        if let Some(lock) = lock()? {
            return launch(config, lock);
        }
        match ask("status")?.as_deref() {
            Some("recording") => {
                println!("recording");
                return Ok(());
            }
            Some(_) => return Err("the previous recording is still being recognized".into()),
            None => std::thread::sleep(Duration::from_millis(25)), // it is just starting or ending
        }
    }
    Err("the previous dictation does not answer".into())
}

/// Leaves the background process. The socket is there before this returns, so a `stop` right after is heard.
fn launch(config: Config, lock: File) -> Result<(), String> {
    let path = dir()?.join("socket");
    let _ = std::fs::remove_file(&path); // of a process that crashed: the lock was free
    let listener = UnixListener::bind(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    // SAFETY: this process has a single thread here, so the child may go on as usual.
    match unsafe { libc::fork() } {
        -1 => Err(format!("fork: {}", std::io::Error::last_os_error())),
        0 => {
            detach([lock.as_raw_fd(), listener.as_raw_fd()]);
            background(config, lock, listener);
            std::process::exit(0)
        }
        _ => {
            println!("recording");
            Ok(())
        }
    }
}

/// Own session, no terminal, none of the descriptors of whoever called us except `keep`.
fn detach(mut keep: [i32; 2]) {
    keep.sort();
    // SAFETY: only descriptors that nothing here uses are closed.
    unsafe {
        libc::setsid();
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR | libc::O_CLOEXEC);
        (0..3).for_each(|fd| _ = libc::dup2(null, fd));
        let close = |from: i32, to: u32| if from as u32 <= to { libc::syscall(libc::SYS_close_range, from as u32, to, 0u32); };
        close(3, keep[0] as u32 - 1);
        close(keep[0] + 1, keep[1] as u32 - 1);
        close(keep[1] + 1, u32::MAX);
    }
    let _ = std::env::set_current_dir("/");
}

fn serve(listener: UnixListener, state: Arc<Mutex<State>>, tx: Sender<Event>) {
    for conn in listener.incoming().flatten() {
        let _ = conn.set_read_timeout(Some(Duration::from_secs(1)));
        let mut line = String::new();
        if BufReader::new((&conn).take(64)).read_line(&mut line).is_err() {
            continue;
        }
        let mut s = state.lock().unwrap();
        let answer = match (line.trim(), *s) {
            ("stop" | "toggle", State::Recording) => {
                *s = State::Recognizing;
                let _ = tx.send(Event::Stop);
                s.name()
            }
            ("cancel", State::Recording | State::Recognizing) => {
                *s = State::Cancelled; // sentences may be waiting before the event
                let _ = tx.send(Event::Cancel);
                "cancelled"
            }
            _ => s.name(),
        };
        drop(s);
        let _ = writeln!(&conn, "{answer}");
    }
}

fn background(config: Config, lock: File, listener: UnixListener) {
    let notifier = Notifier::new(config.notifications);
    let state = Arc::new(Mutex::new(State::Recording));
    let mut output = Output { config: &config, typed: false, unsent: String::new(), why: String::new() };
    let end = dictate(&config, listener, &state, &notifier, &mut output);
    match end {
        End::Cancelled if output.typed => notifier.state("Cancelled", "What was typed stays in the field", 3.0),
        End::Cancelled => notifier.state("Cancelled", "", 1.5),
        _ if !output.unsent.is_empty() => notifier.error("Could not type the text", &keep(&output.unsent, &output.why), 15.0),
        End::Failed(e) => notifier.error("Dictation failed", &e, 8.0),
        End::Done if output.typed => notifier.state("Done", "", 1.5),
        End::Done => notifier.state("No speech heard", "", 8.0),
    }
    // from here on the next recording may start; only the notification is still on its way
    *state.lock().unwrap() = State::Over;
    let _ = dir().map(|d| std::fs::remove_file(d.join("socket")));
    drop(lock);
    notifier.close();
}

fn keep(text: &str, why: &str) -> String {
    let saved = dir().and_then(|d| {
        let p = d.join("last.txt");
        outside::save_private(&p, text).map(|()| p).map_err(|e| e.to_string())
    });
    match saved {
        Ok(p) => format!("{why}\nThe text is saved: {}", p.display()),
        Err(e) => format!("{why}\nSaving the text failed too: {e}"),
    }
}

/// Where the pieces go: into the field, or, from the first that could not be typed on, aside. So what is in the
/// field never has a hole in it.
struct Output<'a> {
    config: &'a Config,
    typed: bool,
    unsent: String,
    why: String,
}

impl Output<'_> {
    /// Whether this one was the first that could not be typed.
    fn piece(&mut self, text: &str) -> bool {
        let first = self.unsent.is_empty();
        if first {
            let spaced = if self.typed && text::spaced(text) { format!(" {text}") } else { text.to_string() };
            let sent = if outside::locked() { Err("the screen is locked".into()) } else { outside::type_text(&self.config.type_command, &spaced) };
            match sent {
                Ok(()) => {
                    self.typed = true;
                    return false;
                }
                Err(e) => self.why = e,
            }
        } else if text::spaced(text) {
            self.unsent.push(' ');
        }
        self.unsent.push_str(text);
        first
    }
}

enum End {
    Done,
    Cancelled,
    Failed(String),
}

fn dictate(
    config: &Config, listener: UnixListener, state: &Arc<Mutex<State>>, notifier: &Notifier, output: &mut Output,
) -> End {
    let mut recorder = match outside::record() {
        Ok(r) => r,
        Err(e) => return End::Failed(format!("pw-record: {e}")),
    };
    let limit = Duration::from_secs(config.max_seconds as u64);
    let end = Instant::now() + limit;
    notifier.state("Listening", "", limit.as_secs_f32() + 5.0);

    let (tx, rx) = mpsc::channel();
    let (tx1, tx2, state1) = (tx.clone(), tx.clone(), state.clone());
    std::thread::spawn(move || serve(listener, state1, tx1));

    // the audio waits in the channel while the models load; its end is the end of the recording
    let (audio_tx, audio_rx) = mpsc::channel::<Vec<f32>>();
    let mut out = recorder.stdout.take().unwrap();
    let most = (config.max_seconds as usize + 2) * RATE * 2;
    std::thread::spawn(move || {
        let mut total = 0;
        while total < most {
            let mut pcm = Vec::with_capacity(BLOCK);
            let _ = out.by_ref().take(BLOCK as u64).read_to_end(&mut pcm);
            total += pcm.len();
            let _ = audio_tx.send(samples(&pcm));
            if pcm.len() < BLOCK {
                break;
            }
        }
        let _ = tx2.send(Event::Recorded(total));
    });

    let config1 = config.clone();
    std::thread::spawn(move || {
        let work = || {
            let mut r = Recognizer::load(&config1, None)?;
            let next = || audio_rx.recv().ok();
            let out = |text| _ = tx.send(Event::Piece(text));
            if config1.by_sentence() { r.live(next, out) } else { r.whole(next, out) }.map(|_| ())
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
        let _ = tx.send(Event::Finished(result.unwrap_or_else(|_| Err("recognition crashed".into()))));
    });

    // `until`: when to stop waiting for what comes next: the limit, the tail after `stop`, pw-record's end
    let (mut stopping, mut recorded, mut until) = (false, false, Some(end));
    let result = loop {
        let wait = until.map_or(Duration::from_secs(3600), |t| t.saturating_duration_since(Instant::now()));
        match rx.recv_timeout(wait) {
            Ok(Event::Stop) => {
                notifier.state("Recognizing", "", 120.0);
                until = Some(Instant::now() + TAIL);
            }
            Ok(Event::Cancel) => break End::Cancelled,
            Ok(Event::Recorded(bytes)) => {
                (recorded, until) = (true, None);
                let mut s = state.lock().unwrap();
                if *s == State::Recording {
                    if bytes < RATE / 2 {
                        break End::Failed("pw-record ended: no microphone".into());
                    }
                    *s = State::Recognizing; // the microphone went away, or the limit
                    notifier.state("Recognizing", "", 120.0);
                } else if bytes == 0 {
                    break End::Failed("nothing came from the microphone".into());
                }
            }
            Ok(Event::Piece(text)) => {
                {
                    let mut s = state.lock().unwrap();
                    if *s == State::Cancelled {
                        break End::Cancelled;
                    }
                    if !config.by_sentence() {
                        *s = State::Typing; // from here on `cancel` is told that it is too late
                    }
                }
                if !config.by_sentence() {
                    output.piece(&text);
                    break End::Done;
                }
                if output.piece(&text) && !recorded {
                    notifier.error("Cannot type the text", "Still recording; the text will be saved to a file", 15.0);
                }
            }
            Ok(Event::Finished(Ok(()))) => break End::Done,
            Ok(Event::Finished(Err(e))) => break End::Failed(e),
            Err(_) if recorded => break End::Failed("recognition did not answer".into()),
            Err(_) if !stopping => {
                let mut s = state.lock().unwrap();
                if *s == State::Recording {
                    *s = State::Recognizing;
                    notifier.state("Recognizing", "", 120.0);
                }
                // SAFETY: the child is not reaped yet, so its number is still its own.
                unsafe { libc::kill(recorder.id() as i32, libc::SIGINT) };
                (stopping, until) = (true, Some(Instant::now() + Duration::from_secs(2)));
            }
            Err(_) => {
                let _ = recorder.kill();
                until = None;
            }
        }
    };
    let _ = recorder.kill();
    let _ = recorder.wait();
    result
}

fn samples(pcm: &[u8]) -> Vec<f32> {
    pcm.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
}
