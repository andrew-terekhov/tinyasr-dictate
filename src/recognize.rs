//! tinylid and tinyasr: from samples to text. Everything here runs on the thread that calls it, plus one more of
//! tinyasr's own, both on the fastest cores.

use std::path::{Path, PathBuf};

use tinyasr::{Models, Transcription, lid};

use crate::{config::Config, models, outside::RATE, text};

/// How much more audio before the language is looked at again.
const LOOK: usize = RATE / 2;
/// Silence kept before the first speech.
const SILENCE: usize = 5 * RATE;

pub struct Recognizer {
    models: Option<Models>,        // None only while another file is loaded
    lid: Option<lid::Model>,       // None: one language, nothing to detect
    files: Vec<(String, PathBuf)>, // the languages, each with the model for it
    loaded: PathBuf,
    vad: PathBuf,
    para: Option<Vec<u8>>,
    threads: usize,
}

/// The cores whose capacity is close to the largest; none when the system does not tell.
fn big_cores(capacity: &[u32]) -> Vec<usize> {
    let max = capacity.iter().copied().max().unwrap_or(0);
    (0..capacity.len()).filter(|&i| max > 0 && capacity[i] * 10 >= max * 9).collect()
}

/// Keeps this thread, and those it starts later, on the big cores. Returns how many threads to use.
fn pin() -> usize {
    let capacity: Vec<u32> = (0..libc::CPU_SETSIZE as usize)
        .map_while(|i| std::fs::read_to_string(format!("/sys/devices/system/cpu/cpu{i}/cpu_capacity")).ok())
        .map(|s| s.trim().parse().unwrap_or(0))
        .collect();
    let big = big_cores(&capacity);
    if !big.is_empty() {
        // SAFETY: a plain bit set, filled with core numbers below CPU_SETSIZE.
        unsafe {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            big.iter().for_each(|&i| libc::CPU_SET(i, &mut set));
            libc::sched_setaffinity(0, size_of_val(&set), &set);
        }
    }
    if big.len() == 1 { 1 } else { 2 }
}

impl Recognizer {
    /// Call it on the thread that will recognize. Of several models, that of the first language is loaded now.
    pub fn load(c: &Config, lang: Option<&str>) -> Result<Recognizer, String> {
        let threads = pin();
        let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
        let languages = lang.map_or_else(|| c.languages.clone(), |l| vec![l.to_string()]);
        let codes: Vec<&str> = languages.iter().map(String::as_str).collect();
        let find = |file: &str| c.find(file).ok_or_else(|| models::missing(&codes, file, &c.download_dir()));
        let mut files = Vec::new();
        for (l, file) in models::plan(&languages, c.model.as_deref())? {
            files.push((l, find(&file)?));
        }
        let vad = find(models::VAD)?;
        let para = if c.paragraphs { Some(read(&find(models::PARAGRAPHS)?)?) } else { None };
        let lid = if files.len() > 1 {
            let p = find(models::LID)?;
            let mut m = lid::Model::from_bytes(&read(&p)?).map_err(|e| format!("{}: {e}", p.display()))?;
            m.set_vad(&read(&vad)?)?;
            m.set_threads(threads);
            Some(m)
        } else {
            None
        };
        let mut r = Recognizer { models: None, lid, files, loaded: PathBuf::new(), vad, para, threads };
        r.model(&languages[0])?;
        Ok(r)
    }

    /// The model for `lang`, loaded in place of another if need be.
    fn model(&mut self, lang: &str) -> Result<&Models, String> {
        // tinylid may answer with a variant ("ku-Sorani") of the code asked for ("ku")
        let file = self.files.iter().find(|(l, _)| l == lang).or_else(|| self.files.iter().find(|(l, _)| models::matches(lang, l)));
        let file = file.map(|(_, f)| f.clone()).ok_or_else(|| format!("no model for {lang}"))?;
        if self.models.is_none() || self.loaded != file {
            self.models = None; // its memory first
            let failed = |e: &str| format!("{}: {e}", file.display());
            let mut m = Models::load_file(&file, &self.vad).map_err(failed)?;
            m.set_threads(self.threads);
            m.set_para(self.para.as_deref()).map_err(|e| format!("{}: {e}", models::PARAGRAPHS))?;
            for (l, _) in self.files.iter().filter(|(_, f)| *f == file) {
                Transcription::new(&m, l, 1).map_err(|_| failed(&format!("does not know the language {l}")))?;
            }
            self.loaded = file;
            self.models = Some(m);
        }
        Ok(self.models.as_ref().unwrap())
    }

    /// Which language is spoken; None: no speech.
    fn language(&self, audio: &[f32]) -> Option<String> {
        let Some(lid) = &self.lid else { return Some(self.files[0].0.clone()) };
        let all: Vec<&str> = self.files.iter().map(|(l, _)| l.as_str()).collect();
        lid.detect(audio, &all).map(|(l, _)| l)
    }

    /// Hears everything `next` gives, then gives `out` the whole text once, if there is any. Returns the language.
    pub fn whole(
        &mut self, mut next: impl FnMut() -> Option<Vec<f32>>, mut out: impl FnMut(String),
    ) -> Result<Option<String>, String> {
        let mut audio = Vec::new();
        while let Some(a) = next() {
            audio.extend(a);
        }
        let Some(lang) = self.language(&audio) else { return Ok(None) };
        let mut t = Transcription::new(self.model(&lang)?, &lang, tinyasr::DEFAULT_BEAM)?;
        t.push(&audio);
        t.finish();
        let words: Vec<_> = t.by_ref().flatten().collect();
        drop(t);
        let text = text::clean(&text::join(&words), self.para.is_some());
        if text.is_empty() {
            return Ok(None);
        }
        out(text);
        Ok(Some(lang))
    }

    /// Gives `out` each sentence once it is over, while `next` still gives audio. The language is settled after the
    /// first seconds of speech and stays.
    pub fn live(
        &mut self, mut next: impl FnMut() -> Option<Vec<f32>>, mut out: impl FnMut(String),
    ) -> Result<Option<String>, String> {
        let (mut audio, mut ended, mut looked) = (Vec::new(), false, 0);
        let lang = loop {
            match next() {
                Some(a) => audio.extend(a),
                None => ended = true,
            }
            if !ended && audio.len() < looked + LOOK {
                continue;
            }
            looked = audio.len();
            if ended || self.enough(&mut audio) {
                match self.language(&audio) {
                    Some(l) => break l,
                    None if ended => return Ok(None),
                    None => {}
                }
            }
            looked = looked.min(audio.len());
        };
        self.lid = None; // 30 MB
        let mut t = Transcription::new(self.model(&lang)?, &lang, tinyasr::DEFAULT_BEAM)?;
        let mut any = false;
        t.push(&audio);
        drop(audio);
        loop {
            if ended {
                t.finish();
            }
            while let Some(words) = t.next() {
                let text = text::clean(&text::join(&words), false);
                if !text.is_empty() {
                    any = true;
                    out(text);
                }
            }
            if ended {
                return Ok(any.then_some(lang));
            }
            match next() {
                Some(a) => t.push(&a),
                None => ended = true,
            }
        }
    }

    /// Whether there is enough speech to tell the language: 3 s of it, or 5 s since it began. A long silence before
    /// it is dropped.
    fn enough(&self, audio: &mut Vec<f32>) -> bool {
        let Some(ranges) = self.lid.as_ref().and_then(|l| l.speech_ranges(audio)) else { return true };
        match ranges.first() {
            None => {
                let extra = audio.len().saturating_sub(SILENCE);
                audio.drain(..extra);
                false
            }
            Some(&(start, _)) => ranges.iter().map(|(s, e)| e - s).sum::<usize>() >= 3 * RATE || audio.len() - start >= 5 * RATE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::big_cores;

    #[test]
    fn cores() {
        assert_eq!(big_cores(&[1024, 330, 330, 330, 330, 1024]), [0, 5]);
        assert_eq!(big_cores(&[1024, 1000, 500]), [0, 1]);
        assert!(big_cores(&[]).is_empty() && big_cores(&[0, 0]).is_empty());
    }
}
