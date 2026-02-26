use crate::{
    text_primitives::{
        first_non_whitespace_offset, last_character_offset_in_line, leading_whitespace_prefix,
        line_end_offset, line_start_offset, next_char_offset,
    },
    EditOperation, Engine, Mode,
};

impl Engine {
    pub(crate) fn enter_insert_after_cursor(&mut self) -> Vec<EditOperation> {
        self.reset_pending_state();
        self.mode = Mode::Insert;
        self.visual_anchor = None;

        if let Some(next_offset) = next_char_offset(&self.text, self.cursor) {
            self.cursor = next_offset;
        }

        vec![
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn enter_insert_at_line_end(&mut self) -> Vec<EditOperation> {
        self.reset_pending_state();
        self.mode = Mode::Insert;
        self.visual_anchor = None;

        let line_start = line_start_offset(&self.text, self.cursor);
        let line_end = line_end_offset(&self.text, self.cursor);
        let insertion_point = match last_character_offset_in_line(&self.text, line_start, line_end)
        {
            Some(last_character_offset) => {
                next_char_offset(&self.text, last_character_offset).unwrap_or(self.text.len())
            }
            None => line_start,
        };

        self.cursor = insertion_point;
        vec![
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn enter_insert_at_line_indent(&mut self) -> Vec<EditOperation> {
        self.reset_pending_state();
        self.mode = Mode::Insert;
        self.visual_anchor = None;

        let line_start = line_start_offset(&self.text, self.cursor);
        let line_end = line_end_offset(&self.text, self.cursor);
        self.cursor =
            first_non_whitespace_offset(&self.text, line_start, line_end).unwrap_or(line_start);

        vec![
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn open_line_below(&mut self) -> Vec<EditOperation> {
        self.push_undo_snapshot();
        self.reset_pending_state();
        self.mode = Mode::Insert;
        self.visual_anchor = None;

        let line_start = line_start_offset(&self.text, self.cursor);
        let line_end = line_end_offset(&self.text, self.cursor);
        let indentation = leading_whitespace_prefix(&self.text, line_start, line_end).to_string();
        let indentation_length = indentation.len();
        let insertion_point = if line_end < self.text.len() {
            line_end + 1
        } else {
            self.text.len()
        };

        let inserted_text = if insertion_point == self.text.len() {
            format!("\n{indentation}")
        } else {
            format!("{indentation}\n")
        };

        self.text.insert_str(insertion_point, &inserted_text);
        self.cursor = if insertion_point == self.text.len() {
            insertion_point + 1 + indentation_length
        } else {
            insertion_point + indentation_length
        };

        vec![
            EditOperation::Insert {
                index: insertion_point,
                text: inserted_text,
            },
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn open_line_above(&mut self) -> Vec<EditOperation> {
        self.push_undo_snapshot();
        self.reset_pending_state();
        self.mode = Mode::Insert;
        self.visual_anchor = None;

        let insertion_point = line_start_offset(&self.text, self.cursor);
        let line_end = line_end_offset(&self.text, self.cursor);
        let indentation =
            leading_whitespace_prefix(&self.text, insertion_point, line_end).to_string();
        let indentation_length = indentation.len();
        let inserted_text = format!("{indentation}\n");

        self.text.insert_str(insertion_point, &inserted_text);
        self.cursor = insertion_point + indentation_length;

        vec![
            EditOperation::Insert {
                index: insertion_point,
                text: inserted_text,
            },
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }
}
