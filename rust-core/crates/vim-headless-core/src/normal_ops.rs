use crate::{
    Operator,
    PendingFindOperator,
    RepeatableChange,
    repeat::InsertRepeatOrigin,
    text_objects::word_object_range,
    text_primitives::{
        line_end_for_count, line_end_offset, line_span_for_count, line_start_offset,
        next_char_offset, previous_char_offset,
    },
    word_targets::{change_word_target, clamp_word_delete_end_to_line, next_word_start_target},
    EditOperation, Engine, FindMotion, Mode,
};
use std::num::NonZeroUsize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ObjectScope {
    Inside,
    Around,
}

impl ObjectScope {
    fn from_object_operator(operator: Operator) -> Option<Self> {
        match operator {
            Operator::Object { around: false } => Some(Self::Inside),
            Operator::Object { around: true } => Some(Self::Around),
            _ => None,
        }
    }

    fn around(self) -> bool {
        matches!(self, Self::Around)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ObjectOperator {
    Delete,
    Yank,
    Change,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ObjectOperation {
    pub(crate) operator: ObjectOperator,
    pub(crate) object: crate::text_objects::Object,
    pub(crate) scope: ObjectScope,
    pub(crate) count: NonZeroUsize,
}

#[derive(Default)]
struct NormalOperatorStackPop {
    base_operator: Option<Operator>,
    object_operator: Option<Operator>,
    waiting_operator: Option<Operator>,
}

impl ObjectOperation {
    pub(crate) fn parse(
        base_operator: Operator,
        object_operator: Option<Operator>,
        key: &str,
    ) -> Option<Self> {
        let scope = object_operator.and_then(ObjectScope::from_object_operator)?;
        let object = crate::text_objects::object_from_key(key)?;
        Self::from_pending(base_operator, object, scope)
    }

    pub(crate) fn from_pending(
        base_operator: Operator,
        object: crate::text_objects::Object,
        scope: ObjectScope,
    ) -> Option<Self> {
        let (operator, count) = match base_operator {
            Operator::Delete { count } => (ObjectOperator::Delete, count),
            Operator::Yank { count } => (ObjectOperator::Yank, count),
            Operator::Change { count } => (ObjectOperator::Change, count),
            Operator::Object { .. } => return None,
        };
        let count = NonZeroUsize::new(count)?;
        Some(Self {
            operator,
            object,
            scope,
            count,
        })
    }

    fn around(self) -> bool {
        self.scope.around()
    }

    fn count(self) -> usize {
        self.count.get()
    }
}

impl Engine {
    fn pop_normal_operator_stack(&mut self) -> NormalOperatorStackPop {
        match self.maybe_pop_operator() {
            Some(Operator::Object { around }) => {
                let object_operator = Some(Operator::Object { around });
                match self.maybe_pop_operator() {
                    Some(base_operator @ (Operator::Delete { .. } | Operator::Yank { .. } | Operator::Change { .. })) => {
                        NormalOperatorStackPop {
                            base_operator: Some(base_operator),
                            object_operator,
                            waiting_operator: None,
                        }
                    }
                    Some(waiting_operator) => NormalOperatorStackPop {
                        base_operator: None,
                        object_operator: None,
                        waiting_operator: Some(waiting_operator),
                    },
                    None => NormalOperatorStackPop::default(),
                }
            }
            Some(base_operator @ (Operator::Delete { .. } | Operator::Yank { .. } | Operator::Change { .. })) => {
                NormalOperatorStackPop {
                    base_operator: Some(base_operator),
                    object_operator: None,
                    waiting_operator: None,
                }
            }
            None => NormalOperatorStackPop::default(),
        }
    }

    pub(crate) fn normal_find_operator(&mut self, pending: PendingFindOperator, target: char) -> Vec<EditOperation> {
        match pending.operator {
            Operator::Delete { count: operator_count } => {
                self.delete_with_find_motion(pending.motion, target, operator_count, pending.count)
            }
            Operator::Change { count: operator_count } => self.change_with_find_motion_internal(
                pending.motion,
                target,
                operator_count,
                pending.count,
                true,
            ),
            Operator::Yank { count: operator_count } => {
                self.yank_with_find_motion(pending.motion, target, operator_count, pending.count)
            }
            Operator::Object { .. } => vec![EditOperation::Noop],
        }
    }

    pub(crate) fn delete_with_find_motion(
        &mut self,
        motion: FindMotion,
        target: char,
        operator_count: usize,
        motion_count: usize,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            self.operator_range_for_find_motion(motion, target, operator_count, motion_count)
        else {
            return vec![EditOperation::Noop];
        };
        self.set_last_change(RepeatableChange::DeleteFindMotion {
            motion,
            target,
            operator_count,
            motion_count,
        });
        self.delete_charwise_range(start, end)
    }

    pub(crate) fn change_with_find_motion_internal(
        &mut self,
        motion: FindMotion,
        target: char,
        operator_count: usize,
        motion_count: usize,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            self.operator_range_for_find_motion(motion, target, operator_count, motion_count)
        else {
            return vec![EditOperation::Noop];
        };
        let mut operations = self.delete_charwise_range(start, end);
        self.mode = Mode::Insert;
        self.visual_anchor = None;
        if record_insert {
            self.start_insert_recording(InsertRepeatOrigin::ChangeFindMotion {
                motion,
                target,
                operator_count,
                motion_count,
            });
        }
        operations.push(EditOperation::SetMode {
            mode: self.mode.clone(),
        });
        operations
    }

    pub(crate) fn yank_with_find_motion(
        &mut self,
        motion: FindMotion,
        target: char,
        operator_count: usize,
        motion_count: usize,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            self.operator_range_for_find_motion(motion, target, operator_count, motion_count)
        else {
            return vec![EditOperation::Noop];
        };
        let effective_count = operator_count.max(1).saturating_mul(motion_count.max(1));
        let Some(found) = self.find_target_index(motion, target, effective_count) else {
            return vec![EditOperation::Noop];
        };
        self.write_yank_register(self.text[start..end].to_string(), false);
        self.cursor = match motion {
            FindMotion::ForwardTo | FindMotion::BackwardTo => found,
            FindMotion::ForwardBefore => previous_char_offset(&self.text, found).unwrap_or(self.cursor),
            FindMotion::BackwardAfter => next_char_offset(&self.text, found).unwrap_or(found),
        };
        self.clamp_cursor_for_mode();
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

    fn delete_charwise_range(&mut self, start: usize, end: usize) -> Vec<EditOperation> {
        if start >= end || end > self.text.len() {
            return vec![EditOperation::Noop];
        }
        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());
        self.clamp_cursor_for_mode();
        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    fn operator_range_for_find_motion(
        &self,
        motion: FindMotion,
        target: char,
        operator_count: usize,
        motion_count: usize,
    ) -> Option<(usize, usize)> {
        let effective_count = operator_count.max(1).saturating_mul(motion_count.max(1));
        let found = self.find_target_index(motion, target, effective_count)?;
        let cursor_end_exclusive = self.cursor.min(self.text.len());

        match motion {
            FindMotion::ForwardTo => {
                let end = next_char_offset(&self.text, found).unwrap_or(self.text.len());
                Some((self.cursor, end.max(self.cursor)))
            }
            FindMotion::ForwardBefore => Some((self.cursor, found.max(self.cursor))),
            FindMotion::BackwardTo => {
                let start = found.min(cursor_end_exclusive);
                Some((start, cursor_end_exclusive.max(start)))
            }
            FindMotion::BackwardAfter => {
                let start = next_char_offset(&self.text, found).unwrap_or(found);
                let start = start.min(cursor_end_exclusive);
                Some((start, cursor_end_exclusive.max(start)))
            }
        }
    }

    pub(crate) fn normal_object(
        &mut self,
        base_operator: Operator,
        object_operator: Option<Operator>,
        key: &str,
    ) -> Option<Vec<EditOperation>> {
        let operation = ObjectOperation::parse(base_operator, object_operator, key)?;
        Some(self.apply_object_operation(operation))
    }

    pub(crate) fn normal_operator(&mut self, key: &str) -> Vec<EditOperation> {
        // Zed-shape pop flow: Object op sits above Delete/Yank/Change.
        let pop = self.pop_normal_operator_stack();

        let operations = if let Some(base_operator) = pop.base_operator {
            if let Some(operations) = self.normal_object(base_operator, pop.object_operator, key) {
                operations
            } else {
                self.normal_motion(base_operator, pop.object_operator, key)
                    .unwrap_or_else(|| vec![EditOperation::Noop])
            }
        } else {
            vec![EditOperation::Noop]
        };

        self.clear_operator();
        // Keep unknown operator token to match Zed stack discipline as surface grows.
        if let Some(operator) = pop.waiting_operator {
            self.push_operator(operator);
        }
        operations
    }

    pub(crate) fn normal_motion(
        &mut self,
        base_operator: Operator,
        object_operator: Option<Operator>,
        key: &str,
    ) -> Option<Vec<EditOperation>> {
        // Headless divergence: motion+line operators are resolved from string keys,
        // not Zed action types.
        if object_operator.is_some() {
            return None;
        }

        match (base_operator, key) {
            (Operator::Delete { count }, "d") => {
                self.set_last_change(RepeatableChange::DeleteLines {
                    count,
                });
                Some(self.delete_current_lines(count))
            }
            (Operator::Delete { count }, "w") => {
                self.set_last_change(RepeatableChange::DeleteWords {
                    count,
                });
                Some(self.delete_words_from_cursor(count))
            }
            (Operator::Yank { count }, "y") => Some(self.yank_current_lines(count)),
            (Operator::Change { count }, "c") => Some(self.change_current_lines(count)),
            (Operator::Change { count }, "w") => Some(self.change_words_from_cursor(count)),
            _ => None,
        }
    }

    pub(crate) fn apply_object_operation(&mut self, operation: ObjectOperation) -> Vec<EditOperation> {
        let around = operation.around();
        let count = operation.count();
        match operation.operator {
            ObjectOperator::Delete => {
                match operation.object {
                    crate::text_objects::Object::Word => {
                        self.set_last_change(RepeatableChange::DeleteWordObject {
                            around,
                            count,
                        });
                    }
                    crate::text_objects::Object::Delimited { open, close } => {
                        self.set_last_change(RepeatableChange::DeleteDelimitedObject {
                            around,
                            count,
                            open,
                            close,
                        });
                    }
                    crate::text_objects::Object::Sentence => {
                        self.set_last_change(RepeatableChange::DeleteSentenceObject {
                            around,
                            count,
                        });
                    }
                    crate::text_objects::Object::Quote { .. }
                    | crate::text_objects::Object::Paragraph => {}
                }

                match operation.object {
                    crate::text_objects::Object::Word => self.delete_word_object(around, count),
                    crate::text_objects::Object::Delimited { open, close } => {
                        self.delete_delimited_object(around, count, open, close)
                    }
                    crate::text_objects::Object::Quote { quote } => {
                        self.delete_quote_object(around, count, quote)
                    }
                    crate::text_objects::Object::Paragraph => self.delete_paragraph_object(around, count),
                    crate::text_objects::Object::Sentence => {
                        self.delete_sentence_object(around, count)
                    }
                }
            }
            ObjectOperator::Yank => match operation.object {
                crate::text_objects::Object::Word => self.yank_word_object(around, count),
                crate::text_objects::Object::Delimited { open, close } => {
                    self.yank_delimited_object(around, count, open, close)
                }
                crate::text_objects::Object::Quote { quote } => {
                    self.yank_quote_object(around, count, quote)
                }
                crate::text_objects::Object::Paragraph => self.yank_paragraph_object(around, count),
                crate::text_objects::Object::Sentence => self.yank_sentence_object(around, count),
            },
            ObjectOperator::Change => match operation.object {
                crate::text_objects::Object::Word => {
                    self.change_word_object_internal(around, count, true)
                }
                crate::text_objects::Object::Delimited { open, close } => {
                    self.change_delimited_object_internal(around, count, open, close, true)
                }
                crate::text_objects::Object::Quote { quote } => {
                    self.change_quote_object_internal(around, count, quote, true)
                }
                crate::text_objects::Object::Paragraph => {
                    self.change_paragraph_object_internal(around, count, true)
                }
                crate::text_objects::Object::Sentence => self.change_sentence_object_internal(around, count, true),
            },
        }
    }

    pub(crate) fn delete_sentence_object(
        &mut self,
        around: bool,
        count: usize,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::sentence_object_range(&self.text, self.cursor, around, count)
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn change_sentence_object_internal(
        &mut self,
        around: bool,
        count: usize,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::sentence_object_range(&self.text, self.cursor, around, count)
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());

        self.mode = Mode::Insert;
        self.visual_anchor = None;
        if record_insert {
            self.start_insert_recording(InsertRepeatOrigin::ChangeSentenceObject { around, count });
        }

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
        ]
    }

    pub(crate) fn yank_sentence_object(
        &mut self,
        around: bool,
        count: usize,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::sentence_object_range(&self.text, self.cursor, around, count)
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.write_yank_register(self.text[start..end].to_string(), false);
        vec![EditOperation::Noop]
    }

    pub(crate) fn delete_paragraph_object(
        &mut self,
        around: bool,
        count: usize,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::paragraph_object_range(&self.text, self.cursor, around, count)
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn change_paragraph_object_internal(
        &mut self,
        around: bool,
        count: usize,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::paragraph_object_range(&self.text, self.cursor, around, count)
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());
        self.mode = Mode::Insert;
        self.visual_anchor = None;
        if record_insert {
            self.start_insert_recording(InsertRepeatOrigin::ChangeParagraphObject { around, count });
        }

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
        ]
    }

    pub(crate) fn yank_paragraph_object(&mut self, around: bool, count: usize) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::paragraph_object_range(&self.text, self.cursor, around, count)
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }
        self.write_yank_register(self.text[start..end].to_string(), false);
        vec![EditOperation::Noop]
    }

    pub(crate) fn delete_quote_object(
        &mut self,
        around: bool,
        count: usize,
        quote: char,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::quote_object_range(&self.text, self.cursor, around, count, quote)
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn change_quote_object_internal(
        &mut self,
        around: bool,
        count: usize,
        quote: char,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::quote_object_range(&self.text, self.cursor, around, count, quote)
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());

        self.mode = Mode::Insert;
        self.visual_anchor = None;
        if record_insert {
            self.start_insert_recording(InsertRepeatOrigin::ChangeQuoteObject {
                around,
                count,
                quote,
            });
        }

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
        ]
    }

    pub(crate) fn yank_quote_object(
        &mut self,
        around: bool,
        count: usize,
        quote: char,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::quote_object_range(&self.text, self.cursor, around, count, quote)
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.write_yank_register(self.text[start..end].to_string(), false);
        vec![EditOperation::Noop]
    }

    pub(crate) fn delete_delimited_object(
        &mut self,
        around: bool,
        count: usize,
        open_delimiter: char,
        close_delimiter: char,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::delimiter_object_range(
                &self.text,
                self.cursor,
                around,
                count,
                open_delimiter,
                close_delimiter,
            )
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn change_paren_object_internal(
        &mut self,
        around: bool,
        count: usize,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        self.change_delimited_object_internal(around, count, '(', ')', record_insert)
    }

    pub(crate) fn change_delimited_object_internal(
        &mut self,
        around: bool,
        count: usize,
        open_delimiter: char,
        close_delimiter: char,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::delimiter_object_range(
                &self.text,
                self.cursor,
                around,
                count,
                open_delimiter,
                close_delimiter,
            )
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());

        self.mode = Mode::Insert;
        self.visual_anchor = None;
        if record_insert {
            self.start_insert_recording(InsertRepeatOrigin::ChangeDelimitedObject {
                around,
                count,
                open: open_delimiter,
                close: close_delimiter,
            });
        }

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
        ]
    }

    pub(crate) fn yank_delimited_object(
        &mut self,
        around: bool,
        count: usize,
        open_delimiter: char,
        close_delimiter: char,
    ) -> Vec<EditOperation> {
        let Some((start, end)) =
            crate::text_objects::delimiter_object_range(
                &self.text,
                self.cursor,
                around,
                count,
                open_delimiter,
                close_delimiter,
            )
        else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.write_yank_register(self.text[start..end].to_string(), false);
        vec![EditOperation::Noop]
    }

    pub(crate) fn delete_word_object(&mut self, around: bool, count: usize) -> Vec<EditOperation> {
        let Some((start, end)) = word_object_range(&self.text, self.cursor, around, count) else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());
        self.clamp_cursor_for_mode();

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
        ]
    }

    pub(crate) fn change_word_object_internal(
        &mut self,
        around: bool,
        count: usize,
        record_insert: bool,
    ) -> Vec<EditOperation> {
        let Some((start, end)) = word_object_range(&self.text, self.cursor, around, count) else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();
        let removed_text = self.text[start..end].to_string();
        self.text.replace_range(start..end, "");
        self.write_delete_register(removed_text, false);
        self.cursor = start.min(self.text.len());

        self.mode = Mode::Insert;
        self.visual_anchor = None;
        if record_insert {
            self.start_insert_recording(InsertRepeatOrigin::ChangeWordObject { around, count });
        }

        vec![
            EditOperation::Delete { start, end },
            EditOperation::SetCursor { index: self.cursor },
            EditOperation::SetMode {
                mode: self.mode.clone(),
            },
        ]
    }

    pub(crate) fn yank_word_object(&mut self, around: bool, count: usize) -> Vec<EditOperation> {
        let Some((start, end)) = word_object_range(&self.text, self.cursor, around, count) else {
            return vec![EditOperation::Noop];
        };
        if start >= end {
            return vec![EditOperation::Noop];
        }

        self.write_yank_register(self.text[start..end].to_string(), false);
        vec![EditOperation::Noop]
    }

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
        self.write_delete_register(removed_text, false);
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
        self.write_delete_register(removed_text, false);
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
        self.write_delete_register(removed_text, false);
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
        self.write_delete_register(removed_text, true);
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
        self.write_delete_register(removed_text, false);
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
        self.write_delete_register(removed_text, false);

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
        self.write_delete_register(removed_text, true);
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
        self.write_yank_register(self.text[start..end].to_string(), true);
        vec![EditOperation::Noop]
    }

    pub(crate) fn paste_after(&mut self) -> Vec<EditOperation> {
        let register = self.read_register_for_paste();
        if register.text.is_empty() {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();

        let insertion_point = if register.linewise {
            let line_end = line_end_offset(&self.text, self.cursor);
            if line_end < self.text.len() {
                line_end + 1
            } else {
                self.text.len()
            }
        } else {
            next_char_offset(&self.text, self.cursor).unwrap_or(self.text.len())
        };

        let inserted_text = register.text;
        self.text.insert_str(insertion_point, &inserted_text);
        if register.linewise {
            self.cursor = insertion_point.min(self.text.len());
        } else {
            let after_insert = insertion_point.saturating_add(inserted_text.len());
            self.cursor = previous_char_offset(&self.text, after_insert).unwrap_or(insertion_point);
        }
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
        let register = self.read_register_for_paste();
        if register.text.is_empty() {
            return vec![EditOperation::Noop];
        }

        self.push_undo_snapshot();

        let insertion_point = if register.linewise {
            line_start_offset(&self.text, self.cursor)
        } else {
            self.cursor
        };

        let inserted_text = register.text;
        self.text.insert_str(insertion_point, &inserted_text);
        if register.linewise {
            self.cursor = insertion_point.min(self.text.len());
        } else {
            let after_insert = insertion_point.saturating_add(inserted_text.len());
            self.cursor = previous_char_offset(&self.text, after_insert).unwrap_or(insertion_point);
        }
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
