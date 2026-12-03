use super::{Correction, Planner, limit_duration};
use crate::profiles::InputDevice;
use crate::timeline::Key;
use anyhow::{Result, ensure};
use rand::{RngExt, seq::IndexedRandom};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardLayout {
    #[default]
    Us,
    Abnt2,
    Azerty,
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum TypingLanguage {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "pt-BR")]
    BrazilianPortuguese,
    #[serde(rename = "fr")]
    French,
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MistakeCharacters {
    #[default]
    Any,
    Letters,
    Numbers,
}

impl MistakeCharacters {
    fn allows(self, ch: char) -> bool {
        match self {
            Self::Any => !ch.is_control() && !ch.is_whitespace(),
            Self::Letters => ch.is_alphabetic(),
            Self::Numbers => ch.is_ascii_digit(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct MistakeOptions {
    pub layout: KeyboardLayout,
    pub language: Option<TypingLanguage>,
    pub characters: MistakeCharacters,
}

#[derive(PartialEq, Eq)]
enum TextRun {
    Letters,
    Numbers,
    Single,
}

impl TextRun {
    fn of(ch: char) -> Self {
        if is_latin_letter(ch) {
            Self::Letters
        } else if ch.is_ascii_digit() {
            Self::Numbers
        } else {
            Self::Single
        }
    }
}

fn is_latin_letter(ch: char) -> bool {
    ch.is_ascii_alphabetic() || matches!(ch, 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ' | 'Œ' | 'œ')
}

enum Mistake {
    Key {
        index: usize,
        wrong: char,
        overlap: bool,
    },
    Omit {
        index: usize,
    },
    Word(Vec<char>),
}

impl Planner<'_> {
    pub(super) fn type_text(
        &mut self,
        text: &str,
        mistakes: Option<bool>,
        correction: Option<&Correction>,
        options: MistakeOptions,
    ) -> Result<()> {
        ensure!(
            !text.is_empty() && text.len() <= 4096,
            "Supply 1 to 4096 bytes of text"
        );
        ensure!(
            !text.chars().any(char::is_control),
            "Type text accepts printable Unicode"
        );
        let correction = correction.filter(|_| mistakes != Some(false));
        if let Some(correction) = correction {
            ensure!(
                correction.after_chars <= text.chars().count()
                    && (1..=12).contains(&correction.wrong_ascii.len())
                    && correction.wrong_ascii.bytes().all(|ch| {
                        ch.is_ascii_graphic() && options.characters.allows(char::from(ch))
                    }),
                "Specify the character boundary and 1 to 12 printable ASCII characters allowed by mistake_characters"
            );
            limit_duration(correction.pause_ms, 10_000)?;
        }

        self.profile_delay(
            InputDevice::Keyboard,
            |p| p.reaction,
            (145, 310),
            (15, 5_000),
        );
        if mistakes == Some(true) && correction.is_none() {
            self.type_with_mistakes(text, options);
            return Ok(());
        }
        for (index, ch) in text.chars().map(Some).chain([None]).enumerate() {
            if let Some(correction) = correction.filter(|value| value.after_chars == index) {
                self.type_chars(correction.wrong_ascii.chars());
                self.interval(correction.pause_ms, 220, 510);
                self.erase_characters(correction.wrong_ascii.len());
            }
            if let Some(ch) = ch {
                self.type_char(ch);
            }
        }
        Ok(())
    }

    fn type_with_mistakes(&mut self, text: &str, options: MistakeOptions) {
        let mut chars = text.chars().peekable();
        let mut run = Vec::new();
        while let Some(first) = chars.next() {
            let kind = TextRun::of(first);
            run.push(first);
            if kind != TextRun::Single {
                while let Some(ch) = chars.next_if(|ch| TextRun::of(*ch) == kind) {
                    run.push(ch);
                }
            }
            if let Some(mistake) = self.choose_mistake(&run, kind, options) {
                self.type_mistake(&run, mistake);
            } else {
                self.type_chars(run.iter().copied());
            }
            run.clear();
        }
    }

    fn choose_mistake(
        &mut self,
        run: &[char],
        kind: TextRun,
        options: MistakeOptions,
    ) -> Option<Mistake> {
        let first = run[0];
        if !options.characters.allows(first) || !self.rng.random_ratio(run.len().min(16) as u32, 64)
        {
            return None;
        }
        if kind == TextRun::Letters
            && self.rng.random_ratio(1, 3)
            && let Some(alternative) = options
                .language
                .and_then(|language| language.alternative(run))
        {
            return Some(Mistake::Word(alternative));
        }
        let index = self.rng.random_range(0..run.len());
        if index + 1 < run.len() && self.rng.random_ratio(1, 4) {
            return Some(Mistake::Omit { index });
        }
        let (key, shift) = options.layout.locate(run[index])?;
        let paired = key.glyph(!shift);
        if options.characters.allows(paired) && paired != run[index] && self.rng.random_ratio(1, 3)
        {
            return Some(Mistake::Key {
                index,
                wrong: paired,
                overlap: false,
            });
        }
        let neighbors = options.layout.neighbors(key, shift, options.characters);
        let &wrong = neighbors.choose(&mut self.rng)?;
        Some(Mistake::Key {
            index,
            wrong,
            overlap: self.rng.random_ratio(1, 3),
        })
    }

    fn type_mistake(&mut self, intended: &[char], mistake: Mistake) {
        match mistake {
            Mistake::Key {
                index,
                wrong,
                overlap,
            } => {
                self.type_chars(intended[..index].iter().copied());
                if overlap {
                    self.type_overlapping(intended[index], wrong);
                } else {
                    self.type_char(wrong);
                }
                let end = (index + 1 + self.rng.random_range(0..=2)).min(intended.len());
                self.type_chars(intended[index + 1..end].iter().copied());
                self.delay(140, 380);
                self.erase_characters(end - index);
                let retry = index + usize::from(overlap);
                self.type_chars(intended[retry..].iter().copied());
            }
            Mistake::Omit { index } => {
                self.type_chars(intended[..index].iter().copied());
                let end = (index + 1 + self.rng.random_range(1..=3)).min(intended.len());
                self.type_chars(intended[index + 1..end].iter().copied());
                self.delay(260, 650);
                self.erase_characters(end - index - 1);
                self.type_chars(intended[index..].iter().copied());
            }
            Mistake::Word(alternative) => {
                let prefix = intended
                    .iter()
                    .zip(&alternative)
                    .take_while(|(a, b)| a == b)
                    .count();
                self.type_chars(alternative.iter().copied());
                self.delay(380, 900);
                self.erase_characters(alternative.len() - prefix);
                self.type_chars(intended[prefix..].iter().copied());
            }
        }
    }

    fn erase_characters(&mut self, count: usize) {
        for _ in 0..count {
            self.tap_keys(&[Key::scan(0x0e)], None);
            self.delay(28, 85);
        }
        self.delay(85, 175);
    }

    fn type_chars(&mut self, chars: impl Iterator<Item = char>) {
        for ch in chars {
            self.type_char(ch);
        }
    }

    fn type_char(&mut self, ch: char) {
        let mut units = [0; 2];
        let count = ch.encode_utf16(&mut units).len();
        let keys = units.map(|unit| Key::Unicode { unit });
        self.tap_keys(&keys[..count], None);
        if ch.is_whitespace() || matches!(ch, '.' | ',' | '!' | '?') {
            self.profile_delay(InputDevice::Keyboard, |p| p.word_gap, (75, 185), (5, 2_500));
        } else {
            self.profile_delay(InputDevice::Keyboard, |p| p.gap, (26, 90), (5, 1_200));
        }
    }

    fn type_overlapping(&mut self, intended: char, wrong: char) {
        // Layout keys represent single BMP characters.
        let intended = Key::Unicode {
            unit: intended as u16,
        };
        let wrong = Key::Unicode { unit: wrong as u16 };
        self.key(intended, true);
        self.delay(6, 18);
        self.key(wrong, true);
        self.delay(42, 75);
        self.key(intended, false);
        self.delay(8, 20);
        self.key(wrong, false);
        self.profile_delay(InputDevice::Keyboard, |p| p.gap, (26, 90), (5, 1_200));
    }
}

#[derive(Clone, Copy)]
struct PhysicalKey {
    x: i32,
    y: i32,
    unshifted: char,
    shifted: char,
}

impl PhysicalKey {
    fn glyph(self, shifted: bool) -> char {
        if shifted {
            self.shifted
        } else {
            self.unshifted
        }
    }
}

// Positions use quarter-key units. Null entries stand for dead or unmapped keys.
type KeyRow = (i32, &'static str, &'static str);
const US_ROWS: &[KeyRow] = &[
    (-6, "\x601234567890-=", "~!@#$%^&*()_+"),
    (0, "qwertyuiop[]\\", "QWERTYUIOP{}|"),
    (1, "asdfghjkl;'", "ASDFGHJKL:\""),
    (3, "zxcvbnm,./", "ZXCVBNM<>?"),
];
const ABNT2_ROWS: &[KeyRow] = &[
    (-6, "'1234567890-=", "\"!@#$%\0&*()_+"),
    (0, "qwertyuiop\0[", "QWERTYUIOP\0{"),
    (1, "asdfghjklç\0]", "ASDFGHJKLÇ\0}"),
    (-1, "\\zxcvbnm,.;/", "|ZXCVBNM<>:?"),
];
const AZERTY_ROWS: &[KeyRow] = &[
    (-6, "²&é\"'(-è_çà)=", "\x001234567890°+"),
    (0, "azertyuiop\0$", "AZERTYUIOP\0£"),
    (1, "qsdfghjklmù*", "QSDFGHJKLM%µ"),
    (-1, "<wxcvbn,;:!", ">WXCVBN?./§"),
];

impl KeyboardLayout {
    fn rows(self) -> &'static [KeyRow] {
        match self {
            Self::Us => US_ROWS,
            Self::Abnt2 => ABNT2_ROWS,
            Self::Azerty => AZERTY_ROWS,
        }
    }

    fn keys(self) -> impl Iterator<Item = PhysicalKey> {
        self.rows()
            .iter()
            .enumerate()
            .flat_map(|(row, &(offset, base, shift))| {
                base.chars().zip(shift.chars()).enumerate().map(
                    move |(index, (unshifted, shifted))| PhysicalKey {
                        x: offset + 4 * index as i32,
                        y: 4 * row as i32,
                        unshifted,
                        shifted,
                    },
                )
            })
    }

    fn locate(self, ch: char) -> Option<(PhysicalKey, bool)> {
        self.keys().find_map(|key| {
            if key.unshifted == ch {
                Some((key, false))
            } else if key.shifted == ch {
                Some((key, true))
            } else {
                None
            }
        })
    }

    fn neighbors(
        self,
        target: PhysicalKey,
        shifted: bool,
        characters: MistakeCharacters,
    ) -> Vec<char> {
        self.keys()
            .filter_map(|key| {
                let distance = (key.x - target.x).pow(2) + (key.y - target.y).pow(2);
                let glyph = key.glyph(shifted);
                ((1..=25).contains(&distance)
                    && characters.allows(glyph)
                    && glyph != target.glyph(shifted))
                .then_some(glyph)
            })
            .collect()
    }
}

impl TypingLanguage {
    fn alternative(self, word: &[char]) -> Option<Vec<char>> {
        let pairs: &[(&str, &str)] = match self {
            Self::English => &[
                ("from", "form"),
                ("their", "there"),
                ("quiet", "quite"),
                ("then", "than"),
                ("accept", "except"),
                ("affect", "effect"),
                ("loose", "lose"),
                ("weather", "whether"),
                ("schedule", "calendar"),
                ("confirm", "approve"),
                ("draft", "report"),
            ],
            Self::BrazilianPortuguese => &[
                ("mas", "mais"),
                ("mau", "mal"),
                ("trás", "traz"),
                ("sessão", "seção"),
                ("censo", "senso"),
                ("conserto", "concerto"),
                ("descrição", "discrição"),
                ("agenda", "calendário"),
                ("confirmar", "aprovar"),
            ],
            Self::French => &[
                ("ces", "ses"),
                ("sur", "sûr"),
                ("ou", "où"),
                ("sans", "sang"),
                ("verre", "vert"),
                ("compte", "conte"),
                ("voie", "voix"),
                ("bientôt", "tantôt"),
            ],
        };
        let lowercase: String = word.iter().flat_map(|ch| ch.to_lowercase()).collect();
        let alternative = pairs.iter().find_map(|&(left, right)| {
            if lowercase == left {
                Some(right)
            } else if lowercase == right {
                Some(left)
            } else {
                None
            }
        })?;
        let mut result: Vec<_> = alternative.chars().collect();
        if word.iter().all(|ch| ch.is_uppercase()) {
            return Some(alternative.chars().flat_map(char::to_uppercase).collect());
        }
        if word[0].is_uppercase() {
            result[0] = result[0].to_uppercase().next().expect("uppercase letter");
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_maps_use_adjacent_positions_and_shift_pairs() {
        for layout in [
            KeyboardLayout::Us,
            KeyboardLayout::Abnt2,
            KeyboardLayout::Azerty,
        ] {
            for &(_, unshifted, shifted) in layout.rows() {
                assert_eq!(unshifted.chars().count(), shifted.chars().count());
            }
            let (key, shifted) = layout.locate('+').unwrap();
            assert!(shifted);
            assert_eq!(key.unshifted, '=');
        }
        let (w, _) = KeyboardLayout::Us.locate('W').unwrap();
        let nearby = KeyboardLayout::Us.neighbors(w, true, MistakeCharacters::Letters);
        assert!(nearby.contains(&'Q') && nearby.contains(&'S'));
        assert!(!nearby.contains(&'L'));
        let (l, _) = KeyboardLayout::Abnt2.locate('L').unwrap();
        assert!(
            KeyboardLayout::Abnt2
                .neighbors(l, true, MistakeCharacters::Letters)
                .contains(&'Ç')
        );
        let (q, _) = KeyboardLayout::Azerty.locate('q').unwrap();
        assert!(
            KeyboardLayout::Azerty
                .neighbors(q, false, MistakeCharacters::Letters)
                .contains(&'z')
        );
    }
}
