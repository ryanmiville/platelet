use crate::{
    normal_ops::ObjectOperation,
    EditOperation, Engine, InsertRepeatOrigin, Mode, PendingObjectOperator, PendingOperator,
    PendingOperatorState, RepeatableChange,
};

impl Engine {
    fn pending_operator_state(&self) -> Option<PendingOperatorState> {
        match self.pending_operators.first() {
            Some(crate::PendingOperatorToken::Operator(state)) => Some(state.clone()),
            _ => None,
        }
    }

    fn pending_object_operator(&self) -> Option<PendingObjectOperator> {
        match self.pending_operators.get(1) {
            Some(crate::PendingOperatorToken::Object(scope)) => Some(*scope),
            _ => None,
        }
    }

    fn set_pending_operator_state(&mut self, state: PendingOperatorState) {
        self.pending_operators.clear();
        self.pending_operators
            .push(crate::PendingOperatorToken::Operator(state));
    }

    fn set_pending_object_operator(&mut self, scope: PendingObjectOperator) {
        if self.pending_operator_state().is_none() {
            return;
        }
        self.pending_operators.truncate(1);
        self.pending_operators
            .push(crate::PendingOperatorToken::Object(scope));
    }

    fn take_pending_operator_parts(&mut self) -> Option<(PendingOperatorState, Option<PendingObjectOperator>)> {
        let pending_operator = self.pending_operator_state()?;
        let pending_object_operator = self.pending_object_operator();
        self.pending_operators.clear();
        Some((pending_operator, pending_object_operator))
    }

    pub(crate) fn apply_key_press(
        &mut self,
        key: String,
        shift: bool,
        control: bool,
    ) -> Vec<EditOperation> {
        if self.waiting_for_register {
            self.waiting_for_register = false;
            self.selected_register = key.chars().next();
            return vec![EditOperation::Noop];
        }

        let uppercase_alpha = key.len() == 1
            && key
                .chars()
                .next()
                .is_some_and(|character| character.is_ascii_uppercase());
        let shift = shift || uppercase_alpha;
        let key = if uppercase_alpha {
            key.to_ascii_lowercase()
        } else {
            key
        };

        if control && self.mode == Mode::Normal && key == "r" {
            return self.redo();
        }

        if self.mode == Mode::Insert {
            return if key == "escape" {
                self.finalize_insert_recording();
                if let Some(previous_offset) =
                    crate::text_primitives::previous_char_offset(&self.text, self.cursor)
                {
                    self.cursor = previous_offset;
                }
                self.mode = Mode::Normal;
                self.clamp_cursor_for_mode();
                self.reset_pending_state();
                self.selected_register = None;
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
            self.selected_register = None;
            return vec![
                EditOperation::SetMode {
                    mode: self.mode.clone(),
                },
                EditOperation::SetCursor { index: self.cursor },
            ];
        }

        let handling_text_object =
            self.pending_operator_state().is_some() || self.pending_visual_object.is_some();
        if key == "\"" && !handling_text_object {
            self.waiting_for_register = true;
            return vec![EditOperation::Noop];
        }

        if self.is_visual_mode() {
            if let Some(object_kind) = self.pending_visual_object.take() {
                let around = object_kind == 'a';
                let range = crate::text_objects::object_from_key(key.as_str()).and_then(|object| {
                    crate::text_objects::object_range(&self.text, self.cursor, object, around, 1)
                });

                if let Some((start, end)) = range {
                    self.mode = Mode::VisualChar;
                    self.visual_anchor = Some(start);
                    self.cursor = crate::text_primitives::previous_char_offset(&self.text, end)
                        .unwrap_or(start);
                    self.clamp_cursor_for_mode();
                    return vec![
                        EditOperation::SetMode {
                            mode: self.mode.clone(),
                        },
                        EditOperation::SetSelection { start, end },
                        EditOperation::SetCursor { index: self.cursor },
                    ];
                }

                return vec![EditOperation::Noop];
            }

            match key.as_str() {
                "i" | "a" => {
                    self.pending_visual_object = key.chars().next();
                    return vec![EditOperation::Noop];
                }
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

        if self.pending_operator_state().is_some() {
            if self.pending_object_operator().is_none() && (key == "i" || key == "a") {
                self.set_pending_object_operator(if key == "a" {
                    PendingObjectOperator::Around
                } else {
                    PendingObjectOperator::Inside
                });
                return vec![EditOperation::Noop];
            }

            let Some((pending_operator, pending_object_operator)) =
                self.take_pending_operator_parts()
            else {
                return vec![EditOperation::Noop];
            };
            self.pending_count = None;

            if let Some(operation) =
                ObjectOperation::parse(pending_operator.clone(), pending_object_operator, key.as_str())
            {
                return self.apply_object_operation(operation);
            }

            let operations =
                match (pending_operator.operator, pending_object_operator, key.as_str()) {
                (PendingOperator::Delete, None, "d") => {
                    self.set_last_change(RepeatableChange::DeleteLines {
                        count: pending_operator.count,
                    });
                    self.delete_current_lines(pending_operator.count)
                }
                (PendingOperator::Delete, None, "w") => {
                    self.set_last_change(RepeatableChange::DeleteWords {
                        count: pending_operator.count,
                    });
                    self.delete_words_from_cursor(pending_operator.count)
                }
                (PendingOperator::Yank, None, "y") => {
                    self.yank_current_lines(pending_operator.count)
                }
                (PendingOperator::Change, None, "c") => {
                    self.change_current_lines(pending_operator.count)
                }
                (PendingOperator::Change, None, "w") => {
                    self.change_words_from_cursor(pending_operator.count)
                }
                _ => vec![EditOperation::Noop],
            };
            return operations;
        }

        let mut operations = match key.as_str() {
            "i" if shift => self.enter_insert_at_line_indent(),
            "i" => self.enter_insert_before(true),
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
                self.set_pending_operator_state(PendingOperatorState {
                    operator: PendingOperator::Delete,
                    count,
                });
                vec![EditOperation::Noop]
            }
            "y" => {
                let count = self.take_count_or_one();
                self.set_pending_operator_state(PendingOperatorState {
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
                self.set_pending_operator_state(PendingOperatorState {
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

        if self.pending_operator_state().is_none() {
            self.selected_register = None;
        }

        operations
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
