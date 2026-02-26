use serde::{Deserialize, Serialize};
#[cfg(feature = "ffi")]
use std::ffi::{CStr, CString};
#[cfg(feature = "ffi")]
use std::os::raw::c_char;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Normal,
    Insert,
    VisualChar,
    VisualLine,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InputEvent {
    SetText {
        text: String,
        cursor: usize,
    },
    TextInsert {
        text: String,
    },
    KeyPress {
        key: String,
        shift: bool,
        control: bool,
        option: bool,
        command: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EditOperation {
    Insert { index: usize, text: String },
    Delete { start: usize, end: usize },
    SetCursor { index: usize },
    SetSelection { start: usize, end: usize },
    SetMode { mode: Mode },
    ReplaceAll { text: String, cursor: usize },
    Noop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum PendingOperator {
    Delete,
    Yank,
    Change,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct PendingOperatorState {
    operator: PendingOperator,
    count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum RepeatableChange {
    DeleteChars { count: usize },
    DeleteWords { count: usize },
    DeleteLines { count: usize },
    DeleteToLineEnd { count: usize },
    PasteAfter,
    PasteBefore,
    Insert {
        origin: InsertRepeatOrigin,
        text: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum InsertRepeatOrigin {
    InsertBefore,
    InsertAfter,
    InsertLineEnd,
    OpenLineBelow,
    OpenLineAbove,
    ChangeWords { count: usize },
    ChangeLines { count: usize },
    ChangeToLineEnd { count: usize },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct InsertRecording {
    origin: InsertRepeatOrigin,
    text: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct Snapshot {
    text: String,
    cursor: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Engine {
    pub text: String,
    pub cursor: usize,
    pub mode: Mode,
    pending_operator: Option<PendingOperatorState>,
    pending_count: Option<usize>,
    waiting_for_second_g: bool,
    register: String,
    register_is_linewise: bool,
    visual_anchor: Option<usize>,
    last_change: Option<RepeatableChange>,
    insert_recording: Option<InsertRecording>,
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            mode: Mode::Insert,
            pending_operator: None,
            pending_count: None,
            waiting_for_second_g: false,
            register: String::new(),
            register_is_linewise: false,
            visual_anchor: None,
            last_change: None,
            insert_recording: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }
}

impl Engine {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn mode(&self) -> Mode {
        self.mode.clone()
    }

    pub fn visual_range(&self) -> Option<(usize, usize)> {
        self.active_visual_range()
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        if !self.is_visual_mode() {
            self.visual_anchor = None;
        } else if self.visual_anchor.is_none() {
            self.visual_anchor = Some(self.cursor);
        }
        self.clamp_cursor_for_mode();
        self.reset_pending_state();
    }

    pub fn set_visual_selection(&mut self, start: usize, end: usize, linewise: bool) {
        self.mode = if linewise {
            Mode::VisualLine
        } else {
            Mode::VisualChar
        };
        self.visual_anchor = Some(start.min(self.text.len()));
        self.cursor = end.min(self.text.len());
        self.reset_pending_state();
    }

    pub fn apply(&mut self, event: InputEvent) -> Vec<EditOperation> {
        match event {
            InputEvent::SetText { text, cursor } => self.apply_set_text(text, cursor),
            InputEvent::TextInsert { text } => self.apply_text_insert(text),
            InputEvent::KeyPress {
                key,
                shift,
                control,
                ..
            } => self.apply_key_press(key, shift, control),
        }
    }

    fn apply_set_text(&mut self, text: String, cursor: usize) -> Vec<EditOperation> {
        self.text = text;
        self.cursor = cursor.min(self.text.len());
        self.visual_anchor = None;
        self.clamp_cursor_for_mode();
        self.reset_pending_state();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn apply_text_insert(&mut self, text: String) -> Vec<EditOperation> {
        if self.mode != Mode::Insert {
            return vec![EditOperation::Noop];
        }

        self.insert_record_text(&text);
        self.insert_text(text)
    }

    fn insert_text(&mut self, text: String) -> Vec<EditOperation> {
        if self.mode != Mode::Insert {
            return vec![EditOperation::Noop];
        }

        let safe_cursor = self.cursor.min(self.text.len());
        self.text.insert_str(safe_cursor, &text);
        self.cursor = safe_cursor + text.len();
        self.redo_stack.clear();

        vec![
            EditOperation::Insert {
                index: safe_cursor,
                text,
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    fn apply_key_press(&mut self, key: String, shift: bool, control: bool) -> Vec<EditOperation> {
        if control && self.mode == Mode::Normal && key == "r" {
            return self.redo();
        }

        if self.mode == Mode::Insert {
            return if key == "escape" {
                self.finalize_insert_recording();
                if let Some(previous_offset) = previous_char_offset(&self.text, self.cursor) {
                    self.cursor = previous_offset;
                }
                self.mode = Mode::Normal;
                self.clamp_cursor_for_mode();
                self.reset_pending_state();
                vec![
                    EditOperation::SetMode {
                        mode: self.mode.clone(),
                    },
                    EditOperation::SetCursor { index: self.cursor },
                ]
            } else {
                vec![EditOperation::Noop]
            };
        }

        if key == "escape" {
            self.mode = Mode::Normal;
            self.visual_anchor = None;
            self.clamp_cursor_for_mode();
            self.reset_pending_state();
            return vec![
                EditOperation::SetMode {
                    mode: self.mode.clone(),
                },
                EditOperation::SetCursor { index: self.cursor },
            ];
        }

        if self.is_visual_mode() {
            match key.as_str() {
                "d" => return self.delete_visual_selection(),
                "c" => return self.change_visual_selection(),
                "y" => return self.yank_visual_selection(),
                "p" => return self.paste_over_visual_selection(),
                "v" => {
                    if shift {
                        self.enter_visual_mode(true);
                        let mut operations = vec![EditOperation::SetMode {
                            mode: self.mode.clone(),
                        }];
                        if let Some((start, end)) = self.active_visual_range() {
                            operations.push(EditOperation::SetSelection { start, end });
                        }
                        return operations;
                    }
                    if self.mode == Mode::VisualChar {
                        self.mode = Mode::Normal;
                        self.visual_anchor = None;
                        self.clamp_cursor_for_mode();
                        return vec![
                            EditOperation::SetMode {
                                mode: self.mode.clone(),
                            },
                            EditOperation::SetCursor { index: self.cursor },
                        ];
                    }
                    self.enter_visual_mode(false);
                    let mut operations = vec![EditOperation::SetMode {
                        mode: self.mode.clone(),
                    }];
                    if let Some((start, end)) = self.active_visual_range() {
                        operations.push(EditOperation::SetSelection { start, end });
                    }
                    return operations;
                }
                _ => {}
            }
        }

        if !shift && self.mode == Mode::Normal {
            if let Some(updated_count) = parse_count(self.pending_count, &key) {
                self.pending_count = Some(updated_count);
                return vec![EditOperation::Noop];
            }
        }

        if self.waiting_for_second_g {
            self.waiting_for_second_g = false;
            return if key == "g" {
                let line_number = self.take_count_or_one();
                self.go_to_line(line_number)
            } else {
                self.pending_count = None;
                vec![EditOperation::Noop]
            };
        }

        if let Some(pending_operator) = self.pending_operator.clone() {
            self.pending_operator = None;
            self.pending_count = None;
            let operations = match (pending_operator.operator, key.as_str()) {
                (PendingOperator::Delete, "d") => {
                    self.set_last_change(RepeatableChange::DeleteLines {
                        count: pending_operator.count,
                    });
                    self.delete_current_lines(pending_operator.count)
                }
                (PendingOperator::Delete, "w") => {
                    self.set_last_change(RepeatableChange::DeleteWords {
                        count: pending_operator.count,
                    });
                    self.delete_words_from_cursor(pending_operator.count)
                }
                (PendingOperator::Yank, "y") => self.yank_current_lines(pending_operator.count),
                (PendingOperator::Change, "c") => self.change_current_lines(pending_operator.count),
                (PendingOperator::Change, "w") => {
                    self.change_words_from_cursor(pending_operator.count)
                }
                _ => vec![EditOperation::Noop],
            };
            return operations;
        }

        let mut operations = match key.as_str() {
            "i" if shift => self.enter_insert_at_line_indent(),
            "i" => {
                self.enter_insert_before(true)
            }
            "a" => {
                if shift {
                    let operations = self.enter_insert_at_line_end();
                    self.start_insert_recording(InsertRepeatOrigin::InsertLineEnd);
                    operations
                } else {
                    let operations = self.enter_insert_after_cursor();
                    self.start_insert_recording(InsertRepeatOrigin::InsertAfter);
                    operations
                }
            }
            "o" => {
                if shift {
                    let operations = self.open_line_above();
                    self.start_insert_recording(InsertRepeatOrigin::OpenLineAbove);
                    operations
                } else {
                    let operations = self.open_line_below();
                    self.start_insert_recording(InsertRepeatOrigin::OpenLineBelow);
                    operations
                }
            }
            "h" => {
                let count = self.take_count_or_one();
                self.move_left(count)
            }
            "j" => {
                let count = self.take_count_or_one();
                self.move_down(count)
            }
            "k" => {
                let count = self.take_count_or_one();
                self.move_up(count)
            }
            "l" => {
                let count = self.take_count_or_one();
                self.move_right(count)
            }
            "w" => {
                let count = self.take_count_or_one();
                self.move_word_forward(count)
            }
            "b" => {
                let count = self.take_count_or_one();
                self.move_word_backward(count)
            }
            "e" => {
                let count = self.take_count_or_one();
                self.move_word_end(count)
            }
            "0" => {
                self.pending_count = None;
                self.move_to_line_start()
            }
            "4" if shift => {
                self.pending_count = None;
                self.move_to_line_end()
            }
            "g" if shift => self.go_to_end_or_count(),
            "g" => {
                self.waiting_for_second_g = true;
                vec![EditOperation::Noop]
            }
            "x" => {
                let count = self.take_count_or_one();
                self.set_last_change(RepeatableChange::DeleteChars { count });
                self.delete_chars_under_cursor(count)
            }
            "d" if shift => {
                let count = self.take_count_or_one();
                self.set_last_change(RepeatableChange::DeleteToLineEnd { count });
                self.delete_to_line_end(count)
            }
            "d" => {
                let count = self.take_count_or_one();
                self.pending_operator = Some(PendingOperatorState {
                    operator: PendingOperator::Delete,
                    count,
                });
                vec![EditOperation::Noop]
            }
            "y" => {
                let count = self.take_count_or_one();
                self.pending_operator = Some(PendingOperatorState {
                    operator: PendingOperator::Yank,
                    count,
                });
                vec![EditOperation::Noop]
            }
            "c" if shift => {
                let count = self.take_count_or_one();
                self.change_to_line_end(count)
            }
            "c" => {
                let count = self.take_count_or_one();
                self.pending_operator = Some(PendingOperatorState {
                    operator: PendingOperator::Change,
                    count,
                });
                vec![EditOperation::Noop]
            }
            "p" => {
                if shift {
                    self.set_last_change(RepeatableChange::PasteBefore);
                    self.paste_before()
                } else {
                    self.set_last_change(RepeatableChange::PasteAfter);
                    self.paste_after()
                }
            }
            "." => self.repeat_last_change(),
            "u" => self.undo(),
            "v" => {
                self.enter_visual_mode(shift);
                vec![EditOperation::SetMode {
                    mode: self.mode.clone(),
                }]
            }
            _ => {
                self.pending_count = None;
                vec![EditOperation::Noop]
            }
        };

        if self.is_visual_mode() {
            if let Some((start, end)) = self.active_visual_range() {
                operations.push(EditOperation::SetSelection { start, end });
            }
        }

        operations
    }

    fn reset_pending_state(&mut self) {
        self.pending_operator = None;
        self.pending_count = None;
        self.waiting_for_second_g = false;
    }

    fn set_last_change(&mut self, change: RepeatableChange) {
        self.last_change = Some(change);
    }

    fn start_insert_recording(&mut self, origin: InsertRepeatOrigin) {
        self.insert_recording = Some(InsertRecording {
            origin,
            text: String::new(),
        });
    }

    fn insert_record_text(&mut self, text: &str) {
        if let Some(recording) = &mut self.insert_recording {
            recording.text.push_str(text);
        }
    }

    fn finalize_insert_recording(&mut self) {
        let Some(recording) = self.insert_recording.take() else {
            return;
        };

        self.set_last_change(RepeatableChange::Insert {
            origin: recording.origin,
            text: recording.text,
        });
    }

    fn enter_insert_before(&mut self, record: bool) -> Vec<EditOperation> {
        self.mode = Mode::Insert;
        self.visual_anchor = None;
        self.reset_pending_state();
        if record {
            self.start_insert_recording(InsertRepeatOrigin::InsertBefore);
        }
        vec![EditOperation::SetMode {
            mode: self.mode.clone(),
        }]
    }

    fn repeat_last_change(&mut self) -> Vec<EditOperation> {
        let Some(change) = self.last_change.clone() else {
            return vec![EditOperation::Noop];
        };

        match change {
            RepeatableChange::DeleteChars { count } => self.delete_chars_under_cursor(count),
            RepeatableChange::DeleteWords { count } => self.delete_words_from_cursor(count),
            RepeatableChange::DeleteLines { count } => self.delete_current_lines(count),
            RepeatableChange::DeleteToLineEnd { count } => self.delete_to_line_end(count),
            RepeatableChange::PasteAfter => self.paste_after(),
            RepeatableChange::PasteBefore => self.paste_before(),
            RepeatableChange::Insert { origin, text } => {
                self.replay_insert_change(origin, text)
            }
        }
    }

    fn replay_insert_change(
        &mut self,
        origin: InsertRepeatOrigin,
        text: String,
    ) -> Vec<EditOperation> {
        self.insert_recording = None;

        let mut operations = match origin.clone() {
            InsertRepeatOrigin::InsertBefore => self.enter_insert_before(false),
            InsertRepeatOrigin::InsertAfter => self.enter_insert_after_cursor(),
            InsertRepeatOrigin::InsertLineEnd => self.enter_insert_at_line_end(),
            InsertRepeatOrigin::OpenLineBelow => self.open_line_below(),
            InsertRepeatOrigin::OpenLineAbove => self.open_line_above(),
            InsertRepeatOrigin::ChangeWords { count } => {
                self.change_words_from_cursor_internal(count, false)
            }
            InsertRepeatOrigin::ChangeLines { count } => {
                self.change_current_lines_internal(count, false)
            }
            InsertRepeatOrigin::ChangeToLineEnd { count } => {
                self.change_to_line_end_internal(count, false)
            }
        };

        operations.extend(self.insert_text(text.clone()));

        if let Some(previous_offset) = previous_char_offset(&self.text, self.cursor) {
            self.cursor = previous_offset;
        }
        self.mode = Mode::Normal;
        self.clamp_cursor_for_mode();
        self.reset_pending_state();
        operations.push(EditOperation::SetMode {
            mode: self.mode.clone(),
        });
        operations.push(EditOperation::SetCursor { index: self.cursor });

        self.set_last_change(RepeatableChange::Insert { origin, text });
        operations
    }

    fn take_count_or_one(&mut self) -> usize {
        self.pending_count.take().unwrap_or(1)
    }

    fn is_visual_mode(&self) -> bool {
        matches!(self.mode, Mode::VisualChar | Mode::VisualLine)
    }

    fn enter_visual_mode(&mut self, linewise: bool) {
        self.mode = if linewise {
            Mode::VisualLine
        } else {
            Mode::VisualChar
        };
        if self.visual_anchor.is_none() {
            self.visual_anchor = Some(self.cursor);
        }
    }

    fn active_visual_range(&self) -> Option<(usize, usize)> {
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

    fn delete_visual_selection(&mut self) -> Vec<EditOperation> {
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
        self.register = removed_text;
        self.register_is_linewise = was_linewise;

        if was_linewise {
            self.set_last_change(RepeatableChange::DeleteLines {
                count: line_count_in_linewise_range(&self.register),
            });
        } else {
            self.set_last_change(RepeatableChange::DeleteChars {
                count: self.register.chars().count().max(1),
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

    fn change_visual_selection(&mut self) -> Vec<EditOperation> {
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

    fn yank_visual_selection(&mut self) -> Vec<EditOperation> {
        let Some((start, end)) = self.active_visual_range() else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.register = self.text[start..end].to_string();
        self.register_is_linewise = self.mode == Mode::VisualLine;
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

    fn paste_over_visual_selection(&mut self) -> Vec<EditOperation> {
        if self.register.is_empty() {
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

        let inserted_text = self.register.clone();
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

    fn clamp_cursor_for_mode(&mut self) {
        if self.mode != Mode::Normal {
            self.cursor = self.cursor.min(self.text.len());
            return;
        }

        if self.text.is_empty() {
            self.cursor = 0;
            return;
        }

        let line_start = line_start_offset(&self.text, self.cursor.min(self.text.len()));
        let line_end = line_end_offset(&self.text, self.cursor.min(self.text.len()));
        self.cursor = match last_character_offset_in_line(&self.text, line_start, line_end) {
            Some(last_offset) => self.cursor.min(last_offset),
            None => line_start,
        };
    }

    fn enter_insert_after_cursor(&mut self) -> Vec<EditOperation> {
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

    fn enter_insert_at_line_end(&mut self) -> Vec<EditOperation> {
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

    fn enter_insert_at_line_indent(&mut self) -> Vec<EditOperation> {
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

    fn open_line_below(&mut self) -> Vec<EditOperation> {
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

    fn open_line_above(&mut self) -> Vec<EditOperation> {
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

    fn move_left(&mut self, count: usize) -> Vec<EditOperation> {
        for _ in 0..count {
            if let Some(previous_offset) = previous_char_offset(&self.text, self.cursor) {
                self.cursor = previous_offset;
            }
        }
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn move_right(&mut self, count: usize) -> Vec<EditOperation> {
        for _ in 0..count {
            if let Some(next_offset) = next_char_offset(&self.text, self.cursor) {
                self.cursor = next_offset;
            }
        }
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn move_down(&mut self, count: usize) -> Vec<EditOperation> {
        for _ in 0..count {
            let desired_column = line_column(&self.text, self.cursor);
            let current_line_end = line_end_offset(&self.text, self.cursor);
            if current_line_end >= self.text.len() {
                break;
            }

            let next_line_start = current_line_end + 1;
            let next_line_end = line_end_offset(&self.text, next_line_start);
            self.cursor =
                offset_for_column(&self.text, next_line_start, next_line_end, desired_column);
        }

        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn move_up(&mut self, count: usize) -> Vec<EditOperation> {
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

    fn move_word_forward(&mut self, count: usize) -> Vec<EditOperation> {
        self.cursor = next_word_start_target(&self.text, self.cursor, count.max(1));

        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn move_word_backward(&mut self, count: usize) -> Vec<EditOperation> {
        for _ in 0..count {
            if self.cursor == 0 {
                break;
            }

            let Some(mut cursor) = previous_char_offset(&self.text, self.cursor) else {
                break;
            };

            while let Some(character) = char_at_offset(&self.text, cursor) {
                if is_word_char(character) {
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
                if !is_word_char(character) {
                    break;
                }
                cursor = previous_offset;
            }

            self.cursor = cursor;
        }

        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn move_word_end(&mut self, count: usize) -> Vec<EditOperation> {
        if self.text.is_empty() {
            return vec![EditOperation::SetCursor { index: self.cursor }];
        }

        let mut cursor = self.cursor.min(self.text.len().saturating_sub(1));

        for step in 0..count {
            if let Some(character) = char_at_offset(&self.text, cursor)
                && !character.is_whitespace()
            {
                if let Some(next_offset) = next_char_offset(&self.text, cursor)
                    && next_offset < self.text.len()
                {
                    if let Some(next_character) = char_at_offset(&self.text, next_offset)
                        && word_class(next_character) != word_class(character)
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
            let class = word_class(character);

            while let Some(next_offset) = next_char_offset(&self.text, cursor) {
                if next_offset >= self.text.len() {
                    break;
                }
                let Some(next_character) = char_at_offset(&self.text, next_offset) else {
                    break;
                };
                if word_class(next_character) != class {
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

    fn move_to_line_start(&mut self) -> Vec<EditOperation> {
        self.cursor = line_start_offset(&self.text, self.cursor);
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn move_to_line_end(&mut self) -> Vec<EditOperation> {
        let line_start = line_start_offset(&self.text, self.cursor);
        let line_end = line_end_offset(&self.text, self.cursor);
        self.cursor =
            last_character_offset_in_line(&self.text, line_start, line_end).unwrap_or(line_start);
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn go_to_line(&mut self, line_number: usize) -> Vec<EditOperation> {
        self.cursor = line_start_for_line_number(&self.text, line_number.max(1));
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn go_to_end_or_count(&mut self) -> Vec<EditOperation> {
        let count = self.pending_count.take();
        self.cursor = match count {
            Some(line_number) => line_start_for_line_number(&self.text, line_number.max(1)),
            None => last_line_start(&self.text),
        };
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn delete_chars_under_cursor(&mut self, count: usize) -> Vec<EditOperation> {
        let start = self.cursor;
        let mut end = self.cursor;
        for _ in 0..count.max(1) {
            let Some(next_offset) = next_char_offset(&self.text, end) else {
                break;
            };
            end = next_offset;
        }

        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();

        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.register = removed_text;
        self.register_is_linewise = false;
        self.cursor = start.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    fn delete_words_from_cursor(&mut self, count: usize) -> Vec<EditOperation> {
        let motion_end = word_forward_target(&self.text, self.cursor, count.max(1));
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

    fn delete_to_line_end(&mut self, count: usize) -> Vec<EditOperation> {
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

    fn change_current_lines(&mut self, count: usize) -> Vec<EditOperation> {
        self.change_current_lines_internal(count, true)
    }

    fn change_current_lines_internal(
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
            self.start_insert_recording(InsertRepeatOrigin::ChangeLines { count });
        }
        operations.push(EditOperation::SetMode {
            mode: self.mode.clone(),
        });
        operations.push(EditOperation::SetCursor { index: self.cursor });
        operations
    }

    fn change_words_from_cursor(&mut self, count: usize) -> Vec<EditOperation> {
        self.change_words_from_cursor_internal(count, true)
    }

    fn change_words_from_cursor_internal(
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
            self.start_insert_recording(InsertRepeatOrigin::ChangeWords { count });
        }
        operations.push(EditOperation::SetMode {
            mode: self.mode.clone(),
        });
        operations
    }

    fn change_to_line_end(&mut self, count: usize) -> Vec<EditOperation> {
        self.change_to_line_end_internal(count, true)
    }

    fn change_to_line_end_internal(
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
            self.start_insert_recording(InsertRepeatOrigin::ChangeToLineEnd { count });
        }
        operations.push(EditOperation::SetMode {
            mode: self.mode.clone(),
        });
        operations.push(EditOperation::SetCursor { index: self.cursor });
        operations
    }

    fn delete_current_lines(&mut self, count: usize) -> Vec<EditOperation> {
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

    fn yank_current_lines(&mut self, count: usize) -> Vec<EditOperation> {
        if self.text.is_empty() {
            return vec![EditOperation::Noop];
        }

        let (start, end) = line_span_for_count(&self.text, self.cursor, count.max(1));
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.register = self.text[start..end].to_string();
        self.register_is_linewise = true;
        vec![EditOperation::Noop]
    }

    fn paste_after(&mut self) -> Vec<EditOperation> {
        if self.register.is_empty() {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();

        if self.register_is_linewise {
            return self.paste_linewise_after();
        }

        let insertion_point = next_char_offset(&self.text, self.cursor).unwrap_or(self.text.len());
        self.text.insert_str(insertion_point, &self.register);
        self.cursor = insertion_point;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Insert {
                index: insertion_point,
                text: self.register.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    fn paste_before(&mut self) -> Vec<EditOperation> {
        if self.register.is_empty() {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();

        if self.register_is_linewise {
            let insertion_point = line_start_offset(&self.text, self.cursor);
            self.text.insert_str(insertion_point, &self.register);
            self.cursor = insertion_point;
            self.clamp_cursor_for_mode();
            return vec![
                EditOperation::Insert {
                    index: insertion_point,
                    text: self.register.clone(),
                },
                EditOperation::SetCursor { index: self.cursor },
            ];
        }

        let insertion_point = self.cursor.min(self.text.len());
        self.text.insert_str(insertion_point, &self.register);
        self.cursor = insertion_point;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Insert {
                index: insertion_point,
                text: self.register.clone(),
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    fn paste_linewise_after(&mut self) -> Vec<EditOperation> {
        if self.text.is_empty() {
            self.text = self.register.clone();
            self.cursor = 0;
            return vec![
                EditOperation::Insert {
                    index: 0,
                    text: self.register.clone(),
                },
                EditOperation::SetCursor { index: self.cursor },
            ];
        }

        let line_end = line_end_offset(&self.text, self.cursor);
        let insertion_point = if line_end < self.text.len() {
            line_end + 1
        } else {
            self.text.len()
        };

        let mut inserted_text = self.register.clone();
        if insertion_point == self.text.len() && !self.text.ends_with('\n') {
            inserted_text = format!("\n{inserted_text}");
        }

        self.text.insert_str(insertion_point, &inserted_text);
        self.cursor = insertion_point;
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Insert {
                index: insertion_point,
                text: inserted_text,
            },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    fn undo(&mut self) -> Vec<EditOperation> {
        let Some(snapshot) = self.undo_stack.pop() else {
            return vec![EditOperation::Noop];
        };

        self.redo_stack.push(Snapshot {
            text: self.text.clone(),
            cursor: self.cursor,
        });
        self.text = snapshot.text;
        self.cursor = snapshot.cursor.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![EditOperation::ReplaceAll {
            text: self.text.clone(),
            cursor: self.cursor,
        }]
    }

    fn redo(&mut self) -> Vec<EditOperation> {
        let Some(snapshot) = self.redo_stack.pop() else {
            return vec![EditOperation::Noop];
        };

        self.undo_stack.push(Snapshot {
            text: self.text.clone(),
            cursor: self.cursor,
        });
        self.text = snapshot.text;
        self.cursor = snapshot.cursor.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![EditOperation::ReplaceAll {
            text: self.text.clone(),
            cursor: self.cursor,
        }]
    }

    fn push_undo_snapshot(&mut self) {
        self.undo_stack.push(Snapshot {
            text: self.text.clone(),
            cursor: self.cursor,
        });
        if self.undo_stack.len() > 256 {
            let _ = self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }
}

fn parse_count(existing: Option<usize>, key: &str) -> Option<usize> {
    if key.len() != 1 {
        return None;
    }
    let byte = key.as_bytes()[0];
    if !byte.is_ascii_digit() {
        return None;
    }
    if existing.is_none() && byte == b'0' {
        return None;
    }

    let digit = usize::from(byte - b'0');
    Some(
        existing
            .unwrap_or(0)
            .saturating_mul(10)
            .saturating_add(digit),
    )
}

fn previous_char_offset(text: &str, from_offset: usize) -> Option<usize> {
    if from_offset == 0 {
        return None;
    }
    text.char_indices()
        .take_while(|(offset, _)| *offset < from_offset)
        .map(|(offset, _)| offset)
        .last()
}

fn next_char_offset(text: &str, from_offset: usize) -> Option<usize> {
    if from_offset >= text.len() {
        return None;
    }
    text.char_indices()
        .map(|(offset, _)| offset)
        .find(|offset| *offset > from_offset)
        .or(Some(text.len()))
}

fn char_at_offset(text: &str, offset: usize) -> Option<char> {
    if offset >= text.len() {
        return None;
    }
    text[offset..].chars().next()
}

fn is_word_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum WordClass {
    Whitespace,
    Word,
    Punctuation,
}

fn word_class(character: char) -> WordClass {
    if character.is_whitespace() {
        WordClass::Whitespace
    } else if is_word_char(character) {
        WordClass::Word
    } else {
        WordClass::Punctuation
    }
}

fn line_count_in_linewise_range(text: &str) -> usize {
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

fn line_start_offset(text: &str, from_offset: usize) -> usize {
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

fn line_end_offset(text: &str, from_offset: usize) -> usize {
    let clamped = from_offset.min(text.len());
    let suffix = &text[clamped..];
    match suffix.find('\n') {
        Some(position) => clamped + position,
        None => text.len(),
    }
}

fn line_column(text: &str, from_offset: usize) -> usize {
    let start = line_start_offset(text, from_offset);
    text[start..from_offset.min(text.len())].chars().count()
}

fn offset_for_column(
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

fn last_character_offset_in_line(text: &str, line_start: usize, line_end: usize) -> Option<usize> {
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

fn line_start_for_line_number(text: &str, line_number: usize) -> usize {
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

fn last_line_start(text: &str) -> usize {
    match text.rfind('\n') {
        Some(index) if index + 1 < text.len() => index + 1,
        Some(_) => text.len(),
        None => 0,
    }
}

fn line_span_for_count(text: &str, cursor: usize, count: usize) -> (usize, usize) {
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

fn line_end_for_count(text: &str, cursor: usize, count: usize) -> usize {
    let mut end = line_end_offset(text, cursor);
    for _ in 1..count {
        if end >= text.len() {
            break;
        }
        end = line_end_offset(text, end + 1);
    }
    end
}

fn word_forward_target(text: &str, cursor: usize, count: usize) -> usize {
    next_word_start_target(text, cursor, count)
}

fn next_word_start_target(text: &str, cursor: usize, count: usize) -> usize {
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

        let class = word_class(character);
        let mut moved_to_next = false;
        while let Some(next_offset) = next_char_offset(text, target) {
            if next_offset >= text.len() {
                break;
            }
            let Some(next_character) = char_at_offset(text, next_offset) else {
                break;
            };
            if word_class(next_character) != class {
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

fn change_word_target(text: &str, cursor: usize, count: usize) -> usize {
    let mut target = cursor;

    for step in 0..count {
        if target >= text.len() {
            break;
        }

        let Some(character) = char_at_offset(text, target) else {
            break;
        };

        let class = word_class(character);
        while let Some(current_character) = char_at_offset(text, target) {
            if word_class(current_character) != class {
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

fn clamp_word_delete_end_to_line(text: &str, start: usize, end: usize) -> usize {
    if start >= end || end > text.len() {
        return end;
    }

    if let Some(newline_offset) = text[start..end].find('\n') {
        return start + newline_offset;
    }

    end
}

fn first_non_whitespace_offset(text: &str, line_start: usize, line_end: usize) -> Option<usize> {
    let mut offset = line_start;
    for character in text[line_start..line_end].chars() {
        if !character.is_whitespace() {
            return Some(offset);
        }
        offset += character.len_utf8();
    }
    None
}

fn leading_whitespace_prefix<'a>(text: &'a str, line_start: usize, line_end: usize) -> &'a str {
    let mut end_offset = line_start;
    for character in text[line_start..line_end].chars() {
        if !character.is_whitespace() || character == '\n' {
            break;
        }
        end_offset += character.len_utf8();
    }
    &text[line_start..end_offset]
}

#[cfg(feature = "ffi")]
pub struct EngineHandle {
    engine: Engine,
}

#[cfg(feature = "ffi")]
#[unsafe(no_mangle)]
pub extern "C" fn rymi_engine_new() -> *mut EngineHandle {
    Box::into_raw(Box::new(EngineHandle {
        engine: Engine::default(),
    }))
}

#[cfg(feature = "ffi")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rymi_engine_free(handle: *mut EngineHandle) {
    if handle.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(handle));
    }
}

#[cfg(feature = "ffi")]
#[derive(Serialize)]
struct ErrorMessage<'a> {
    error: &'a str,
}

#[cfg(feature = "ffi")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rymi_engine_apply_json(
    handle: *mut EngineHandle,
    event_json: *const c_char,
) -> *mut c_char {
    if handle.is_null() || event_json.is_null() {
        return to_c_string(&ErrorMessage {
            error: "null pointer",
        });
    }

    let event_json = unsafe { CStr::from_ptr(event_json) };
    let event_json = match event_json.to_str() {
        Ok(value) => value,
        Err(_) => {
            return to_c_string(&ErrorMessage {
                error: "invalid utf-8",
            });
        }
    };

    let event: InputEvent = match serde_json::from_str(event_json) {
        Ok(value) => value,
        Err(_) => {
            return to_c_string(&ErrorMessage {
                error: "invalid json",
            });
        }
    };

    let handle = unsafe { &mut *handle };
    let operations = handle.engine.apply(event);
    to_c_string(&operations)
}

#[cfg(feature = "ffi")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rymi_string_free(value: *mut c_char) {
    if value.is_null() {
        return;
    }
    unsafe {
        drop(CString::from_raw(value));
    }
}

#[cfg(feature = "ffi")]
fn to_c_string<T: Serialize>(value: &T) -> *mut c_char {
    let serialized = match serde_json::to_string(value) {
        Ok(result) => result,
        Err(_) => String::from("{\"error\":\"serialization failure\"}"),
    };

    match CString::new(serialized) {
        Ok(value) => value.into_raw(),
        Err(_) => match CString::new("{\"error\":\"nul byte\"}") {
            Ok(value) => value.into_raw(),
            Err(_) => std::ptr::null_mut(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{EditOperation, Engine, InputEvent, Mode};

    fn key(engine: &mut Engine, value: &str, shift: bool, control: bool) {
        let _ = engine.apply(InputEvent::KeyPress {
            key: value.to_string(),
            shift,
            control,
            option: false,
            command: false,
        });
    }

    fn key_ops(engine: &mut Engine, value: &str, shift: bool, control: bool) -> Vec<EditOperation> {
        engine.apply(InputEvent::KeyPress {
            key: value.to_string(),
            shift,
            control,
            option: false,
            command: false,
        })
    }

    fn text(engine: &mut Engine, value: &str) {
        let _ = engine.apply(InputEvent::TextInsert {
            text: value.to_string(),
        });
    }

    enum Step {
        Key(&'static str, bool, bool),
        Text(&'static str),
    }

    fn run_sequence(engine: &mut Engine, steps: &[Step]) {
        for step in steps {
            match step {
                Step::Key(key_value, shift, control) => key(engine, key_value, *shift, *control),
                Step::Text(text_value) => text(engine, text_value),
            }
        }
    }

    #[test]
    fn set_text_replaces_buffer_and_cursor() {
        let mut engine = Engine::default();
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 1,
        });
        assert_eq!(engine.text, "abc");
        assert_eq!(engine.cursor, 1);
    }

    #[test]
    fn visual_line_transitions_from_normal() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        key(&mut engine, "v", true, false);
        assert_eq!(engine.mode, Mode::VisualLine);
    }

    #[test]
    fn h_and_l_move_cursor() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 1,
        });
        key(&mut engine, "l", false, false);
        key(&mut engine, "h", false, false);
        assert_eq!(engine.cursor, 1);
    }

    #[test]
    fn motions_w_b_e_and_counts_work() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two three"),
            cursor: 0,
        });

        key(&mut engine, "w", false, false);
        assert_eq!(engine.cursor, 4);
        key(&mut engine, "e", false, false);
        assert_eq!(engine.cursor, 6);
        key(&mut engine, "b", false, false);
        assert_eq!(engine.cursor, 4);
        key(&mut engine, "2", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.cursor, 12);
    }

    #[test]
    fn e_treats_punctuation_as_separate_word() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("foo, bar"),
            cursor: 0,
        });

        key(&mut engine, "e", false, false);
        assert_eq!(engine.cursor, 2);
        key(&mut engine, "e", false, false);
        assert_eq!(engine.cursor, 3);
        key(&mut engine, "e", false, false);
        assert_eq!(engine.cursor, 7);
    }

    #[test]
    fn w_treats_punctuation_as_separate_word() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("foo, bar"),
            cursor: 0,
        });

        key(&mut engine, "w", false, false);
        assert_eq!(engine.cursor, 3);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.cursor, 5);
    }

    #[test]
    fn line_navigation_gg_g_and_dollar_zero() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nbbb\ncc"),
            cursor: 0,
        });

        key(&mut engine, "g", true, false);
        assert_eq!(engine.cursor, 6);
        key(&mut engine, "4", true, false);
        assert_eq!(engine.cursor, 7);
        key(&mut engine, "0", false, false);
        assert_eq!(engine.cursor, 6);
        key(&mut engine, "2", false, false);
        key(&mut engine, "g", false, false);
        key(&mut engine, "g", false, false);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn dd_and_yy_p_with_count_work() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\nc\n"),
            cursor: 0,
        });
        key(&mut engine, "2", false, false);
        key(&mut engine, "d", false, false);
        key(&mut engine, "d", false, false);
        assert_eq!(engine.text, "c\n");

        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\n"),
            cursor: 0,
        });
        key(&mut engine, "2", false, false);
        key(&mut engine, "y", false, false);
        key(&mut engine, "y", false, false);
        key(&mut engine, "p", false, false);
        assert_eq!(engine.text, "a\na\nb\nb\n");
    }

    #[test]
    fn undo_redo_roundtrip() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 1,
        });

        key(&mut engine, "x", false, false);
        assert_eq!(engine.text, "ac");
        key(&mut engine, "u", false, false);
        assert_eq!(engine.text, "abc");
        key(&mut engine, "r", false, true);
        assert_eq!(engine.text, "ac");
    }

    #[test]
    fn a_enters_insert_after_cursor() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 1,
        });

        key(&mut engine, "a", false, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn o_and_shift_o_open_lines() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc\n"),
            cursor: 1,
        });

        key(&mut engine, "o", false, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.text, "abc\n\n");

        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc\n"),
            cursor: 1,
        });
        engine.mode = Mode::Normal;
        key(&mut engine, "o", true, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.text, "\nabc\n");
    }

    #[test]
    fn o_and_shift_o_preserve_indentation() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("  abc\nnext\n"),
            cursor: 3,
        });

        key(&mut engine, "o", false, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.text, "  abc\n  \nnext\n");
        assert_eq!(engine.cursor, 8);

        let _ = engine.apply(InputEvent::SetText {
            text: String::from("  abc\nnext\n"),
            cursor: 3,
        });
        engine.mode = Mode::Normal;

        key(&mut engine, "o", true, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.text, "  \n  abc\nnext\n");
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn escape_from_insert_clamps_cursor_in_normal() {
        let mut engine = Engine::default();
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 3,
        });

        key(&mut engine, "escape", false, false);
        assert_eq!(engine.mode, Mode::Normal);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn multibyte_offsets_move_safely() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a🙂b"),
            cursor: 1,
        });

        key(&mut engine, "l", false, false);
        assert_eq!(engine.cursor, 5);
        key(&mut engine, "l", false, false);
        assert_eq!(engine.cursor, 5);
        key(&mut engine, "h", false, false);
        assert_eq!(engine.cursor, 1);
    }

    #[test]
    fn shift_a_enters_insert_at_line_end() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc\nzzz"),
            cursor: 1,
        });

        key(&mut engine, "a", true, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 3);
    }

    #[test]
    fn shift_i_enters_insert_at_line_indent() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("  abc"),
            cursor: 4,
        });

        key(&mut engine, "i", true, false);
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn shift_p_pastes_before_current_line_for_linewise_register() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\n"),
            cursor: 2,
        });

        key(&mut engine, "y", false, false);
        key(&mut engine, "y", false, false);
        key(&mut engine, "p", true, false);
        assert_eq!(engine.text, "a\nb\nb\n");
    }

    #[test]
    fn count_x_deletes_multiple_characters() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abcdef"),
            cursor: 1,
        });

        key(&mut engine, "3", false, false);
        key(&mut engine, "x", false, false);
        assert_eq!(engine.text, "aef");
        assert_eq!(engine.cursor, 1);
    }

    #[test]
    fn g_and_gg_on_trailing_newline_buffer() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\n"),
            cursor: 0,
        });

        key(&mut engine, "g", true, false);
        assert_eq!(engine.cursor, 4);
        key(&mut engine, "g", false, false);
        key(&mut engine, "g", false, false);
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn dw_deletes_word_from_cursor() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two three"),
            cursor: 0,
        });

        key(&mut engine, "d", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.text, "two three");
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn dw_does_not_delete_newline_at_end_of_line() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("foo\nbar"),
            cursor: 0,
        });

        key(&mut engine, "d", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.text, "\nbar");
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn dot_repeats_delete_char() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abcdef"),
            cursor: 0,
        });

        key(&mut engine, "x", false, false);
        key(&mut engine, ".", false, false);

        assert_eq!(engine.text, "cdef");
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn dot_repeats_delete_word() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two three"),
            cursor: 0,
        });

        key(&mut engine, "d", false, false);
        key(&mut engine, "w", false, false);
        key(&mut engine, ".", false, false);

        assert_eq!(engine.text, "three");
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn cw_changes_word_and_enters_insert() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two"),
            cursor: 0,
        });

        key(&mut engine, "c", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.text, " two");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn c2w_changes_two_words_and_enters_insert() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("one two three"),
            cursor: 0,
        });

        key(&mut engine, "2", false, false);
        key(&mut engine, "c", false, false);
        key(&mut engine, "w", false, false);
        assert_eq!(engine.text, " three");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn cw_on_punctuation_preserves_following_space() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("todo: alpha"),
            cursor: 4,
        });

        key(&mut engine, "c", false, false);
        key(&mut engine, "w", false, false);
        text(&mut engine, "beta");
        key(&mut engine, "escape", false, false);

        assert_eq!(engine.text, "todobeta alpha");
        assert_eq!(engine.mode, Mode::Normal);
    }

    #[test]
    fn shift_d_deletes_to_line_end() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc def\nnext"),
            cursor: 4,
        });

        key(&mut engine, "d", true, false);
        assert_eq!(engine.text, "abc \nnext");
        assert_eq!(engine.cursor, 3);
    }

    #[test]
    fn shift_c_changes_to_line_end_and_enters_insert() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc def\nnext"),
            cursor: 4,
        });

        key(&mut engine, "c", true, false);
        assert_eq!(engine.text, "abc \nnext");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 4);
    }

    #[test]
    fn visual_char_d_deletes_selection() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 0,
        });

        key(&mut engine, "v", false, false);
        key(&mut engine, "l", false, false);
        key(&mut engine, "d", false, false);
        assert_eq!(engine.text, "c");
        assert_eq!(engine.mode, Mode::Normal);
    }

    #[test]
    fn visual_line_yank_then_p_pastes_linewise() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb\nc\n"),
            cursor: 2,
        });

        key(&mut engine, "v", true, false);
        key(&mut engine, "j", false, false);
        key(&mut engine, "y", false, false);
        key(&mut engine, "p", false, false);
        assert_eq!(engine.text, "a\nb\nb\nc\nc\n");
    }

    #[test]
    fn visual_p_replaces_selection_with_register() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc def"),
            cursor: 0,
        });

        key(&mut engine, "x", false, false);
        key(&mut engine, "v", false, false);
        key(&mut engine, "l", false, false);
        key(&mut engine, "p", false, false);
        assert_eq!(engine.text, "a def");
        assert_eq!(engine.mode, Mode::Normal);
    }

    #[test]
    fn visual_char_c_changes_selection_and_enters_insert() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abc"),
            cursor: 0,
        });

        key(&mut engine, "v", false, false);
        key(&mut engine, "l", false, false);
        key(&mut engine, "c", false, false);
        assert_eq!(engine.text, "c");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 0);
    }

    #[test]
    fn visual_line_d_handles_eof_without_trailing_newline() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb"),
            cursor: 2,
        });

        key(&mut engine, "v", true, false);
        key(&mut engine, "d", false, false);
        assert_eq!(engine.text, "a\n");
        assert_eq!(engine.mode, Mode::Normal);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn visual_line_c_handles_eof_without_trailing_newline() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("a\nb"),
            cursor: 2,
        });

        key(&mut engine, "v", true, false);
        key(&mut engine, "c", false, false);
        assert_eq!(engine.text, "a\n");
        assert_eq!(engine.mode, Mode::Insert);
        assert_eq!(engine.cursor, 2);
    }

    #[test]
    fn visual_mode_motion_emits_selection_operation() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("abcdef"),
            cursor: 1,
        });

        let operations = key_ops(&mut engine, "v", false, false);
        assert!(operations
            .iter()
            .any(|operation| matches!(operation, EditOperation::SetSelection { .. })));

        let operations = key_ops(&mut engine, "l", false, false);
        assert!(operations
            .iter()
            .any(|operation| matches!(operation, EditOperation::SetSelection { .. })));
    }

    #[test]
    fn golden_quick_capture_change_and_append_workflow() {
        let mut engine = Engine::default();

        run_sequence(
            &mut engine,
            &[
                Step::Text("todo: alpha"),
                Step::Key("escape", false, false),
                Step::Key("0", false, false),
                Step::Key("w", false, false),
                Step::Key("c", false, false),
                Step::Key("w", false, false),
                Step::Text("beta"),
                Step::Key("escape", false, false),
                Step::Key("a", true, false),
                Step::Text("!"),
                Step::Key("escape", false, false),
            ],
        );

        assert_eq!(engine.text, "todobeta alpha!");
        assert_eq!(engine.mode, Mode::Normal);
    }

    #[test]
    fn golden_visual_line_duplicate_workflow() {
        let mut engine = Engine {
            mode: Mode::Normal,
            ..Engine::default()
        };
        let _ = engine.apply(InputEvent::SetText {
            text: String::from("meet\nship\nlearn\n"),
            cursor: 5,
        });

        run_sequence(
            &mut engine,
            &[
                Step::Key("v", true, false),
                Step::Key("j", false, false),
                Step::Key("y", false, false),
                Step::Key("p", false, false),
            ],
        );

        assert_eq!(engine.text, "meet\nship\nship\nlearn\nlearn\n");
        assert_eq!(engine.mode, Mode::Normal);
    }
}
