use crate::{
    char_classifier::CharClassifier,
    text_primitives::{char_at_offset, next_char_offset, previous_char_offset},
};

pub(crate) fn word_object_range(
    text: &str,
    cursor: usize,
    around: bool,
    count: usize,
) -> Option<(usize, usize)> {
    if text.is_empty() {
        return None;
    }

    let classifier = CharClassifier::new().ignore_punctuation(false);
    let mut start = nearest_non_whitespace_offset(text, cursor)?;
    let mut end = start;

    let kind = classifier.kind(char_at_offset(text, start)?);
    while let Some(previous) = previous_char_offset(text, start) {
        let Some(character) = char_at_offset(text, previous) else {
            break;
        };
        if classifier.kind(character) != kind {
            break;
        }
        start = previous;
    }

    while let Some(next) = next_char_offset(text, end) {
        if next >= text.len() {
            break;
        }
        let Some(character) = char_at_offset(text, next) else {
            break;
        };
        if classifier.kind(character) != kind {
            break;
        }
        end = next;
    }
    end = next_char_offset(text, end).unwrap_or(text.len());

    for _ in 1..count.max(1) {
        let mut cursor = end;
        while let Some(character) = char_at_offset(text, cursor) {
            if !character.is_whitespace() {
                break;
            }
            let Some(next) = next_char_offset(text, cursor) else {
                cursor = text.len();
                break;
            };
            cursor = next;
        }
        if cursor >= text.len() {
            break;
        }

        let Some(next_kind_char) = char_at_offset(text, cursor) else {
            break;
        };
        let next_kind = classifier.kind(next_kind_char);
        let mut word_end = cursor;
        while let Some(next) = next_char_offset(text, word_end) {
            if next >= text.len() {
                word_end = text.len();
                break;
            }
            let Some(character) = char_at_offset(text, next) else {
                break;
            };
            if classifier.kind(character) != next_kind {
                break;
            }
            word_end = next;
        }
        end = if word_end >= text.len() {
            text.len()
        } else {
            next_char_offset(text, word_end).unwrap_or(text.len())
        };
    }

    if around {
        let mut expanded_end = end;
        while let Some(character) = char_at_offset(text, expanded_end) {
            if !character.is_whitespace() {
                break;
            }
            let Some(next) = next_char_offset(text, expanded_end) else {
                expanded_end = text.len();
                break;
            };
            expanded_end = next;
        }

        if expanded_end != end {
            end = expanded_end;
        } else {
            while let Some(previous) = previous_char_offset(text, start) {
                let Some(character) = char_at_offset(text, previous) else {
                    break;
                };
                if !character.is_whitespace() {
                    break;
                }
                start = previous;
            }
        }
    }

    Some((start, end.max(start)))
}

fn nearest_non_whitespace_offset(text: &str, cursor: usize) -> Option<usize> {
    let clamped = cursor.min(text.len().saturating_sub(1));
    if let Some(character) = char_at_offset(text, clamped)
        && !character.is_whitespace()
    {
        return Some(clamped);
    }

    let mut right = clamped;
    while let Some(next) = next_char_offset(text, right) {
        if next >= text.len() {
            break;
        }
        if let Some(character) = char_at_offset(text, next)
            && !character.is_whitespace()
        {
            return Some(next);
        }
        right = next;
    }

    let mut left = clamped;
    while let Some(previous) = previous_char_offset(text, left) {
        if let Some(character) = char_at_offset(text, previous)
            && !character.is_whitespace()
        {
            return Some(previous);
        }
        left = previous;
    }

    None
}
