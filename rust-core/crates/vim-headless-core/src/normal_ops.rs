use crate::{
    text_primitives::{
        line_end_for_count, line_end_offset, line_span_for_count, line_start_offset,
        next_char_offset,
    },
    word_targets::{change_word_target, clamp_word_delete_end_to_line, next_word_start_target},
    EditOperation, Engine, Mode,
};

impl Engine {
    pub(crate) fn delete_chars_under_cursor(&mut self, count: usize) -> Vec<EditOperation> {
        if self.text.is_empty() || self.cursor >= self.text.len() {
            return vec![EditOperation::Noop];
        }

        let mut end = self.cursor;
        for _ in 0..count {
            let Some(next_offset) = next_char_offset(&self.text, end) else {
                end = self.text.len();
                break;
            };
            end = next_offset;
        }

        if end == self.cursor {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[self.cursor..end].to_string();
        self.text.replace_range(self.cursor..end, "");
        self.register = removed_text;
        self.register_is_linewise = false;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete {
                start: self.cursor,
                end,
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn delete_words_from_cursor(&mut self, count: usize) -> Vec<EditOperation> {
        let motion_end = next_word_start_target(&self.text, self.cursor, count.max(1));
        let end = clamp_word_delete_end_to_line(&self.text, self.cursor, motion_end);
        if self.cursor >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[self.cursor..end].to_string();
        self.text.replace_range(self.cursor..end, "");
        self.register = removed_text;
        self.register_is_linewise = false;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete {
                start: self.cursor,
                end,
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn delete_to_line_end(&mut self, count: usize) -> Vec<EditOperation> {
        if self.text.is_empty() {
            return vec![EditOperation::Noop];
        }

        let end = line_end_for_count(&self.text, self.cursor, count.max(1));
        if self.cursor >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[self.cursor..end].to_string();
        self.text.replace_range(self.cursor..end, "");
        self.register = removed_text;
        self.register_is_linewise = false;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete {
                start: self.cursor,
                end,
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn change_current_lines(&mut self, count: usize) -> Vec<EditOperation> {
        self.change_current_lines_internal(count, true)
    }

    pub(crate) fn change_current_lines_internal(
        &mut self,
        count: usize,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        if self.text.is_empty() {
            return vec![EditOperation::Noop];
        }

        let (start, end) = line_span_for_count(&self.text, self.cursor, count.max(1));
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();

        let removed_text = self.text[start..end].to_string();
        let preserve_blank_line = removed_text.ends_with('\n') || end < self.text.len();
        self.text.replace_range(start..end, "");
        let mut operations = vec![EditOperation::Delete { start, end }];

        if preserve_blank_line {
            self.text.insert(start, '\n');
            operations.push(EditOperation::Insert {
                index: start,
                text: String::from("\n"),
            });
        }

        self.cursor = start;
        self.register = removed_text;
        self.register_is_linewise = true;
        self.mode = Mode::Insert;
        self.visual_anchor = None;
        if record_insert {
            self.start_insert_recording(crate::repeat::InsertRepeatOrigin::ChangeLines { count });
        }
        operations.push(EditOperation::SetMode {
            mode: self.mode.clone(),
        });
        operations.push(EditOperation::SetCursor { index: self.cursor });
        operations
    }

    pub(crate) fn change_words_from_cursor(&mut self, count: usize) -> Vec<EditOperation> {
        self.change_words_from_cursor_internal(count, true)
    }

    pub(crate) fn change_words_from_cursor_internal(
        &mut self,
        count: usize,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        let motion_end = change_word_target(&self.text, self.cursor, count.max(1));
        let end = clamp_word_delete_end_to_line(&self.text, self.cursor, motion_end);
        if self.cursor >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[self.cursor..end].to_string();
        self.text.replace_range(self.cursor..end, "");
        self.register = removed_text;
        self.register_is_linewise = false;
        self.clamp_cursor_for_mode();

        let mut operations = vec![
            EditOperation::Delete {
                start: self.cursor,
                end,
            },
            EditOperation::SetCursor { index: self.cursor },
        ];

        self.mode = Mode::Insert;
        self.visual_anchor = None;
        if record_insert {
            self.start_insert_recording(crate::repeat::InsertRepeatOrigin::ChangeWords { count });
        }
        operations.push(EditOperation::SetMode {
            mode: self.mode.clone(),
        });
        operations
    }

    pub(crate) fn change_to_line_end(&mut self, count: usize) -> Vec<EditOperation> {
        self.change_to_line_end_internal(count, true)
    }

    pub(crate) fn change_to_line_end_internal(
        &mut self,
        count: usize,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        if self.text.is_empty() {
            return vec![EditOperation::Noop];
        }

        let end = line_end_for_count(&self.text, self.cursor, count.max(1));
        if self.cursor >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[self.cursor..end].to_string();
        self.text.replace_range(self.cursor..end, "");
        self.register = removed_text;
        self.register_is_linewise = false;

        let mut operations = vec![EditOperation::Delete {
            start: self.cursor,
            end,
        }];

        self.mode = Mode::Insert;
        self.visual_anchor = None;
        if record_insert {
            self.start_insert_recording(crate::repeat::InsertRepeatOrigin::ChangeToLineEnd {
                count,
            });
        }
        operations.push(EditOperation::SetMode {
            mode: self.mode.clone(),
        });
        operations.push(EditOperation::SetCursor { index: self.cursor });
        operations
    }

    pub(crate) fn delete_current_lines(&mut self, count: usize) -> Vec<EditOperation> {
        if self.text.is_empty() {
            return vec![EditOperation::Noop];
        }

        let (start, end) = line_span_for_count(&self.text, self.cursor, count.max(1));
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();

        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.cursor = start.min(self.text.len());
        self.register = removed_text;
        self.register_is_linewise = true;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn yank_current_lines(&mut self, count: usize) -> Vec<EditOperation> {
        if self.text.is_empty() {
            return vec![EditOperation::Noop];
        }

        let (start, end) = line_span_for_count(&self.text, self.cursor, count.max(1));
        self.register = self.text[start..end].to_string();
        self.register_is_linewise = true;
        vec![EditOperation::Noop]
    }

    pub(crate) fn paste_after(&mut self) -> Vec<EditOperation> {
        if self.register.is_empty() {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();

        let insertion_point = if self.register_is_linewise {
            let line_end = line_end_offset(&self.text, self.cursor);
            if line_end < self.text.len() {
                line_end + 1
            } else {
                self.text.len()
            }
        } else {
            next_char_offset(&self.text, self.cursor).unwrap_or(self.text.len())
        };

        let inserted_text = self.register.clone();
        self.text.insert_str(insertion_point, &inserted_text);
        self.cursor = insertion_point.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Insert {
                index: insertion_point,
                text: inserted_text,
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn paste_before(&mut self) -> Vec<EditOperation> {
        if self.register.is_empty() {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();

        let insertion_point = if self.register_is_linewise {
            line_start_offset(&self.text, self.cursor)
        } else {
            self.cursor
        };

        let inserted_text = self.register.clone();
        self.text.insert_str(insertion_point, &inserted_text);
        self.cursor = insertion_point.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Insert {
                index: insertion_point,
                text: inserted_text,
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }
}
