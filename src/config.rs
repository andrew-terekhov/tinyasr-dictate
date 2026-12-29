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
    /// Where the unpacked models are. None: the first of `MODELS` that has them.
    pub models: Option<PathBuf>,
    /// The recognizer's file name in `models`.
    pub model: String,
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
            model: "en-ru-uk.tzf".into(),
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

    pub fn models_dir(&self) -> PathBuf {
        let all = MODELS.map(|m| expand(Path::new(m)));
        let found = all.iter().find(|d| d.join(&self.model).is_file());
        self.models.clone().unwrap_or_else(|| found.unwrap_or(&all[0]).clone())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_changes() {
        let c = Config::parse("").unwrap();
        assert_eq!((c.languages.join(","), c.max_seconds, c.paragraphs), ("en,ru".into(), 300, false));
        assert!(c.by_sentence() && !Config::parse("live = false").unwrap().by_sentence());
        assert!(!Config::parse("paragraphs = true").unwrap().by_sentence());
        assert!(c.models.is_none() && c.models_dir().is_absolute());
        let mine = Config::parse("models = \"~/m\"").unwrap().models_dir();
        assert!(mine.is_absolute() && mine.ends_with("m") && !mine.starts_with("~"));
        let c = Config::parse("languages = [\"ru\", \"uk\"]\nparagraphs = true\nmodels = \"/m\"").unwrap();
        assert_eq!((c.languages.join(","), c.paragraphs, c.models_dir()), ("ru,uk".into(), true, "/m".into()));
    }

    #[test]
    fn mistakes_are_reported() {
        for bad in ["langauges = [\"ru\"]", "languages = []", "max_seconds = 0", "paragraphs = 1", "notifications = \"some\"", "x"] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn shipped_file_is_the_defaults() {
        assert_eq!(Config::parse(include_str!("../data/config.toml")), Config::parse(""));
    }
}
