//! Which model files there are, which one serves which language, and fetching them.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::config::{self, Config};

/// The commit of tinyasr whose models these are, the one in vendor/.
const COMMIT: &str = "8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0";

pub const VAD: &str = "silero_vad.onnx";
pub const LID: &str = "tinylid.bin";
pub const PARAGRAPHS: &str = "tinypar.tpar";

struct Entry {
    name: &'static str,
    sha256: &'static str,
    bytes: u64,
    languages: Vec<&'static str>,
}

fn catalog() -> Vec<Entry> {
    let lines = include_str!("models.txt").lines().filter(|l| !l.starts_with('#'));
    let entry = |l: &'static str| {
        let mut w = l.split(' ');
        let mut next = || w.next().unwrap_or_default();
        Entry { name: next(), sha256: next(), bytes: next().parse().unwrap_or(0), languages: w.collect() }
    };
    lines.map(entry).collect()
}

/// tinyasr's rule for codes: any case, `_` or `-`; a plain code stands for its variants.
pub fn matches(code: &str, asked: &str) -> bool {
    let norm = |s: &str| s.to_lowercase().replace('_', "-");
    let (code, asked) = (norm(code), norm(asked));
    code == asked || code.split('-').next() == Some(&asked)
}

/// The code as it goes into the settings: the model's own spelling, or the plain code of several variants.
fn known(asked: &str) -> Result<String, String> {
    let all: Vec<&str> = catalog().iter().flat_map(|e| e.languages.clone()).collect();
    let exact = all.iter().find(|c| matches(c, asked) && c.chars().count() == asked.chars().count());
    match exact {
        Some(c) => Ok(c.to_string()),
        None if all.iter().any(|c| matches(c, asked)) => Ok(asked.to_lowercase()),
        None => Err(format!("no model knows the language {asked}; see `tinyasr-dictate languages all`")),
    }
}

/// The model file for each of `languages`: as few files as possible, since each change of file costs time. `prefer`
/// (the setting `model`) is taken where it is as good as another. A file that is not in the catalog is the user's own
/// and serves them all.
pub fn plan(languages: &[String], prefer: Option<&str>) -> Result<Vec<(String, String)>, String> {
    let mut models: Vec<Entry> = catalog().into_iter().filter(|e| !e.languages.is_empty()).collect();
    if let Some(p) = prefer {
        match models.iter().position(|e| e.name == p) {
            Some(i) => models[..=i].rotate_right(1),
            None => return Ok(languages.iter().map(|l| (l.clone(), p.to_string())).collect()),
        }
    }
    let serves = |e: &Entry, l: &str| e.languages.iter().any(|c| matches(c, l));
    let mut files: Vec<Option<&str>> = vec![None; languages.len()];
    while let Some(i) = files.iter().position(Option::is_none) {
        let left: Vec<usize> = (0..languages.len()).filter(|&i| files[i].is_none()).collect();
        let count = |e: &Entry| left.iter().filter(|&&i| serves(e, &languages[i])).count();
        let most = models.iter().map(count).max().unwrap_or(0);
        let Some(best) = models.iter().find(|e| most > 0 && count(e) == most) else {
            return Err(format!("no model knows the language {}; see `tinyasr-dictate languages all`", languages[i]));
        };
        left.iter().filter(|&&i| serves(best, &languages[i])).for_each(|&i| files[i] = Some(best.name));
    }
    Ok(languages.iter().cloned().zip(files.into_iter().flatten().map(String::from)).collect())
}

fn run(c: &mut Command) -> Result<Vec<u8>, String> {
    let name = c.get_program().to_string_lossy().into_owned();
    let o = c.stdin(Stdio::null()).stderr(Stdio::inherit()).output().map_err(|e| format!("{name}: {e}"))?;
    if o.status.success() { Ok(o.stdout) } else { Err(format!("{name} failed")) }
}

fn intact(e: &Entry, packed: &Path) -> Result<bool, String> {
    let sum = run(Command::new("sha256sum").arg(packed))?;
    // a name with odd characters gets a backslash before the sum
    Ok(String::from_utf8_lossy(&sum).trim_start_matches('\\').starts_with(e.sha256))
}

/// Whole or not at all.
fn unpack(packed: &Path, to: &Path) -> Result<(), String> {
    let new = to.with_added_extension("new");
    let failed = |err: std::io::Error| format!("{}: {err}", new.display());
    let out = std::fs::File::create(&new).map_err(failed)?;
    let done = Command::new("gzip").arg("-dc").arg(packed).stdout(out).status().map_err(|err| format!("gzip: {err}"));
    let result = match done {
        Ok(s) if s.success() => std::fs::rename(&new, to).map_err(failed),
        Ok(_) => Err("gzip failed".into()),
        Err(err) => Err(err),
    };
    let _ = std::fs::remove_file(&new); // only there after a failure
    result
}

/// Puts one file into `dir`: from the .gz the user has put there, or else downloaded.
fn fetch(e: &Entry, dir: &Path) -> Result<(), String> {
    let (to, own) = (dir.join(e.name), dir.join(format!("{}.gz", e.name)));
    if own.is_file() && intact(e, &own)? {
        eprintln!("Unpacking {}", own.display());
        return unpack(&own, &to);
    }
    let base = std::env::var("TINYASR_MODELS_URL")
        .unwrap_or_else(|_| format!("https://raw.githubusercontent.com/dkaraush/tinyasr/{COMMIT}/models"));
    std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let packed = dir.join(format!("{}.gz.new", e.name));
    eprintln!("Downloading {} ({} MB)", e.name, e.bytes.div_ceil(1_000_000));
    let result = run(Command::new("curl").args(["-fL", "--progress-bar", "-o"]).arg(&packed).arg(format!("{base}/{}.gz", e.name)))
        .and_then(|_| intact(e, &packed))
        .and_then(|ok| if ok { unpack(&packed, &to) } else { Err(format!("{}: wrong checksum, not installed", e.name)) });
    let _ = std::fs::remove_file(&packed);
    result
}

fn list(c: &Config, all: bool) -> Result<(), String> {
    let used = plan(&c.languages, c.model.as_deref())?;
    let line = |used: bool, code: &str, file: &str, bytes: u64| {
        let state = if c.find(file).is_some() { "installed".into() } else { format!("{} MB to download", bytes.div_ceil(1_000_000)) };
        println!("{} {code:<17} {file:<27} {state}", if used { '*' } else { ' ' });
    };
    let size = |f: &str| catalog().iter().find(|e| e.name == f).map_or(0, |e| e.bytes);
    used.iter().for_each(|(l, f)| line(true, l, f, size(f)));
    if all {
        for e in catalog() {
            for l in e.languages.iter().filter(|l| !used.iter().any(|(u, f)| f == e.name && matches(l, u))) {
                line(false, l, e.name, e.bytes);
            }
        }
    }
    Ok(())
}

/// `tinyasr-dictate languages ...`
pub fn command(args: &[&str]) -> Result<(), String> {
    let c = Config::load()?;
    let (what, codes) = match args {
        [] => return list(&c, false),
        ["all"] => return list(&c, true),
        [what @ ("set" | "add" | "remove"), codes @ ..] if !codes.is_empty() => (*what, codes),
        _ => return Err("languages [all | set CODE... | add CODE... | remove CODE...]".into()),
    };
    // "en,ru" is as good as "en ru"
    let codes = codes.iter().flat_map(|a| a.split(',')).filter(|a| !a.is_empty()).map(known).collect::<Result<Vec<_>, _>>()?;
    let mut languages = if what == "set" { vec![] } else { c.languages.clone() };
    for l in codes {
        let there = languages.iter().position(|x| x.eq_ignore_ascii_case(&l));
        match (what, there) {
            ("remove", Some(i)) => _ = languages.remove(i),
            ("remove", None) => return Err(format!("{l} is not one of {}", c.languages.join(", "))),
            (_, None) => languages.push(l),
            _ => {}
        }
    }
    if languages.is_empty() {
        return Err("at least one language is needed".into());
    }
    // the files first: settings that name a missing model would stop dictation
    let mut files = vec![VAD.to_string()];
    files.extend((languages.len() > 1).then(|| LID.to_string()));
    files.extend(c.paragraphs.then(|| PARAGRAPHS.to_string()));
    files.extend(plan(&languages, c.model.as_deref())?.into_iter().map(|(_, f)| f));
    for f in &files {
        if c.find(f).is_none() {
            let e = catalog().into_iter().find(|e| e.name == f);
            fetch(&e.ok_or_else(|| format!("no model {}", c.download_dir().join(f).display()))?, &c.download_dir())?;
        }
    }
    config::write_languages(&languages)?;
    list(&Config::load()?, false)
}

pub fn missing(languages: &[&str], file: &str, dir: &Path) -> String {
    format!("no model {}; `tinyasr-dictate languages add {}` downloads it", dir.join(file).display(), languages.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(languages: &[&str], prefer: Option<&str>) -> String {
        let l: Vec<String> = languages.iter().map(|s| s.to_string()).collect();
        plan(&l, prefer).unwrap().into_iter().map(|(_, f)| f).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_catalog_is_whole() {
        let all = catalog();
        assert!(all.len() > 30 && all.iter().all(|e| e.sha256.len() == 64 && e.bytes > 500_000));
        assert!([VAD, LID, PARAGRAPHS].iter().all(|n| all.iter().any(|e| e.name == *n && e.languages.is_empty())));
        assert_eq!(all.iter().filter(|e| e.name.ends_with(".tzf") == e.languages.is_empty()).count(), 0);
    }

    #[test]
    fn as_few_files_as_possible() {
        assert_eq!(files(&["en", "ru"], None), "en-ru-uk.tzf en-ru-uk.tzf");
        assert_eq!(files(&["en", "es"], None), "en-es-it-pt.tzf en-es-it-pt.tzf");
        assert_eq!(files(&["en", "es"], Some("en-ru-uk.tzf")), "en-es-it-pt.tzf en-es-it-pt.tzf");
        assert_eq!(files(&["en", "ru", "de"], None), "en-ru-uk.tzf en-ru-uk.tzf fr-de.tzf");
        assert_eq!(files(&["en"], Some("en-fa.tzf")), "en-fa.tzf");
        assert_eq!(files(&["fa"], None), "fa.tzf");
        assert_eq!(files(&["xx"], Some("mine.tzf")), "mine.tzf");
        assert!(plan(&["xx".into()], None).is_err());
    }

    #[test]
    fn codes_and_their_variants() {
        assert_eq!(known("DE").unwrap(), "de");
        assert_eq!(known("uz_cyrl").unwrap(), "uz-Cyrl");
        assert_eq!(known("zh").unwrap(), "zh");
        assert!(known("xx").is_err() && known("e").is_err() && known("").is_err());
        assert_eq!((files(&["zh"], None), files(&["no"], None)), ("zh.tzf".into(), "nl-sv-no-da-is-af.tzf".into()));
    }
}
