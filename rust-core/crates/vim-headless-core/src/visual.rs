use crate::{
    repeat::RepeatableChange,
    text_primitives::{
        line_count_in_linewise_range, line_end_offset, line_start_offset, next_char_offset,
    },
    EditOperation, Engine, Mode,
};

impl Engine {
    pub(crate) fn enter_visual_mode(&mut self, linewise: bool) {
        self.mode = if linewise {
            Mode::VisualLine
        } else {
            Mode::VisualChar
        };
        if self.visual_anchor.is_none() {
            self.visual_anchor = Some(self.cursor);
        }
    }

    pub(crate) fn active_visual_range(&self) -> Option<(usize, usize)> {
        let anchor = self.visual_anchor?;
        if self.text.is_empty() {
            return Some((0, 0));
        }

        match self.mode {
            Mode::VisualChar => {
                let start = anchor.min(self.cursor);
                let end_base = anchor.max(self.cursor);
                let end = next_char_offset(&self.text, end_base).unwrap_or(self.text.len());
                Some((start, end.max(start)))
            }
            Mode::VisualLine => {
                let start_line = line_start_offset(&self.text, anchor.min(self.cursor));
                let end_line = line_end_offset(&self.text, anchor.max(self.cursor));
                let end = if end_line < self.text.len() {
                    end_line + 1
                } else {
                    end_line
                };
                Some((start_line, end))
            }
            _ => None,
        }
    }

    pub(crate) fn delete_visual_selection(&mut self) -> Vec<EditOperation> {
        let Some((start, end)) = self.active_visual_range() else {
            return vec![EditOperation::Noop];
        };
        let was_linewise = self.mode == Mode::VisualLine;
        if start >= end {
            self.mode = Mode::Normal;
            self.visual_anchor = None;
            return vec![EditOperation::SetMode {
                mode: self.mode.clone(),
            }];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, was_linewise);

        if was_linewise {
            self.set_last_change(RepeatableChange::DeleteLines {
                count: line_count_in_linewise_range(&self.read_unnamed_register().text),
            });
        } else {
            self.set_last_change(RepeatableChange::DeleteChars {
                count: self.read_unnamed_register().text.chars().count().max(1),
            });
        }

        self.cursor = start.min(self.text.len());
        self.mode = Mode::Normal;
        self.visual_anchor = None;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn change_visual_selection(&mut self) -> Vec<EditOperation> {
        let mut operations = self.delete_visual_selection();
        if operations.len() == 1 {
            return operations;
        }

        self.mode = Mode::Insert;
        operations.push(EditOperation::SetMode {
            mode: self.mode.clone(),
        });
        operations
    }

    pub(crate) fn yank_visual_selection(&mut self) -> Vec<EditOperation> {
        let Some((start, end)) = self.active_visual_range() else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.write_yank_register(
            self.text[start..end].to_string(),
            self.mode == Mode::VisualLine,
        );
        self.cursor = start.min(self.text.len());
        self.mode = Mode::Normal;
        self.visual_anchor = None;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn paste_over_visual_selection(&mut self) -> Vec<EditOperation> {
        let register = self.read_register_for_paste();
        if register.text.is_empty() {
            return vec![EditOperation::Noop];
        }

        let Some((start, end)) = self.active_visual_range() else {
            return vec![EditOperation::Noop];
        };
        if start > end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        self.text.replace_range(start..end, "");

        let inserted_text = register.text;
        self.text.insert_str(start, &inserted_text);
        self.cursor = start.min(self.text.len());
        self.mode = Mode::Normal;
        self.visual_anchor = None;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete { start, end },
            EditOperation::Insert {
                index: start,
                text: inserted_text,
            },
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }
}
