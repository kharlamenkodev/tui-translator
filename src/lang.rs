//! Language identification and translation-direction routing.

/// A supported language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    /// English.
    En,
    /// Russian.
    Ru,
}

impl Lang {
    /// Returns the opposite language in the EN ↔ RU pair.
    pub fn other(self) -> Lang {
        match self {
            Lang::En => Lang::Ru,
            Lang::Ru => Lang::En,
        }
    }

    /// Returns the ISO 639-1 code (`"en"` or `"ru"`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
        }
    }
}

/// A directed translation pair (`from` → `to`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Direction {
    /// Source language.
    pub from: Lang,
    /// Target language.
    pub to: Lang,
}

impl Direction {
    /// Swaps source and target languages.
    pub fn flipped(self) -> Direction {
        Direction {
            from: self.to,
            to: self.from,
        }
    }
}

/// Latin input → En, Cyrillic input → Ru (any Cyrillic character wins).
pub fn detect_script(text: &str) -> Lang {
    let has_cyrillic = text.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c));
    if has_cyrillic { Lang::Ru } else { Lang::En }
}

/// Detects the source language from `text` and targets the other language.
pub fn default_direction(text: &str) -> Direction {
    let from = detect_script(text);
    Direction {
        from,
        to: from.other(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cyrillic_as_russian() {
        assert_eq!(detect_script("Hello, Привет"), Lang::Ru);
    }

    #[test]
    fn detects_latin_as_english() {
        assert_eq!(detect_script("Hello, world"), Lang::En);
    }

    #[test]
    fn default_direction_targets_the_other_language() {
        assert_eq!(
            default_direction("Привет"),
            Direction {
                from: Lang::Ru,
                to: Lang::En
            }
        );
    }

    #[test]
    fn flipped_swaps_from_and_to() {
        let dir = Direction {
            from: Lang::En,
            to: Lang::Ru,
        };
        assert_eq!(
            dir.flipped(),
            Direction {
                from: Lang::Ru,
                to: Lang::En
            }
        );
        // Toggling twice returns to the original direction.
        assert_eq!(dir.flipped().flipped(), dir);
    }

    #[test]
    fn codes_map_en_to_english_and_ru_to_russian() {
        assert_eq!((Lang::En.code(), Lang::Ru.code()), ("en", "ru"));
    }
}
