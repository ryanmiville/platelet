use crate::{
    char_classifier::CharClassifier,
    text_primitives::{
        char_at_offset, line_end_offset, line_start_offset, next_char_offset, previous_char_offset,
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Object {
    Word,
    Delimited { open: char, close: char },
    Quote { quote: char },
    Paragraph,
    Sentence,
}

pub(crate) fn object_from_key(key: &str) -> Option<Object> {
    match key {
        "w" => Some(Object::Word),
        "(" | ")" | "b" => Some(Object::Delimited {
            open: '(',
            close: ')',
        }),
        "[" | "]" => Some(Object::Delimited {
            open: '[',
            close: ']',
        }),
        "{" | "}" | "B" => Some(Object::Delimited {
            open: '{',
            close: '}',
        }),
        "<" | ">" => Some(Object::Delimited {
            open: '<',
            close: '>',
        }),
        "\"" => Some(Object::Quote { quote: '"' }),
        "'" => Some(Object::Quote { quote: '\'' }),
        "`" => Some(Object::Quote { quote: '`' }),
        "p" => Some(Object::Paragraph),
        "s" => Some(Object::Sentence),
        _ => None,
    }
}

pub(crate) fn object_range(
    text: &str,
    cursor: usize,
    object: Object,
    around: bool,
    count: usize,
) -> Option<(usize, usize)> {
    match object {
        Object::Word => word_object_range(text, cursor, around, count),
        Object::Delimited { open, close } => {
            delimiter_object_range(text, cursor, around, count, open, close)
        }
        Object::Quote { quote } => quote_object_range(text, cursor, around, count, quote),
        Object::Paragraph => paragraph_object_range(text, cursor, around, count),
        Object::Sentence => sentence_object_range(text, cursor, around, count),
    }
}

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
    let clamped = cursor.min(text.len().saturating_sub(1));

    if let Some(current) = char_at_offset(text, clamped)
        && current.is_whitespace()
        && !around
    {
        let mut ws_start = clamped;
        while let Some(previous) = previous_char_offset(text, ws_start) {
            let Some(character) = char_at_offset(text, previous) else {
                break;
            };
            if !character.is_whitespace() || character == '\n' {
                break;
            }
            ws_start = previous;
        }

        let mut ws_end = clamped;
        while let Some(next) = next_char_offset(text, ws_end) {
            if next >= text.len() {
                ws_end = text.len();
                break;
            }
            let Some(character) = char_at_offset(text, next) else {
                break;
            };
            if !character.is_whitespace() || character == '\n' {
                ws_end = next;
                break;
            }
            ws_end = next;
        }

        let end = if ws_end >= text.len() {
            text.len()
        } else {
            ws_end
        };
        return Some((ws_start, end.max(ws_start)));
    }

    if let Some(current) = char_at_offset(text, clamped)
        && current.is_whitespace()
        && around
    {
        let mut start = clamped;
        while let Some(previous) = previous_char_offset(text, start) {
            let Some(character) = char_at_offset(text, previous) else {
                break;
            };
            if !character.is_whitespace() || character == '\n' {
                break;
            }
            start = previous;
        }

        let mut word_start = clamped;
        while let Some(character) = char_at_offset(text, word_start) {
            if !character.is_whitespace() || character == '\n' {
                break;
            }
            let Some(next) = next_char_offset(text, word_start) else {
                return Some((start, text.len().max(start)));
            };
            word_start = next;
        }

        let mut end = word_start;
        let mut remaining_words = count.max(1);
        while remaining_words > 0 {
            let Some(word_char) = char_at_offset(text, end) else {
                break;
            };
            let word_kind = classifier.kind(word_char);
            let mut word_end = end;
            while let Some(next) = next_char_offset(text, word_end) {
                if next >= text.len() {
                    word_end = text.len();
                    break;
                }
                let Some(character) = char_at_offset(text, next) else {
                    break;
                };
                if classifier.kind(character) != word_kind {
                    break;
                }
                word_end = next;
            }
            end = if word_end >= text.len() {
                text.len()
            } else {
                next_char_offset(text, word_end).unwrap_or(text.len())
            };
            remaining_words = remaining_words.saturating_sub(1);
            if remaining_words == 0 {
                break;
            }

            while let Some(character) = char_at_offset(text, end) {
                if !character.is_whitespace() || character == '\n' {
                    break;
                }
                let Some(next) = next_char_offset(text, end) else {
                    end = text.len();
                    break;
                };
                end = next;
            }
            if end >= text.len() {
                break;
            }
        }

        return Some((start, end.max(start)));
    }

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

pub(crate) fn delimiter_object_range(
    text: &str,
    cursor: usize,
    around: bool,
    count: usize,
    open_delimiter: char,
    close_delimiter: char,
) -> Option<(usize, usize)> {
    let depth = count.max(1);
    let clamped = cursor.min(text.len().saturating_sub(1));
    let (open, close) = if depth == 1 {
        surrounding_markers_pair(text, clamped, true, open_delimiter, close_delimiter)
            .or_else(|| find_next_pair_from(text, clamped, open_delimiter, close_delimiter))?
    } else {
        find_enclosing_pair_with_count(text, clamped, open_delimiter, close_delimiter, depth)?
    };
    surrounding_markers_range(text, open, close, around, true, open_delimiter, close_delimiter)
}

fn find_next_pair_from(
    text: &str,
    cursor: usize,
    open: char,
    close: char,
) -> Option<(usize, usize)> {
    if text.is_empty() {
        return None;
    }

    let mut scan = cursor.min(text.len().saturating_sub(1));
    loop {
        if char_at_offset(text, scan) == Some(open)
            && let Some(match_close) = find_matching_close(text, scan, open, close)
        {
            return Some((scan, match_close));
        }

        let Some(next) = next_char_offset(text, scan) else {
            break;
        };
        if next >= text.len() {
            break;
        }
        scan = next;
    }

    None
}

pub(crate) fn quote_object_range(
    text: &str,
    cursor: usize,
    around: bool,
    count: usize,
    quote: char,
) -> Option<(usize, usize)> {
    if text.is_empty() {
        return None;
    }

    let clamped = cursor.min(text.len().saturating_sub(1));
    let (mut open, mut close) = surrounding_markers_pair(text, clamped, false, quote, quote)
        .or_else(|| find_quote_pair(text, clamped, quote))?;
    for _ in 1..count.max(1) {
        open = find_quote_left_strict(text, open, quote)?;
        close = find_quote_right_strict(text, close, quote)?;
    }
    surrounding_markers_range(text, open, close, around, false, quote, quote)
}

pub(crate) fn paragraph_object_range(
    text: &str,
    cursor: usize,
    around: bool,
    count: usize,
) -> Option<(usize, usize)> {
    if text.is_empty() {
        return None;
    }

    let clamped = cursor.min(text.len().saturating_sub(1));
    let mut paragraph_start = start_of_paragraph_offset(text, clamped);
    let mut paragraph_end = end_of_paragraph_offset(text, clamped);

    if !around {
        return Some((paragraph_start, paragraph_end.max(paragraph_start)));
    }

    let point_line_start = line_start_offset(text, clamped);
    let point_line_end = line_end_offset(text, point_line_start);
    if paragraph_end == text.len() && is_blank_line(text, point_line_start, point_line_end) {
        return None;
    }

    let unit_count = count.max(1);
    let mut run_start = paragraph_start;
    for _ in 0..unit_count {
        let run_end = end_of_paragraph_offset(text, run_start);
        let run_line_end = line_end_offset(text, run_start);
        let run_is_blank = is_blank_line(text, run_start, run_line_end);

        paragraph_end = run_end;

        if !run_is_blank && paragraph_end < text.len() {
            let following_blank_end = end_of_paragraph_offset(text, paragraph_end);
            let following_line_end = line_end_offset(text, paragraph_end);
            if is_blank_line(text, paragraph_end, following_line_end) {
                paragraph_end = following_blank_end;
            }
        }

        if paragraph_end >= text.len() {
            break;
        }
        run_start = paragraph_end;
    }

    if paragraph_end == text.len() {
        let current_line_is_blank = is_blank_line(text, point_line_start, point_line_end);
        if !current_line_is_blank
            && let Some(previous_paragraph_last_line_start) = previous_line_start(text, paragraph_start)
        {
            paragraph_start = start_of_paragraph_offset(text, previous_paragraph_last_line_start);
        }
    }

    Some((paragraph_start, paragraph_end.max(paragraph_start)))
}

pub(crate) fn sentence_object_range(
    text: &str,
    cursor: usize,
    around: bool,
    count: usize,
) -> Option<(usize, usize)> {
    if text.is_empty() {
        return None;
    }

    let clamped = cursor.min(text.len().saturating_sub(1));

    if !around
        && count == 1
        && let Some((space_start, space_end)) = sentence_gap_range(text, clamped)
    {
        return Some((space_start, space_end));
    }

    let start = sentence_start(text, clamped);
    let mut end = sentence_end(text, clamped)?;

    if around {
        for _ in 1..count.max(1) {
            let Some(next_start) = next_sentence_start(text, end) else {
                break;
            };
            let Some(next_end) = sentence_end(text, next_start) else {
                break;
            };
            end = next_end;
        }
    } else {
        let mut remaining_units = count.max(1).saturating_sub(1);
        while remaining_units > 0 {
            let whitespace_end = next_sentence_start(text, end).unwrap_or(text.len());
            if whitespace_end > end {
                end = whitespace_end;
                remaining_units = remaining_units.saturating_sub(1);
                if remaining_units == 0 {
                    break;
                }
            }

            let Some(next_end) = sentence_end(text, end) else {
                break;
            };
            end = next_end;
            remaining_units = remaining_units.saturating_sub(1);
        }
    }

    if start >= end {
        return None;
    }

    if !around {
        return Some((start, end));
    }

    let mut around_start = start;
    let mut around_end = end;

    let right_whitespace = char_at_offset(text, around_end)
        .is_some_and(|character| character.is_whitespace() && character != '\n');
    if right_whitespace {
        while let Some(character) = char_at_offset(text, around_end) {
            if !character.is_whitespace() || character == '\n' {
                break;
            }
            let Some(next) = next_char_offset(text, around_end) else {
                around_end = text.len();
                break;
            };
            around_end = next;
        }
    } else {
        while let Some(previous) = previous_char_offset(text, around_start) {
            let Some(character) = char_at_offset(text, previous) else {
                break;
            };
            if !character.is_whitespace() || character == '\n' {
                break;
            }
            around_start = previous;
        }
    }

    Some((around_start, around_end.max(around_start)))
}

fn sentence_gap_range(text: &str, cursor: usize) -> Option<(usize, usize)> {
    if !char_at_offset(text, cursor)
        .is_some_and(|character| character.is_whitespace() && character != '\n')
    {
        return None;
    }

    let mut start = cursor;
    while let Some(previous) = previous_char_offset(text, start) {
        let Some(character) = char_at_offset(text, previous) else {
            break;
        };
        if !character.is_whitespace() || character == '\n' {
            break;
        }
        start = previous;
    }

    let mut end = cursor;
    while let Some(character) = char_at_offset(text, end) {
        if !character.is_whitespace() || character == '\n' {
            break;
        }
        let Some(next) = next_char_offset(text, end) else {
            end = text.len();
            break;
        };
        end = next;
    }

    let previous_non_whitespace = previous_non_whitespace_offset(text, start)?;
    if !char_at_offset(text, previous_non_whitespace).is_some_and(is_sentence_delimiter) {
        return None;
    }

    if next_non_whitespace_offset(text, start).is_none() {
        return None;
    }

    Some((start, end.max(start)))
}

fn previous_non_whitespace_offset(text: &str, from: usize) -> Option<usize> {
    let mut cursor = from;
    while let Some(previous) = previous_char_offset(text, cursor) {
        let character = char_at_offset(text, previous)?;
        if !character.is_whitespace() {
            return Some(previous);
        }
        cursor = previous;
    }
    None
}

fn next_non_whitespace_offset(text: &str, from: usize) -> Option<usize> {
    let mut cursor = from;
    while let Some(character) = char_at_offset(text, cursor) {
        if !character.is_whitespace() {
            return Some(cursor);
        }
        let next = next_char_offset(text, cursor)?;
        cursor = next;
    }
    None
}

fn sentence_start(text: &str, from: usize) -> usize {
    let mut start = None;
    let mut previous_end = from;
    let mut scan = Some(from);

    while let Some(offset) = scan {
        if is_sentence_end_at_offset(text, offset) {
            break;
        }
        if let Some(character) = char_at_offset(text, offset)
            && is_possible_sentence_start(character)
        {
            start = Some(offset);
        }
        previous_end = offset;
        scan = previous_char_offset(text, offset);
    }

    start.unwrap_or(previous_end)
}

fn next_sentence_start(text: &str, from: usize) -> Option<usize> {
    let mut cursor = from;
    while let Some(character) = char_at_offset(text, cursor) {
        if !character.is_whitespace() {
            return Some(cursor);
        }
        let next = next_char_offset(text, cursor)?;
        cursor = next;
    }
    None
}

fn sentence_end(text: &str, from: usize) -> Option<usize> {
    let mut cursor = from;
    loop {
        let character = char_at_offset(text, cursor)?;
        let end_candidate = if character == '\n' {
            cursor
        } else {
            next_char_offset(text, cursor).unwrap_or(text.len())
        };

        if is_sentence_end_at_offset(text, end_candidate) {
            return Some(end_candidate);
        }

        if end_candidate >= text.len() {
            return Some(text.len());
        }

        let Some(next) = next_char_offset(text, cursor) else {
            return Some(text.len());
        };
        if next >= text.len() {
            return Some(text.len());
        }
        cursor = next;
    }
}

fn is_possible_sentence_start(character: char) -> bool {
    !character.is_whitespace() && character != '.'
}

fn is_sentence_end_at_offset(text: &str, offset: usize) -> bool {
    if let Some(character) = char_at_offset(text, offset) {
        if character == '\n'
            && next_char_offset(text, offset)
                .and_then(|next| char_at_offset(text, next))
                .is_some_and(|next| next == '\n')
        {
            return true;
        }

        if !matches!(character, ' ' | '\t' | '\n') {
            return false;
        }
    }

    let mut scan = offset;
    while let Some(previous) = previous_char_offset(text, scan) {
        let Some(character) = char_at_offset(text, previous) else {
            break;
        };
        if matches!(character, '.' | '!' | '?') {
            return true;
        }
        if !matches!(character, ')' | ']' | '"' | '\'') {
            return false;
        }
        scan = previous;
    }

    false
}

fn is_sentence_delimiter(character: char) -> bool {
    matches!(character, '.' | '!' | '?')
}

fn is_blank_line(text: &str, line_start: usize, line_end: usize) -> bool {
    text[line_start..line_end].chars().all(|character| character.is_whitespace())
}

fn start_of_paragraph_offset(text: &str, offset: usize) -> usize {
    let mut line_start = line_start_offset(text, offset.min(text.len().saturating_sub(1)));
    let line_end = line_end_offset(text, line_start);
    let is_current_line_blank = is_blank_line(text, line_start, line_end);

    while let Some(previous_start) = previous_line_start(text, line_start) {
        let previous_end = line_end_offset(text, previous_start);
        if is_blank_line(text, previous_start, previous_end) != is_current_line_blank {
            break;
        }
        line_start = previous_start;
    }

    line_start
}

fn end_of_paragraph_offset(text: &str, offset: usize) -> usize {
    let line_start = line_start_offset(text, offset.min(text.len().saturating_sub(1)));
    let mut line_end = line_end_offset(text, line_start);
    let is_current_line_blank = is_blank_line(text, line_start, line_end);

    while let Some(next_start) = next_line_start(text, line_end) {
        let next_end = line_end_offset(text, next_start);
        if is_blank_line(text, next_start, next_end) != is_current_line_blank {
            break;
        }
        line_end = next_end;
    }

    line_linewise_end(text, line_end)
}

fn line_linewise_end(text: &str, line_end: usize) -> usize {
    if line_end < text.len() {
        line_end + 1
    } else {
        line_end
    }
}

fn previous_line_start(text: &str, current_line_start: usize) -> Option<usize> {
    let previous_line_end = previous_char_offset(text, current_line_start)?;
    Some(line_start_offset(text, previous_line_end))
}

fn next_line_start(text: &str, current_line_end: usize) -> Option<usize> {
    if current_line_end >= text.len() {
        return None;
    }
    Some(current_line_end + 1)
}

fn find_quote_left(text: &str, start: usize, quote: char) -> Option<usize> {
    let mut cursor = start;
    if char_at_offset(text, cursor) == Some(quote) && !is_escaped_quote(text, cursor) {
        return Some(cursor);
    }

    while let Some(previous) = previous_char_offset(text, cursor) {
        if char_at_offset(text, previous) == Some('\n') {
            break;
        }
        if char_at_offset(text, previous) == Some(quote) && !is_escaped_quote(text, previous) {
            return Some(previous);
        }
        cursor = previous;
    }

    None
}

fn find_quote_left_strict(text: &str, start: usize, quote: char) -> Option<usize> {
    let mut cursor = start;
    while let Some(previous) = previous_char_offset(text, cursor) {
        if char_at_offset(text, previous) == Some('\n') {
            break;
        }
        if char_at_offset(text, previous) == Some(quote) && !is_escaped_quote(text, previous) {
            return Some(previous);
        }
        cursor = previous;
    }
    None
}

fn find_quote_right(text: &str, start: usize, quote: char) -> Option<usize> {
    let mut cursor = start;
    if char_at_offset(text, cursor) == Some(quote) && !is_escaped_quote(text, cursor) {
        return Some(cursor);
    }

    while let Some(next) = next_char_offset(text, cursor) {
        if next >= text.len() {
            break;
        }
        if char_at_offset(text, next) == Some('\n') {
            break;
        }
        if char_at_offset(text, next) == Some(quote) && !is_escaped_quote(text, next) {
            return Some(next);
        }
        cursor = next;
    }

    None
}

fn find_quote_right_strict(text: &str, start: usize, quote: char) -> Option<usize> {
    let mut cursor = start;
    while let Some(next) = next_char_offset(text, cursor) {
        if next >= text.len() {
            break;
        }
        if char_at_offset(text, next) == Some('\n') {
            break;
        }
        if char_at_offset(text, next) == Some(quote) && !is_escaped_quote(text, next) {
            return Some(next);
        }
        cursor = next;
    }
    None
}

fn find_quote_pair(text: &str, cursor: usize, quote: char) -> Option<(usize, usize)> {
    if char_at_offset(text, cursor) == Some(quote) && !is_escaped_quote(text, cursor) {
        if let Some(right) = find_quote_right_strict(text, cursor, quote) {
            return Some((cursor, right));
        }
        if let Some(left) = find_quote_left_strict(text, cursor, quote) {
            return Some((left, cursor));
        }
        return None;
    }

    let open = find_quote_left(text, cursor, quote)?;
    let close = find_quote_right(text, cursor, quote)?;
    Some((open, close))
}

fn surrounding_markers_pair(
    text: &str,
    cursor: usize,
    search_across_lines: bool,
    open_marker: char,
    close_marker: char,
) -> Option<(usize, usize)> {
    if text.is_empty() {
        return None;
    }

    if open_marker == close_marker {
        return find_quote_pair(text, cursor, open_marker);
    }

    let mut matched_closes = 0usize;
    let mut opening = None;

    let mut scan = cursor;
    loop {
        let character = char_at_offset(text, scan)?;
        if character == '\n' && !search_across_lines {
            break;
        }
        if character == open_marker {
            if matched_closes == 0 {
                opening = Some(scan);
                break;
            }
            matched_closes = matched_closes.saturating_sub(1);
        } else if character == close_marker {
            matched_closes = matched_closes.saturating_add(1);
        }
        let Some(previous) = previous_char_offset(text, scan) else {
            break;
        };
        scan = previous;
    }

    if opening.is_none() {
        let mut before = cursor;
        let mut before_ch = previous_char_offset(text, before).and_then(|offset| char_at_offset(text, offset));
        loop {
            let Some(character) = char_at_offset(text, before) else {
                break;
            };
            if before_ch != Some('\\') {
                if character == open_marker {
                    opening = Some(before);
                    break;
                }
                if character == close_marker {
                    break;
                }
            }
            let Some(next) = next_char_offset(text, before) else {
                break;
            };
            if next >= text.len() {
                break;
            }
            before_ch = Some(character);
            before = next;
        }
    }

    let opening = opening?;
    let mut matched_opens = 0usize;
    let mut closing = None;
    let mut before_ch = char_at_offset(text, opening);
    let mut scan = next_char_offset(text, opening).unwrap_or(text.len());
    while scan < text.len() {
        let character = char_at_offset(text, scan)?;
        if character == '\n' && !search_across_lines {
            break;
        }
        if before_ch != Some('\\') {
            if character == close_marker {
                if matched_opens == 0 {
                    closing = Some(scan);
                    break;
                }
                matched_opens = matched_opens.saturating_sub(1);
            } else if character == open_marker {
                matched_opens = matched_opens.saturating_add(1);
            }
        }
        before_ch = Some(character);
        let Some(next) = next_char_offset(text, scan) else {
            break;
        };
        scan = next;
    }

    Some((opening, closing?))
}

fn surrounding_markers_range(
    text: &str,
    mut opening: usize,
    mut closing: usize,
    around: bool,
    search_across_lines: bool,
    open_marker: char,
    close_marker: char,
) -> Option<(usize, usize)> {
    if around && !search_across_lines {
        let mut found_right = false;
        let mut scan = next_char_offset(text, closing).unwrap_or(text.len());
        while scan < text.len() {
            let character = char_at_offset(text, scan)?;
            if character.is_whitespace() && character != '\n' {
                found_right = true;
                closing = scan;
                let Some(next) = next_char_offset(text, scan) else {
                    break;
                };
                scan = next;
            } else {
                break;
            }
        }

        if !found_right {
            let mut scan = opening;
            while let Some(previous) = previous_char_offset(text, scan) {
                let character = char_at_offset(text, previous)?;
                if character.is_whitespace() && character != '\n' {
                    opening = previous;
                    scan = previous;
                } else {
                    break;
                }
            }
        }
    }

    let mut result = if around {
        (
            opening,
            next_char_offset(text, closing).unwrap_or(text.len()),
        )
    } else {
        (
            next_char_offset(text, opening).unwrap_or(opening),
            closing,
        )
    };

    if !around && open_marker != close_marker && has_newline(text, result.0, result.1) {
        if let Some(first_non_ws) = first_non_whitespace_offset_in_range(text, result.0, result.1) {
            let mut start = first_non_ws;
            while let Some(previous) = previous_char_offset(text, start) {
                if previous < result.0 {
                    break;
                }
                let Some(character) = char_at_offset(text, previous) else {
                    break;
                };
                if !character.is_whitespace() || character == '\n' {
                    break;
                }
                start = previous;
            }
            result.0 = start;
        }

        if let Some(last_non_ws_end) = last_non_whitespace_end_offset_in_range(text, result.0, result.1) {
            let mut end = last_non_ws_end;
            while end < result.1 {
                let Some(character) = char_at_offset(text, end) else {
                    break;
                };
                if !character.is_whitespace() {
                    break;
                }
                let Some(next) = next_char_offset(text, end) else {
                    break;
                };
                end = next;
            }
            result.1 = end;
        }
    }

    if result.0 >= result.1 {
        return None;
    }
    Some((result.0, result.1))
}

fn has_newline(text: &str, start: usize, end: usize) -> bool {
    if start >= end || end > text.len() {
        return false;
    }
    text[start..end].chars().any(|character| character == '\n')
}

fn first_non_whitespace_offset_in_range(text: &str, start: usize, end: usize) -> Option<usize> {
    let mut cursor = start;
    while cursor < end {
        let character = char_at_offset(text, cursor)?;
        if !character.is_whitespace() {
            return Some(cursor);
        }
        cursor = next_char_offset(text, cursor).unwrap_or(end);
    }
    None
}

fn last_non_whitespace_end_offset_in_range(text: &str, start: usize, end: usize) -> Option<usize> {
    if start >= end {
        return None;
    }
    let mut cursor = previous_char_offset(text, end).unwrap_or(start);
    loop {
        let character = char_at_offset(text, cursor)?;
        if !character.is_whitespace() {
            return Some(next_char_offset(text, cursor).unwrap_or(text.len()));
        }
        let Some(previous) = previous_char_offset(text, cursor) else {
            break;
        };
        if previous < start {
            break;
        }
        cursor = previous;
    }
    None
}

fn is_escaped_quote(text: &str, offset: usize) -> bool {
    let mut backslash_count = 0usize;
    let mut cursor = offset;

    while let Some(previous) = previous_char_offset(text, cursor) {
        if char_at_offset(text, previous) != Some('\\') {
            break;
        }
        backslash_count += 1;
        cursor = previous;
    }

    backslash_count % 2 == 1
}

fn find_enclosing_pair(text: &str, cursor: usize, open: char, close: char) -> Option<(usize, usize)> {
    if text.is_empty() {
        return None;
    }

    let mut scan = cursor.min(text.len().saturating_sub(1));
    let mut balance = 0usize;

    loop {
        let character = char_at_offset(text, scan)?;
        if character == close {
            balance = balance.saturating_add(1);
        } else if character == open {
            if balance == 0 {
                let match_close = find_matching_close(text, scan, open, close)?;
                if cursor <= match_close {
                    return Some((scan, match_close));
                }
            } else {
                balance = balance.saturating_sub(1);
            }
        }

        let Some(previous) = previous_char_offset(text, scan) else {
            break;
        };
        scan = previous;
    }

    None
}

fn find_enclosing_pair_with_count(
    text: &str,
    cursor: usize,
    open: char,
    close: char,
    count: usize,
) -> Option<(usize, usize)> {
    let mut pair = find_enclosing_pair(text, cursor, open, close)?;
    for _ in 1..count.max(1) {
        if pair.0 == 0 {
            return None;
        }
        pair = find_enclosing_pair(text, pair.0 - 1, open, close)?;
    }
    Some(pair)
}

fn find_matching_close(text: &str, open_offset: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut scan = open_offset;

    loop {
        let character = char_at_offset(text, scan)?;
        if character == open {
            depth = depth.saturating_add(1);
        } else if character == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(scan);
            }
        }

        let Some(next) = next_char_offset(text, scan) else {
            break;
        };
        if next >= text.len() {
            break;
        }
        scan = next;
    }

    None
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
