pub(crate) fn previous_char_offset(text: &str, from_offset: usize) -> Option<usize> {
    if from_offset == 0 {
        return None;
    }
    text.char_indices()
        .take_while(|(offset, _)| *offset < from_offset)
        .map(|(offset, _)| offset)
        .last()
}

pub(crate) fn next_char_offset(text: &str, from_offset: usize) -> Option<usize> {
    if from_offset >= text.len() {
        return None;
    }
    text.char_indices()
        .map(|(offset, _)| offset)
        .find(|offset| *offset > from_offset)
        .or(Some(text.len()))
}

pub(crate) fn char_at_offset(text: &str, offset: usize) -> Option<char> {
    if offset >= text.len() {
        return None;
    }
    text[offset..].chars().next()
}

pub(crate) fn line_count_in_linewise_range(text: &str) -> usize {
    if text.is_empty() {
        return 1;
    }

    let newline_count = text.bytes().filter(|byte| *byte == b'\n').count();
    if text.ends_with('\n') {
        newline_count.max(1)
    } else {
        newline_count + 1
    }
}

pub(crate) fn line_start_offset(text: &str, from_offset: usize) -> usize {
    if text.is_empty() {
        return 0;
    }
    let clamped = from_offset.min(text.len());
    let prefix = &text[..clamped];
    match prefix.rfind('\n') {
        Some(position) => position + 1,
        None => 0,
    }
}

pub(crate) fn line_end_offset(text: &str, from_offset: usize) -> usize {
    let clamped = from_offset.min(text.len());
    let suffix = &text[clamped..];
    match suffix.find('\n') {
        Some(position) => clamped + position,
        None => text.len(),
    }
}

pub(crate) fn line_column(text: &str, from_offset: usize) -> usize {
    let start = line_start_offset(text, from_offset);
    text[start..from_offset.min(text.len())].chars().count()
}

pub(crate) fn offset_for_column(
    text: &str,
    line_start: usize,
    line_end: usize,
    desired_column: usize,
) -> usize {
    let mut offset = line_start;
    for (column, character) in text[line_start..line_end].chars().enumerate() {
        if column >= desired_column {
            return offset;
        }
        offset += character.len_utf8();
    }
    line_end
}

pub(crate) fn last_character_offset_in_line(
    text: &str,
    line_start: usize,
    line_end: usize,
) -> Option<usize> {
    if line_start >= line_end {
        return None;
    }
    let mut offset = line_start;
    for character in text[line_start..line_end].chars() {
        if offset + character.len_utf8() >= line_end {
            return Some(offset);
        }
        offset += character.len_utf8();
    }
    Some(line_start)
}

pub(crate) fn line_start_for_line_number(text: &str, line_number: usize) -> usize {
    if line_number <= 1 {
        return 0;
    }

    let mut current = 1;
    for (index, character) in text.char_indices() {
        if character == '\n' {
            current += 1;
            if current == line_number {
                return index + 1;
            }
        }
    }

    last_line_start(text)
}

pub(crate) fn last_line_start(text: &str) -> usize {
    match text.rfind('\n') {
        Some(index) if index + 1 < text.len() => index + 1,
        Some(_) => text.len(),
        None => 0,
    }
}

pub(crate) fn line_span_for_count(text: &str, cursor: usize, count: usize) -> (usize, usize) {
    let start = line_start_offset(text, cursor);
    let mut end = line_end_offset(text, cursor);

    for _ in 1..count {
        if end >= text.len() {
            break;
        }
        end = line_end_offset(text, end + 1);
    }

    let end = if end < text.len() { end + 1 } else { end };
    (start, end)
}

pub(crate) fn line_end_for_count(text: &str, cursor: usize, count: usize) -> usize {
    let mut end = line_end_offset(text, cursor);
    for _ in 1..count {
        if end >= text.len() {
            break;
        }
        end = line_end_offset(text, end + 1);
    }
    end
}

pub(crate) fn first_non_whitespace_offset(
    text: &str,
    line_start: usize,
    line_end: usize,
) -> Option<usize> {
    let mut offset = line_start;
    for character in text[line_start..line_end].chars() {
        if !character.is_whitespace() {
            return Some(offset);
        }
        offset += character.len_utf8();
    }
    None
}

pub(crate) fn leading_whitespace_prefix<'a>(
    text: &'a str,
    line_start: usize,
    line_end: usize,
) -> &'a str {
    let mut end_offset = line_start;
    for character in text[line_start..line_end].chars() {
        if !character.is_whitespace() || character == '\n' {
            break;
        }
        end_offset += character.len_utf8();
    }
    &text[line_start..end_offset]
}
