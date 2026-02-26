use crate::{
    text_primitives::{
        line_column, line_end_offset, line_start_for_line_number, line_start_offset,
        next_char_offset, offset_for_column, previous_char_offset,
    },
    word_targets::{next_word_end_target, next_word_start_target, previous_word_start_target},
    EditOperation, Engine,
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
            self.cursor =
                offset_for_column(&self.text, next_line_start, next_line_end, desired_column);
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
        self.cursor = previous_word_start_target(&self.text, self.cursor, count.max(1));

        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    pub(crate) fn move_word_end(&mut self, count: usize) -> Vec<EditOperation> {
        self.cursor = next_word_end_target(&self.text, self.cursor, count.max(1));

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
