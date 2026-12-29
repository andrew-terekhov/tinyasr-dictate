//! The whole program with stand-ins for pw-record, notify-send and wtype, and the real models.
//! TINYASR_TEST_MODELS names the folder with the unpacked models. TINYASR_TEST_RU may name a recording in Russian
//! (WAV, 16 kHz mono, a 44-byte header) for the one test that needs it.

use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

struct Bench {
    dir: PathBuf,
}

impl Bench {
    fn new(name: &str, sound: &str, config: &str) -> Bench {
        let dir = std::env::temp_dir().join(format!("tinyasr-dictate-{name}-{}", std::process::id()));
        for d in ["bin", "run", "config/tinyasr-dictate"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        let b = Bench { dir };
        let at = b.dir.display();
        b.tool("pw-record", &format!("echo $$ $PPID >>{at}/recorded\n{sound}\nexec sleep 100"));
        b.tool("notify-send", &format!("[ \"$LC_ALL\" = C.UTF-8 ] || exit 1; printf '%s|' \"$@\" >>{at}/notified; echo >>{at}/notified; echo 7"));
        b.tool("omarchy-shell", &format!("[ \"$*\" = 'lock isLocked' ] && cat {at}/locked 2>/dev/null || echo false"));
        b.tool("wtype", &format!("echo $LC_ALL >>{at}/locale; printf '%s\\0' \"$@\" >>{at}/typed"));
        let models = std::env::var("TINYASR_TEST_MODELS").expect("TINYASR_TEST_MODELS: where are the models?");
        let config = format!("models = \"{models}\"\ntype_command = \"{at}/bin/wtype\"\n{config}");
        // most tests follow the states through them
        let config = if config.contains("notifications =") { config } else { config + "\nnotifications = \"all\"" };
        // a key twice is an error: a test's own `models` replaces this one
        let config = if config.matches("models =").count() > 1 { config.split_once('\n').unwrap().1.to_string() } else { config };
        std::fs::write(b.dir.join("config/tinyasr-dictate/config.toml"), config).unwrap();
        b
    }

    fn tool(&self, name: &str, body: &str) {
        let p = self.dir.join("bin").join(name);
        std::fs::write(&p, format!("#!/bin/bash\n{body}\n")).unwrap();
        std::fs::set_permissions(p, PermissionsExt::from_mode(0o755)).unwrap();
    }

    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.env("PATH", format!("{}:{}", self.dir.join("bin").display(), std::env::var("PATH").unwrap()));
        c.env_remove("LANG").env_remove("LC_ALL"); // as in the session of the phone
        c.env("XDG_RUNTIME_DIR", self.dir.join("run")).env("XDG_CONFIG_HOME", self.dir.join("config"));
        c
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_tinyasr-dictate")).args(args).output().unwrap()
    }

    /// Runs it, checks that it went well, returns what it said.
    fn ok(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap().trim().to_string()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.join(name)).unwrap_or_default()
    }

    fn until(&self, what: &str, mut f: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        while !f() {
            assert!(Instant::now() < end, "{what}: never\n{}", self.read("notified"));
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The texts typed, in order.
    fn texts(&self) -> Vec<String> {
        let typed = self.read("typed");
        let args: Vec<&str> = typed.split_terminator('\0').collect();
        assert!(args.chunks(2).all(|a| a.len() == 2 && a[0] == "--"), "{args:?}");
        args.chunks(2).map(|a| a[1].to_string()).collect()
    }

    /// Waits until the background process is over and its last notification is out.
    fn over(&self, last: &str) {
        self.until("idle", || self.ok(&["status"]) == "idle");
        self.until(last, || self.read("notified").contains(last));
    }

    fn recording(&self) {
        self.until("recording", || self.read("recorded").lines().count() > 0);
    }

    fn pids(&self) -> Vec<(i32, i32)> {
        let n = |s: Option<&str>| s.unwrap().parse().unwrap();
        self.read("recorded").lines().map(|l| (n(l.split(' ').next()), n(l.split(' ').nth(1)))).collect()
    }

    fn recorders_gone(&self) {
        for (p, _) in self.pids() {
            let alive = || std::fs::read_to_string(format!("/proc/{p}/stat")).is_ok_and(|s| !s.contains(") Z"));
            self.until("pw-record gone", || !alive());
        }
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = self.command(env!("CARGO_BIN_EXE_tinyasr-dictate")).arg("cancel").output();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Kennedy's inaugural address, 11 s, two sentences; then a pause that ends the last one.
fn play() -> String {
    format!("tail -c +45 '{}/tests/samples/en.wav'; head -c 96000 /dev/zero", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn two_starts_record_once_and_the_text_is_typed() {
    let b = Bench::new("twice", &play(), "live = false");
    assert_eq!(b.ok(&["start"]), "recording");
    assert_eq!(b.ok(&["start"]), "recording");
    b.recording();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(b.ok(&["stop"]), "recognizing");
    assert_eq!(b.run(&["start"]).status.code(), Some(1)); // busy, says so
    b.over("Done");
    assert_eq!(b.pids().len(), 1);
    b.recorders_gone();
    let typed = b.read("typed");
    let args: Vec<&str> = typed.split_terminator('\0').collect();
    assert!(args.len() == 2 && args[0] == "--" && args[1].contains("what your country can do"), "{args:?}");
    assert_eq!(b.read("locale").trim(), "C.UTF-8");
    let notified = b.read("notified");
    let lines: Vec<&str> = notified.lines().collect();
    assert!(lines.len() == 3 && lines[0].contains("Listening") && lines[1].contains("Recognizing"), "{notified}");
    assert!(!lines[0].contains("|-r|") && lines[1..].iter().all(|l| l.contains("|-r|7|")), "{notified}");
    assert!(!notified.contains("country"), "the text must stay out of notifications");
}

#[test]
fn starts_at_the_same_moment_record_once() {
    let b = Bench::new("race", "", "");
    std::thread::scope(|s| (0..8).for_each(|_| _ = s.spawn(|| assert_eq!(b.ok(&["start"]), "recording"))));
    b.recording();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(b.pids().len(), 1);
}

#[test]
fn toggle_dictates_russian() {
    let Ok(ru) = std::env::var("TINYASR_TEST_RU") else { return eprintln!("skipped: no TINYASR_TEST_RU") };
    let b = Bench::new("toggle", &format!("tail -c +45 '{ru}'"), "");
    assert_eq!(b.ok(&["toggle"]), "recording");
    b.recording();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(b.ok(&["toggle"]), "recognizing");
    b.over("Done");
    let typed = b.read("typed");
    assert!(typed.chars().filter(|c| ('\u{430}'..='\u{44f}').contains(c)).count() > 50 && !typed.contains('\n'), "{typed:?}");
}

#[test]
fn nothing_to_stop() {
    let b = Bench::new("idle", "", "");
    for c in ["stop", "cancel", "status"] {
        assert_eq!(b.ok(&[c]), "idle");
    }
    assert!(b.read("notified").is_empty() && b.read("recorded").is_empty());
}

#[test]
fn a_dead_socket_is_no_obstacle() {
    let b = Bench::new("stale", "", "");
    std::fs::create_dir_all(b.dir.join("run/tinyasr-dictate")).unwrap();
    drop(UnixListener::bind(b.dir.join("run/tinyasr-dictate/socket")).unwrap());
    assert_eq!(b.ok(&["stop"]), "idle");
    assert_eq!(b.ok(&["toggle"]), "recording");
    assert_eq!(b.ok(&["cancel"]), "cancelled");
}

#[test]
fn after_a_crash_the_microphone_is_free_and_start_works() {
    let b = Bench::new("crash", "", "");
    b.ok(&["start"]);
    b.recording();
    let (_, main) = b.pids()[0];
    assert!(Command::new("bash").args(["-c", &format!("kill -9 {main}")]).status().unwrap().success());
    b.recorders_gone();
    assert_eq!(b.ok(&["status"]), "idle");
    assert_eq!(b.ok(&["start"]), "recording");
    b.until("second recording", || b.pids().len() == 2);
}

#[test]
fn start_returns_at_once_and_keeps_no_descriptors() {
    let b = Bench::new("fds", "", "");
    let start = Instant::now();
    // omarchy-dictation holds a lock on 9; output() itself waits until nobody holds stdout and stderr
    let script = format!(
        "exec 9>'{0}/their.lock'; flock 9; '{1}' start; exec 9>&-; flock -n '{0}/their.lock' true && echo free",
        b.dir.display(), env!("CARGO_BIN_EXE_tinyasr-dictate")
    );
    let o = b.command("bash").args(["-c", &script]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "recording\nfree\n");
    assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
    assert_eq!(b.ok(&["status"]), "recording");
}

#[test]
fn cancel_types_nothing() {
    for stop_first in [false, true] {
        let b = Bench::new(if stop_first { "cancel2" } else { "cancel1" }, &play(), "");
        b.ok(&["start"]);
        b.recording();
        if stop_first {
            b.ok(&["stop"]);
        }
        assert_eq!(b.ok(&["cancel"]), "cancelled");
        b.over("Cancelled");
        b.recorders_gone();
        assert!(b.read("typed").is_empty() && !b.dir.join("run/tinyasr-dictate/last.txt").exists());
    }
}

#[test]
fn text_that_could_not_be_typed_is_kept() {
    let b = Bench::new("keep", &play(), "");
    b.tool("wtype", "exit 1");
    b.ok(&["start"]);
    b.recording();
    std::thread::sleep(Duration::from_millis(500));
    b.ok(&["stop"]);
    b.over("Could not type the text");
    let p = b.dir.join("run/tinyasr-dictate/last.txt");
    assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
    assert!(std::fs::read_to_string(p).unwrap().contains("country"));
    assert!(b.read("notified").contains("last.txt") && !b.read("notified").contains("country"));
}

#[test]
fn the_limit_is_an_ordinary_stop() {
    let b = Bench::new("limit", &play(), "max_seconds = 1");
    b.ok(&["start"]);
    b.over("Done");
    assert!(!b.read("typed").is_empty());
}

#[test]
fn silence_types_nothing() {
    let b = Bench::new("silence", "head -c 96000 /dev/zero", "");
    b.ok(&["start"]);
    b.recording();
    std::thread::sleep(Duration::from_millis(300));
    b.ok(&["stop"]);
    b.over("No speech heard");
    assert!(b.read("typed").is_empty());
}

#[test]
fn failures_are_told() {
    let b = Bench::new("nomodels", "", "models = \"/nowhere\"");
    b.ok(&["start"]);
    b.over("no model /nowhere/en-ru-uk.tzf; `tinyasr-dictate languages add en ru` downloads it");
    b.recorders_gone();

    let b = Bench::new("nomic", "exit 1", "");
    b.ok(&["start"]);
    b.over("no microphone");

    let b = Bench::new("badconfig", "", "max_seconds = \"x\"");
    assert_eq!(b.run(&["start"]).status.code(), Some(1));
    assert!(b.read("notified").contains("settings are wrong") && b.read("recorded").is_empty());
}

#[test]
fn a_text_that_starts_with_a_dash_is_a_text() {
    let b = Bench::new("dash", "", "");
    b.ok(&["type-test", "-M ctrl\nx"]);
    assert_eq!(b.read("typed"), "--\0-M ctrl x\0");
}

#[test]
fn sentences_are_typed_while_recording() {
    let b = Bench::new("live", &play(), "");
    b.ok(&["start"]);
    b.until("two sentences", || b.texts().len() >= 2);
    assert_eq!(b.ok(&["status"]), "recording");
    b.ok(&["stop"]);
    b.over("Done");
    let texts = b.texts();
    assert!(!texts[0].starts_with(' ') && texts[1..].iter().all(|t| t.starts_with(' ') && !t.starts_with("  ")), "{texts:?}");
    assert!(!b.dir.join("run/tinyasr-dictate/last.txt").exists());
}

#[test]
fn cancel_leaves_what_was_typed_and_adds_nothing() {
    let b = Bench::new("livecancel", &play(), "");
    b.ok(&["start"]);
    b.until("a sentence", || !b.texts().is_empty());
    assert_eq!(b.ok(&["cancel"]), "cancelled");
    b.over("What was typed stays in the field");
    let n = b.texts().len();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(b.texts().len(), n);
}

#[test]
fn after_a_failure_the_rest_is_kept_without_holes() {
    let b = Bench::new("livekeep", &play(), "");
    let at = b.dir.display().to_string();
    // the second sentence fails, a third would work again
    b.tool("wtype", &format!("echo x >>{at}/calls; [ $(wc -l <{at}/calls) = 2 ] && exit 1; printf '%s\\0' \"$@\" >>{at}/typed"));
    b.ok(&["start"]);
    b.until("told at once", || b.read("notified").contains("Cannot type"));
    b.ok(&["stop"]);
    b.over("Could not type the text");
    assert_eq!((b.texts().len(), b.read("calls").lines().count()), (1, 2));
    assert!(b.read("run/tinyasr-dictate/last.txt").chars().count() > 20);
}

#[test]
fn nothing_is_typed_into_the_lock_screen() {
    let b = Bench::new("locked", &play(), "");
    std::fs::write(b.dir.join("locked"), "true\n").unwrap();
    b.ok(&["start"]);
    b.until("told", || b.read("notified").contains("Cannot type"));
    b.ok(&["stop"]);
    b.over("the screen is locked");
    assert!(b.read("typed").is_empty() && !b.read("run/tinyasr-dictate/last.txt").is_empty());
}

#[test]
fn cancel_drops_sentences_that_wait_for_the_typing() {
    let b = Bench::new("queue", &play(), "");
    let at = b.dir.display().to_string();
    b.tool("wtype", &format!("printf '%s\\0' \"$@\" >>{at}/typed; sleep 3"));
    b.ok(&["start"]);
    b.until("a sentence", || !b.texts().is_empty());
    std::thread::sleep(Duration::from_millis(1500)); // the next ones are ready by now
    assert_eq!(b.ok(&["cancel"]), "cancelled");
    b.over("What was typed stays in the field");
    assert_eq!(b.texts().len(), 1);
}

#[test]
fn only_errors_are_notified_unless_asked() {
    for (level, fails, expected) in [("errors", false, 0), ("errors", true, 1), ("none", true, 0)] {
        let b = Bench::new(&format!("quiet-{level}-{fails}"), &play(), &format!("live = false\nnotifications = \"{level}\""));
        if fails {
            b.tool("wtype", "exit 1");
        }
        b.ok(&["start"]);
        b.recording();
        std::thread::sleep(Duration::from_millis(500));
        b.ok(&["stop"]);
        b.until("idle", || b.ok(&["status"]) == "idle");
        std::thread::sleep(Duration::from_millis(300)); // the last notification leaves after the socket
        assert_eq!(b.read("notified").matches("-p|-e").count(), expected, "{}", b.read("notified"));
        assert_eq!(b.dir.join("run/tinyasr-dictate/last.txt").exists(), fails);
    }
}

#[test]
fn a_wrong_download_changes_nothing() {
    let b = Bench::new("download", "", "models = \"/nowhere\"");
    let (at, file) = (b.dir.display().to_string(), b.dir.join("config/tinyasr-dictate/config.toml"));
    std::fs::write(&file, format!("# mine\nmodels = \"{at}/models\"\n")).unwrap();
    std::fs::write(b.dir.join("silero_vad.onnx.gz"), "not it").unwrap();
    let run = |args: &[&str]| b.command(env!("CARGO_BIN_EXE_tinyasr-dictate")).args(args).env("TINYASR_MODELS_URL", format!("file://{at}")).output().unwrap();
    b.tool("curl", &format!("cp {at}/silero_vad.onnx.gz \"$4\""));
    let o = run(&["languages", "add", "de"]);
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("wrong checksum"), "{o:?}");
    assert_eq!(std::fs::read_dir(b.dir.join("models")).unwrap().count(), 0);
    let o = run(&["languages", "add", "xx"]);
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("no model knows the language xx"));
    assert_eq!(std::fs::read_to_string(file).unwrap(), format!("# mine\nmodels = \"{at}/models\"\n"));
    let list = b.ok(&["languages", "all"]);
    assert!(list.starts_with("* en ") && list.contains("  de                fr-de.tzf"), "{list}");
}
