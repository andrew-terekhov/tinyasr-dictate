//! ~/.config/tinyasr-dictate/config.toml. Every key has a default; without the file all of them apply.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The user's own models (`dist/install.sh`), then those of the package.
const MODELS: [&str; 2] = ["~/.local/share/tinyasr/models", "/usr/share/tinyasr-dictate/models"];

/// Which notifications there are. States are for those whose keyboard or bar does not show them.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Notifications {
    None,
    Errors,
    All,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Languages to choose from; with one, detection is skipped.
    pub languages: Vec<String>,
    pub max_seconds: u32,
    /// Type sentence by sentence while recording.
    pub live: bool,
    pub paragraphs: bool,
    pub notifications: Notifications,
    /// Where the unpacked models are, instead of `MODELS`.
    pub models: Option<PathBuf>,
    /// The recognizer to prefer, or one of the user's own: a file name in `models`.
    pub model: Option<String>,
    pub type_command: PathBuf,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            languages: vec!["en".into(), "ru".into()],
            max_seconds: 300,
            live: true,
            paragraphs: false,
            notifications: Notifications::Errors,
            models: None,
            model: None,
            type_command: "/usr/libexec/omarchy-wtype".into(),
        }
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}

fn expand(p: &Path) -> PathBuf {
    match p.strip_prefix("~") {
        Ok(rest) => home().join(rest),
        Err(_) => home().join(p), // an absolute path replaces it
    }
}

impl Config {
    /// Paragraphs are found with several sentences of lookahead, so they need the whole text.
    pub fn by_sentence(&self) -> bool {
        self.live && !self.paragraphs
    }

    fn dirs(&self) -> Vec<PathBuf> {
        self.models.clone().map_or_else(|| MODELS.iter().map(|m| expand(Path::new(m))).collect(), |m| vec![m])
    }

    /// Where a model file is, if it is there.
    pub fn find(&self, file: &str) -> Option<PathBuf> {
        self.dirs().into_iter().map(|d| d.join(file)).find(|p| p.is_file())
    }

    /// Where new models go.
    pub fn download_dir(&self) -> PathBuf {
        self.dirs().remove(0)
    }

    pub fn path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
        base.unwrap_or_else(|| home().join(".config")).join("tinyasr-dictate/config.toml")
    }

    pub fn load() -> Result<Config, String> {
        let path = Config::path();
        match std::fs::read_to_string(&path) {
            Ok(text) => Config::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::parse(""),
            Err(e) => Err(e.to_string()),
        }
        .map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        if c.languages.is_empty() {
            return Err("languages: at least one language is needed".into());
        }
        if !(1..=3600).contains(&c.max_seconds) {
            return Err("max_seconds: from 1 to 3600".into());
        }
        c.models = c.models.map(|m| expand(&m));
        c.type_command = expand(&c.type_command);
        Ok(c)
    }
}

/// Changes the languages in the user's file and nothing else in it.
pub fn write_languages(languages: &[String]) -> Result<(), String> {
    // through a link, if the file is one
    let path = std::fs::canonicalize(Config::path()).unwrap_or_else(|_| Config::path());
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    let old = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(failed(e)),
    };
    let new = with_languages(&old, languages)?;
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("/"))).map_err(failed)?;
    let next = path.with_extension("toml.new");
    std::fs::write(&next, new).and_then(|()| std::fs::rename(&next, &path)).map_err(failed)
}

fn with_languages(text: &str, languages: &[String]) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Place {
        languages: Option<toml::Spanned<Vec<String>>>,
    }
    let list = format!("[{}]", languages.iter().map(|l| format!("\"{l}\"")).collect::<Vec<_>>().join(", "));
    let place: Place = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut new = text.to_string();
    match place.languages {
        Some(p) => new.replace_range(p.span(), &list),
        None => new.insert_str(0, &format!("languages = {list}\n")),
    }
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_changes() {
        let c = Config::parse("").unwrap();
        assert_eq!((c.languages.join(","), c.max_seconds, c.paragraphs), ("en,ru".into(), 300, false));
        assert!(c.by_sentence() && !Config::parse("live = false").unwrap().by_sentence());
        assert!(!Config::parse("paragraphs = true").unwrap().by_sentence());
        assert!(c.models.is_none() && c.download_dir().ends_with(".local/share/tinyasr/models"));
        let mine = Config::parse("models = \"~/m\"").unwrap().download_dir();
        assert!(mine.is_absolute() && mine.ends_with("m") && !mine.starts_with("~"));
        let c = Config::parse("languages = [\"ru\", \"uk\"]\nparagraphs = true\nmodels = \"/m\"").unwrap();
        assert_eq!((c.languages.join(","), c.paragraphs, c.download_dir()), ("ru,uk".into(), true, "/m".into()));
    }

    #[test]
    fn mistakes_are_reported() {
        for bad in ["langauges = [\"ru\"]", "languages = []", "max_seconds = 0", "paragraphs = 1", "notifications = \"some\"", "x"] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_the_languages_change() {
        let l = ["ru".to_string(), "de".to_string()];
        let new = |t: &str| with_languages(t, &l).unwrap();
        assert_eq!(new(""), "languages = [\"ru\", \"de\"]\n");
        assert_eq!(new("# mine\nlive = false\n"), "languages = [\"ru\", \"de\"]\n# mine\nlive = false\n");
        assert_eq!(new("live = false # x\nlanguages = [\n \"en\", # y\n] # z\nmax_seconds = 9"), "live = false # x\nlanguages = [\"ru\", \"de\"] # z\nmax_seconds = 9");
        assert!(with_languages("languages = [", &l).is_err());
        assert_eq!(Config::parse(&new(include_str!("../data/config.toml"))).unwrap().languages, l);
    }

    #[test]
    fn shipped_file_is_the_defaults() {
        assert_eq!(Config::parse(include_str!("../data/config.toml")), Config::parse(""));
    }
}
