//! tinyasr-dictate: dictation on the device itself.

mod config;
mod control;
mod models;
mod outside;
mod recognize;
mod text;
mod wav;

use std::time::{Duration, Instant};

use config::Config;

const USAGE: &str = "\
tinyasr-dictate start|stop|toggle   record; stop and type what is left; one or the other
tinyasr-dictate cancel              drop the recording and what is not typed yet
tinyasr-dictate status              idle, recording, recognizing or typing
tinyasr-dictate file WAV [--lang CODE] [--live] [--stats]
                                    recognize a file; --live: sentence by sentence, as while
                                    dictating; --stats: time and memory on stderr
tinyasr-dictate languages [all]     the languages to choose from; all: every one there is
tinyasr-dictate languages set|add|remove CODE...
                                    change them; a missing model is downloaded
tinyasr-dictate type-test [TEXT]    type a sample into the focused field after 3 seconds
tinyasr-dictate --version";

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["start"] => control::start(),
        ["stop"] => control::stop(),
        ["toggle"] => control::toggle(),
        ["cancel"] => control::cancel(),
        ["status"] => control::status(),
        ["file", ref rest @ ..] => file(rest),
        ["languages", ref rest @ ..] => models::command(rest),
        ["type-test"] => type_test(None),
        ["type-test", text] => type_test(Some(text)),
        ["-V" | "--version"] => {
            println!("tinyasr-dictate {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["-h" | "--help" | "help"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("tinyasr-dictate: {e}");
        std::process::exit(1);
    }
}

fn file(args: &[&str]) -> Result<(), String> {
    let (mut path, mut lang, mut live, mut stats) = (None, None, false, false);
    let mut it = args.iter();
    while let Some(&a) = it.next() {
        match a {
            "--lang" => lang = Some(*it.next().ok_or("--lang: which language?")?),
            "--live" => live = true,
            "--stats" => stats = true,
            _ if path.is_none() => path = Some(a),
            _ => return Err(format!("unexpected argument: {a}")),
        }
    }
    let path = path.ok_or("which file?")?;
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let audio = wav::read(&bytes).map_err(|e| format!("{path}: {e}"))?;
    drop(bytes);
    let config = Config::load()?;
    let start = Instant::now();
    let mut r = recognize::Recognizer::load(&config, lang)?;
    let loaded = start.elapsed().as_secs_f32();
    // the audio comes in the blocks of a recording; `out` tells how much had been heard when a sentence was ready
    let heard = std::cell::Cell::new(0);
    let blocks = &mut audio.chunks(outside::RATE / 4);
    let next = || blocks.next().map(|b| (heard.set(heard.get() + b.len()), b.to_vec()).1);
    let out = |text: String| {
        if stats && live {
            eprintln!("at {:.1} s, {:.2} s of work", heard.get() as f32 / 16_000.0, start.elapsed().as_secs_f32() - loaded);
        }
        println!("{text}");
    };
    let found = if live { r.live(next, out)? } else { r.whole(next, out)? };
    let took = start.elapsed().as_secs_f32() - loaded;
    if stats {
        let seconds = audio.len() as f32 / 16_000.0;
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let peak = status.lines().find_map(|l| l.strip_prefix("VmHWM:")).and_then(|v| v.split_whitespace().next()?.parse::<f32>().ok());
        eprintln!(
            "audio {seconds:.1} s, language {}, load {loaded:.2} s, recognition {took:.2} s, peak memory {:.0} MB",
            found.as_deref().unwrap_or("-"), peak.unwrap_or(0.0) / 1024.0
        );
    }
    if found.is_none() {
        eprintln!("no speech heard");
    }
    Ok(())
}

fn type_test(text: Option<&str>) -> Result<(), String> {
    let config = Config::load()?;
    eprintln!("Put the cursor into a text field: typing in 3 seconds.");
    std::thread::sleep(Duration::from_secs(3));
    match text {
        Some(t) => outside::type_text(&config.type_command, &text::clean(t, config.paragraphs)),
        // the second text starts with "-" and goes through the same way
        None => ["Съешь ещё этих мягких французских булок. Hello, world! «Ёж» — №5, 100%? ", "-a dash first"]
            .iter()
            .try_for_each(|t| outside::type_text(&config.type_command, t)),
    }
}
