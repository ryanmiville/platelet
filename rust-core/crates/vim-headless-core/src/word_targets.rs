use crate::char_classifier::CharClassifier;
use crate::text_primitives::{char_at_offset, next_char_offset};

pub(crate) fn next_word_start_target(text: &str, cursor: usize, count: usize) -> usize {
    let classifier = CharClassifier::new().ignore_punctuation(false);
    let mut target = cursor;

    for _ in 0..count {
        if target >= text.len() {
            break;
        }

        let Some(character) = char_at_offset(text, target) else {
            break;
        };

        if character.is_whitespace() {
            while let Some(current_character) = char_at_offset(text, target) {
                if !current_character.is_whitespace() {
                    break;
                }
                let Some(next_offset) = next_char_offset(text, target) else {
                    target = text.len();
                    break;
                };
                target = next_offset;
            }
            continue;
        }

        let class = classifier.kind(character);
        let mut moved_to_next = false;
        while let Some(next_offset) = next_char_offset(text, target) {
            if next_offset >= text.len() {
                break;
            }
            let Some(next_character) = char_at_offset(text, next_offset) else {
                break;
            };
            if classifier.kind(next_character) != class {
                target = next_offset;
                moved_to_next = true;
                break;
            }
            target = next_offset;
        }

        if !moved_to_next {
            break;
        }

        while let Some(current_character) = char_at_offset(text, target) {
            if !current_character.is_whitespace() {
                break;
            }
            let Some(next_offset) = next_char_offset(text, target) else {
                target = text.len();
                break;
            };
            target = next_offset;
        }
    }

    target
}

pub(crate) fn change_word_target(text: &str, cursor: usize, count: usize) -> usize {
    let classifier = CharClassifier::new().ignore_punctuation(false);
    let mut target = cursor;

    for step in 0..count {
        if target >= text.len() {
            break;
        }

        let Some(character) = char_at_offset(text, target) else {
            break;
        };

        let class = classifier.kind(character);
        while let Some(current_character) = char_at_offset(text, target) {
            if classifier.kind(current_character) != class {
                break;
            }
            let Some(next_offset) = next_char_offset(text, target) else {
                target = text.len();
                break;
            };
            target = next_offset;
        }

        if step + 1 < count {
            while let Some(current_character) = char_at_offset(text, target) {
                if !current_character.is_whitespace() {
                    break;
                }
                let Some(next_offset) = next_char_offset(text, target) else {
                    target = text.len();
                    break;
                };
                target = next_offset;
            }
        }
    }

    target
}

pub(crate) fn clamp_word_delete_end_to_line(text: &str, start: usize, end: usize) -> usize {
    if start >= end || end > text.len() {
        return end;
    }

    if let Some(newline_offset) = text[start..end].find('\n') {
        return start + newline_offset;
    }

    end
}
