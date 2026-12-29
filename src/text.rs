//! From recognized words to the text that is typed.

use tinyasr::Word;

/// Words to text. `join` words get no space before them; tinypar gives line breaks as such words.
pub fn join(words: &[Word]) -> String {
    let mut s = String::new();
    for w in words {
        if !w.join && !s.is_empty() && !s.ends_with('\n') {
            s.push(' ');
        }
        s.push_str(&w.text);
    }
    s
}

/// Whether a space goes before a sentence: not in Chinese and Japanese.
pub fn spaced(sentence: &str) -> bool {
    !sentence.starts_with(|c| matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}'))
}

/// What may be typed: a line break would press Enter, so without `breaks` it becomes a space. Other control
/// characters are never typed.
pub fn clean(text: &str, breaks: bool) -> String {
    let text = text.replace("\r\n", "\n");
    let line = |l: &str| l.replace(|c: char| c.is_control(), " ").split_whitespace().collect::<Vec<_>>().join(" ");
    if !breaks {
        return line(&text);
    }
    text.trim().split('\n').map(line).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, join: bool) -> Word {
        Word { text: text.into(), start: 0.0, end: 0.0, join }
    }

    #[test]
    fn words_and_breaks() {
        let ws = [w("One,", false), w("two.", false), w("\n\n", true), w("Three.", false)];
        assert_eq!(join(&ws), "One, two.\n\nThree.");
        assert_eq!(clean(&join(&ws), false), "One, two. Three.");
        assert_eq!(clean(&join(&ws), true), "One, two.\n\nThree.");
    }

    #[test]
    fn spaces_between_sentences() {
        assert!(spaced("One.") && spaced("\u{416}") && spaced("\u{ac00}")); // Latin, Cyrillic, Korean
        assert!(!spaced("\u{4f60}\u{597d}") && !spaced("\u{3053}") && !spaced("\u{300c}"));
    }

    #[test]
    fn nothing_presses_enter() {
        assert_eq!(clean("\na\r\nb\rc\n\nd\te\u{1b}[A\n", false), "a b c d e [A");
        assert_eq!(clean("\n\n a \rb \n", true), "a b");
        assert_eq!(clean(" \n ", false), "");
    }
}
