use serde::{Deserialize, Serialize};

use crate::{text_primitives::previous_char_offset, EditOperation, Engine, FindMotion, Mode};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum RepeatableChange {
    DeleteChars {
        count: usize,
    },
    DeleteWords {
        count: usize,
    },
    DeleteWordObject {
        around: bool,
        count: usize,
    },
    DeleteSentenceObject {
        around: bool,
        count: usize,
    },
    DeleteDelimitedObject {
        around: bool,
        count: usize,
        open: char,
        close: char,
    },
    DeleteLines {
        count: usize,
    },
    DeleteToLineEnd {
        count: usize,
    },
    DeleteFindMotion {
        motion: FindMotion,
        target: char,
        operator_count: usize,
        motion_count: usize,
    },
    PasteAfter,
    PasteBefore,
    Insert {
        origin: InsertRepeatOrigin,
        text: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum InsertRepeatOrigin {
    InsertBefore,
    InsertAfter,
    InsertLineEnd,
    OpenLineBelow,
    OpenLineAbove,
    ChangeWords {
        count: usize,
    },
    ChangeWordObject {
        around: bool,
        count: usize,
    },
    ChangeParenObject {
        around: bool,
        count: usize,
    },
    ChangeDelimitedObject {
        around: bool,
        count: usize,
        open: char,
        close: char,
    },
    ChangeQuoteObject {
        around: bool,
        count: usize,
        quote: char,
    },
    ChangeParagraphObject {
        around: bool,
        count: usize,
    },
    ChangeSentenceObject {
        around: bool,
        count: usize,
    },
    ChangeLines {
        count: usize,
    },
    ChangeToLineEnd {
        count: usize,
    },
    ChangeFindMotion {
        motion: FindMotion,
        target: char,
        operator_count: usize,
        motion_count: usize,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct InsertRecording {
    pub(crate) origin: InsertRepeatOrigin,
    pub(crate) text: String,
}

impl Engine {
    pub(crate) fn set_last_change(&mut self, change: RepeatableChange) {
        self.last_change = Some(change);
    }

    pub(crate) fn start_insert_recording(&mut self, origin: InsertRepeatOrigin) {
        self.insert_recording = Some(InsertRecording {
            origin,
            text: String::new(),
        });
    }

    pub(crate) fn insert_record_text(&mut self, text: &str) {
        if let Some(recording) = &mut self.insert_recording {
            recording.text.push_str(text);
        }
    }

    pub(crate) fn finalize_insert_recording(&mut self) {
        let Some(recording) = self.insert_recording.take() else {
            return;
        };

        self.set_last_change(RepeatableChange::Insert {
            origin: recording.origin,
            text: recording.text,
        });
    }

    pub(crate) fn repeat_last_change(&mut self) -> Vec<EditOperation> {
        let Some(change) = self.last_change.clone() else {
            return vec![EditOperation::Noop];
        };

        match change {
            RepeatableChange::DeleteChars { count } => self.delete_chars_under_cursor(count),
            RepeatableChange::DeleteWords { count } => self.delete_words_from_cursor(count),
            RepeatableChange::DeleteWordObject { around, count } => {
                self.delete_word_object(around, count)
            }
            RepeatableChange::DeleteSentenceObject { around, count } => {
                self.delete_sentence_object(around, count)
            }
            RepeatableChange::DeleteDelimitedObject {
                around,
                count,
                open,
                close,
            } => self.delete_delimited_object(around, count, open, close),
            RepeatableChange::DeleteLines { count } => self.delete_current_lines(count),
            RepeatableChange::DeleteToLineEnd { count } => self.delete_to_line_end(count),
            RepeatableChange::DeleteFindMotion {
                motion,
                target,
                operator_count,
                motion_count,
            } => self.delete_with_find_motion(motion, target, operator_count, motion_count),
            RepeatableChange::PasteAfter => self.paste_after(),
            RepeatableChange::PasteBefore => self.paste_before(),
            RepeatableChange::Insert { origin, text } => self.replay_insert_change(origin, text),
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
            InsertRepeatOrigin::ChangeWordObject { around, count } => {
                self.change_word_object_internal(around, count, false)
            }
            InsertRepeatOrigin::ChangeParenObject { around, count } => {
                self.change_paren_object_internal(around, count, false)
            }
            InsertRepeatOrigin::ChangeDelimitedObject {
                around,
                count,
                open,
                close,
            } => self.change_delimited_object_internal(around, count, open, close, false),
            InsertRepeatOrigin::ChangeQuoteObject {
                around,
                count,
                quote,
            } => self.change_quote_object_internal(around, count, quote, false),
            InsertRepeatOrigin::ChangeParagraphObject { around, count } => {
                self.change_paragraph_object_internal(around, count, false)
            }
            InsertRepeatOrigin::ChangeSentenceObject { around, count } => {
                self.change_sentence_object_internal(around, count, false)
            }
            InsertRepeatOrigin::ChangeLines { count } => {
                self.change_current_lines_internal(count, false)
            }
            InsertRepeatOrigin::ChangeToLineEnd { count } => {
                self.change_to_line_end_internal(count, false)
            }
            InsertRepeatOrigin::ChangeFindMotion {
                motion,
                target,
                operator_count,
                motion_count,
            } => self.change_with_find_motion_internal(
                motion,
                target,
                operator_count,
                motion_count,
                false,
            ),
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
}
