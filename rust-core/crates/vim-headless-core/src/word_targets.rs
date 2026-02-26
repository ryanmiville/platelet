use crate::char_classifier::CharClassifier;
use crate::text_primitives::{char_at_offset, next_char_offset, previous_char_offset};

pub(crate) fn next_word_start_target(text: &str, cursor: usize, count: usize) -> usize {
    let classifier = CharClassifier::new().ignore_punctuation(false);
    let mut target = cursor;

    for _ in 0..count {
        if target >= text.len() {
            break;
        }

        let new_target = next_word_start_once(text, target, classifier);
        if new_target == target {
            break;
        }
        target = new_target;
    }

    target
}

fn next_word_start_once(text: &str, start: usize, classifier: CharClassifier) -> usize {
    if start >= text.len() {
        return start;
    }

    let mut crossed_newline = false;
    let mut left_offset = start;
    while let Some(right_offset) = next_char_offset(text, left_offset) {
        if right_offset >= text.len() {
            break;
        }

        let Some(left) = char_at_offset(text, left_offset) else {
            break;
        };
        let Some(right) = char_at_offset(text, right_offset) else {
            break;
        };

        let left_kind = classifier.kind(left);
        let right_kind = classifier.kind(right);
        let at_newline = right == '\n';

        let found = (left_kind != right_kind
            && right_kind != crate::char_classifier::CharKind::Whitespace)
            || (at_newline && crossed_newline)
            || (at_newline && left == '\n');

        crossed_newline |= at_newline;
        if found {
            return right_offset;
        }

        left_offset = right_offset;
    }

    text.len()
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

pub(crate) fn previous_word_start_target(text: &str, cursor: usize, count: usize) -> usize {
    let classifier = CharClassifier::new().ignore_punctuation(false);
    let mut target = cursor.min(text.len());

    for _ in 0..count {
        let mut search_start = target;
        if search_start < text.len()
            && let Some(current) = char_at_offset(text, search_start)
            && let Some(previous_offset) = previous_char_offset(text, search_start)
            && let Some(previous) = char_at_offset(text, previous_offset)
        {
            let current_kind = classifier.kind(current);
            let previous_kind = classifier.kind(previous);
            if (previous_kind != current_kind
                && current_kind != crate::char_classifier::CharKind::Whitespace)
                || previous == '\n'
            {
                search_start = previous_offset;
            }
        }

        let new_target = previous_word_start_once(text, search_start, classifier);
        if new_target == target {
            break;
        }
        target = new_target;
    }

    target
}

pub(crate) fn next_word_end_target(text: &str, cursor: usize, count: usize) -> usize {
    if text.is_empty() {
        return cursor;
    }

    let classifier = CharClassifier::new().ignore_punctuation(false);
    let mut target = cursor.min(text.len().saturating_sub(1));

    for _ in 0..count {
        if let Some(character) = char_at_offset(text, target)
            && !character.is_whitespace()
        {
            if let Some(next_offset) = next_char_offset(text, target)
                && next_offset < text.len()
            {
                if let Some(next_character) = char_at_offset(text, next_offset)
                    && classifier.kind(next_character) != classifier.kind(character)
                {
                    target = next_offset;
                }
            }
        }

        while let Some(character) = char_at_offset(text, target) {
            if !character.is_whitespace() {
                break;
            }
            let Some(next_offset) = next_char_offset(text, target) else {
                break;
            };
            if next_offset >= text.len() {
                break;
            }
            target = next_offset;
        }

        let Some(character) = char_at_offset(text, target) else {
            break;
        };
        let class = classifier.kind(character);

        while let Some(next_offset) = next_char_offset(text, target) {
            if next_offset >= text.len() {
                break;
            }
            let Some(next_character) = char_at_offset(text, next_offset) else {
                break;
            };
            if classifier.kind(next_character) != class {
                break;
            }
            target = next_offset;
        }

    }

    target
}

fn previous_word_start_once(text: &str, start: usize, classifier: CharClassifier) -> usize {
    if start == 0 || text.is_empty() {
        return 0;
    }

    let mut right_offset = if start >= text.len() {
        previous_char_offset(text, text.len()).unwrap_or(0)
    } else {
        start
    };

    while let Some(left_offset) = previous_char_offset(text, right_offset) {
        let Some(left) = char_at_offset(text, left_offset) else {
            break;
        };
        let Some(right) = char_at_offset(text, right_offset) else {
            break;
        };

        let left_kind = classifier.kind(left);
        let right_kind = classifier.kind(right);
        let found = (left_kind != right_kind
            && right_kind != crate::char_classifier::CharKind::Whitespace)
            || left == '\n';
        if found {
            return right_offset;
        }

        right_offset = left_offset;
    }

    0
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
