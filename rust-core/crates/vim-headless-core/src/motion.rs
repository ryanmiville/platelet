use crate::{
    EditOperation, Engine,
    char_classifier::{CharClassifier, CharKind},
    text_primitives::{
        char_at_offset, line_column, line_end_offset, line_start_for_line_number,
        line_start_offset, next_char_offset, offset_for_column, previous_char_offset,
    },
    word_targets::next_word_start_target,
};

impl Engine {
    pub(crate) fn move_left(&mut self, count: usize) -> Vec<EditOperation> {
        for _ in 0..count {
            if let Some(previous_offset) = previous_char_offset(&self.text, self.cursor) {
                self.cursor = previous_offset;
            }
        }
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn move_right(&mut self, count: usize) -> Vec<EditOperation> {
        for _ in 0..count {
            if let Some(next_offset) = next_char_offset(&self.text, self.cursor) {
                self.cursor = next_offset;
            }
        }
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn move_down(&mut self, count: usize) -> Vec<EditOperation> {
        for _ in 0..count {
            let current_line_end = line_end_offset(&self.text, self.cursor);
            if current_line_end >= self.text.len() {
                break;
            }

            let desired_column = line_column(&self.text, self.cursor);
            let next_line_start = current_line_end + 1;
            let next_line_end = line_end_offset(&self.text, next_line_start);
            self.cursor = offset_for_column(&self.text, next_line_start, next_line_end, desired_column);
        }

        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn move_up(&mut self, count: usize) -> Vec<EditOperation> {
        for _ in 0..count {
            let current_line_start = line_start_offset(&self.text, self.cursor);
            if current_line_start == 0 {
                break;
            }

            let desired_column = line_column(&self.text, self.cursor);
            let previous_line_end = current_line_start.saturating_sub(1);
            let previous_line_start = line_start_offset(&self.text, previous_line_end);
            let previous_line_end = line_end_offset(&self.text, previous_line_start);
            self.cursor = offset_for_column(
                &self.text,
                previous_line_start,
                previous_line_end,
                desired_column,
            );
        }

        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn move_word_forward(&mut self, count: usize) -> Vec<EditOperation> {
        self.cursor = next_word_start_target(&self.text, self.cursor, count.max(1));

        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn move_word_backward(&mut self, count: usize) -> Vec<EditOperation> {
        let classifier = CharClassifier::new().ignore_punctuation(false);
        for _ in 0..count {
            if self.cursor == 0 {
                break;
            }

            let Some(mut cursor) = previous_char_offset(&self.text, self.cursor) else {
                break;
            };

            while let Some(character) = char_at_offset(&self.text, cursor) {
                if classifier.kind(character) == CharKind::Word {
                    break;
                }
                let Some(previous_offset) = previous_char_offset(&self.text, cursor) else {
                    cursor = 0;
                    break;
                };
                cursor = previous_offset;
            }

            while let Some(previous_offset) = previous_char_offset(&self.text, cursor) {
                let Some(character) = char_at_offset(&self.text, previous_offset) else {
                    break;
                };
                if classifier.kind(character) != CharKind::Word {
                    break;
                }
                cursor = previous_offset;
            }

            self.cursor = cursor;
        }

        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn move_word_end(&mut self, count: usize) -> Vec<EditOperation> {
        if self.text.is_empty() {
            return vec![EditOperation::SetCursor { index: self.cursor }];
        }

        let classifier = CharClassifier::new().ignore_punctuation(false);
        let mut cursor = self.cursor.min(self.text.len().saturating_sub(1));

        for step in 0..count {
            if let Some(character) = char_at_offset(&self.text, cursor)
                && !character.is_whitespace()
            {
                if let Some(next_offset) = next_char_offset(&self.text, cursor)
                    && next_offset < self.text.len()
                {
                    if let Some(next_character) = char_at_offset(&self.text, next_offset)
                        && classifier.kind(next_character) != classifier.kind(character)
                    {
                        cursor = next_offset;
                    }
                }
            }

            while let Some(character) = char_at_offset(&self.text, cursor) {
                if !character.is_whitespace() {
                    break;
                }
                let Some(next_offset) = next_char_offset(&self.text, cursor) else {
                    break;
                };
                if next_offset >= self.text.len() {
                    break;
                }
                cursor = next_offset;
            }

            let Some(character) = char_at_offset(&self.text, cursor) else {
                break;
            };
            let class = classifier.kind(character);

            while let Some(next_offset) = next_char_offset(&self.text, cursor) {
                if next_offset >= self.text.len() {
                    break;
                }
                let Some(next_character) = char_at_offset(&self.text, next_offset) else {
                    break;
                };
                if classifier.kind(next_character) != class {
                    break;
                }
                cursor = next_offset;
            }

            if step + 1 < count {
                let Some(next_offset) = next_char_offset(&self.text, cursor) else {
                    break;
                };
                if next_offset >= self.text.len() {
                    break;
                }
                cursor = next_offset;
            }
        }

        self.cursor = cursor;

        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn move_to_line_start(&mut self) -> Vec<EditOperation> {
        self.cursor = line_start_offset(&self.text, self.cursor);
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn move_to_line_end(&mut self) -> Vec<EditOperation> {
        let line_end = line_end_offset(&self.text, self.cursor);
        self.cursor = previous_char_offset(&self.text, line_end).unwrap_or(line_end);
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn go_to_line(&mut self, line_number: usize) -> Vec<EditOperation> {
        self.cursor = line_start_for_line_number(&self.text, line_number);
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn go_to_end_or_count(&mut self) -> Vec<EditOperation> {
        if let Some(count) = self.pending_count.take() {
            return self.go_to_line(count);
        }

        self.cursor = crate::text_primitives::last_line_start(&self.text);
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }
}
