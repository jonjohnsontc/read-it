//! Making outside text safe to print.

/// Escapes the characters that could change what a terminal shows.
///
/// Text from outside the program (file names, arguments, configuration values,
/// provider messages) goes through here before it is printed. Besides control
/// characters this covers the invisible ones that reorder text.
///
/// @ref LLP 0000.007#new-rules — rule 1, terminal output
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() || reorders_text(character) {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    escaped
}

/// Like [`escape`], but keeps line breaks, for messages laid out over several lines.
pub fn escape_lines(text: &str) -> String {
    text.split('\n').map(escape).collect::<Vec<_>>().join("\n")
}

fn reorders_text(character: char) -> bool {
    matches!(
        character,
        '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    // @ref LLP 0000.007#new-rules — rule 1: outside text cannot send escape sequences
    #[test]
    fn terminal_sequences_are_escaped() {
        assert_eq!(
            escape("a\u{1b}[2Jb\r\n\u{9b}c"),
            "a\\u{1b}[2Jb\\r\\n\\u{9b}c"
        );
    }

    #[test]
    fn text_direction_overrides_are_escaped() {
        assert_eq!(
            escape("a\u{202e}b\u{2066}\u{200f}"),
            "a\\u{202e}b\\u{2066}\\u{200f}"
        );
    }

    #[test]
    fn ordinary_text_is_unchanged() {
        assert_eq!(escape("Ünïcode 論文 \\ 'q'.pdf"), "Ünïcode 論文 \\ 'q'.pdf");
    }

    #[test]
    fn line_breaks_can_be_kept() {
        assert_eq!(escape_lines("one\n\ttwo\u{7}\n"), "one\n\\ttwo\\u{7}\n");
    }
}
