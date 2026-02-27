use crate::{
    text_primitives::{
        char_at_offset, line_column, line_end_offset, line_start_for_line_number, line_start_offset,
        next_char_offset, offset_for_column, previous_char_offset,
    },
    word_targets::{next_word_end_target, next_word_start_target, previous_word_start_target},
    EditOperation, Engine, FindMotion, LastFind, Operator, PendingFindOperator,
};

impl Engine {
    pub(crate) fn parse_find_motion_key(key: &str, shift: bool) -> Option<FindMotion> {
        match (key, shift) {
            ("f", false) => Some(FindMotion::ForwardTo),
            ("f", true) => Some(FindMotion::BackwardTo),
            ("t", false) => Some(FindMotion::ForwardBefore),
            ("t", true) => Some(FindMotion::BackwardAfter),
            _ => None,
        }
    }

    pub(crate) fn handle_pending_find_input(&mut self, key: &str) -> Option<Vec<EditOperation>> {
        if self.waiting_for_find_motion.is_none() {
            return None;
        }

        if key == "escape" {
            self.waiting_for_find_motion = None;
            self.pending_count = None;
            return Some(vec![EditOperation::Noop]);
        }

        let target = key.chars().next()?;
        Some(self.apply_pending_find_motion(target))
    }

    pub(crate) fn handle_pending_find_operator_input(
        &mut self,
        key: &str,
    ) -> Option<Vec<EditOperation>> {
        let pending_find_operator = self.waiting_for_find_operator.take()?;
        if key == "escape" {
            self.pending_count = None;
            return Some(vec![EditOperation::Noop]);
        }

        let Some(target) = key.chars().next() else {
            self.pending_count = None;
            return Some(vec![EditOperation::Noop]);
        };
        Some(self.apply_pending_find_operator(pending_find_operator, target))
    }

    pub(crate) fn begin_operator_find_motion(
        &mut self,
        operator: Operator,
        motion: FindMotion,
        count: usize,
    ) -> Vec<EditOperation> {
        self.waiting_for_find_operator = Some(PendingFindOperator {
            operator,
            motion,
            count,
        });
        self.clear_operator();
        vec![EditOperation::Noop]
    }

    pub(crate) fn begin_find_motion(&mut self, motion: FindMotion) -> Vec<EditOperation> {
        self.waiting_for_find_motion = Some(motion);
        vec![EditOperation::Noop]
    }

    pub(crate) fn apply_pending_find_motion(&mut self, target: char) -> Vec<EditOperation> {
        let Some(motion) = self.waiting_for_find_motion.take() else {
            return vec![EditOperation::Noop];
        };
        let count = self.take_count_or_one();
        self.find_motion(motion, target, count, true)
    }

    pub(crate) fn repeat_find_motion(&mut self, reverse: bool, count: usize) -> Vec<EditOperation> {
        let Some(last_find) = self.last_find else {
            return vec![EditOperation::Noop];
        };
        let motion = if reverse {
            last_find.motion.reversed()
        } else {
            last_find.motion
        };
        self.find_motion_from_search_cursor(
            motion,
            last_find.target,
            count.max(1),
            true,
            last_find.found_offset,
        )
    }

    pub(crate) fn find_target_index(
        &self,
        motion: FindMotion,
        target: char,
        count: usize,
    ) -> Option<usize> {
        let line_start = line_start_offset(&self.text, self.cursor);
        let line_end = line_end_offset(&self.text, self.cursor);
        let mut search_cursor = self.cursor;

        for _ in 0..count.max(1) {
            let found = match motion {
                FindMotion::ForwardTo | FindMotion::ForwardBefore => {
                    find_char_forward_in_line(&self.text, search_cursor, line_end, target)
                }
                FindMotion::BackwardTo | FindMotion::BackwardAfter => {
                    find_char_backward_in_line(&self.text, search_cursor, line_start, target)
                }
            }?;
            search_cursor = found;
        }

        Some(search_cursor)
    }

    fn find_motion(
        &mut self,
        motion: FindMotion,
        target: char,
        count: usize,
        record_last_find: bool,
    ) -> Vec<EditOperation> {
        self.find_motion_from_search_cursor(motion, target, count, record_last_find, self.cursor)
    }

    fn find_motion_from_search_cursor(
        &mut self,
        motion: FindMotion,
        target: char,
        count: usize,
        record_last_find: bool,
        initial_search_cursor: usize,
    ) -> Vec<EditOperation> {
        let mut cursor = self.cursor;
        let mut search_cursor = initial_search_cursor;
        let line_start = line_start_offset(&self.text, self.cursor);
        let line_end = line_end_offset(&self.text, self.cursor);
        let mut last_found_offset = None;

        for _ in 0..count.max(1) {
            let found = match motion {
                FindMotion::ForwardTo | FindMotion::ForwardBefore => {
                    find_char_forward_in_line(&self.text, search_cursor, line_end, target)
                }
                FindMotion::BackwardTo | FindMotion::BackwardAfter => {
                    find_char_backward_in_line(&self.text, search_cursor, line_start, target)
                }
            };

            let Some(found_offset) = found else {
                return vec![EditOperation::Noop];
            };
            last_found_offset = Some(found_offset);

            cursor = match motion {
                FindMotion::ForwardTo | FindMotion::BackwardTo => found_offset,
                FindMotion::ForwardBefore => previous_char_offset(&self.text, found_offset)
                    .unwrap_or(cursor),
                FindMotion::BackwardAfter => next_char_offset(&self.text, found_offset)
                    .unwrap_or(found_offset),
            };
            search_cursor = found_offset;
        }

        self.cursor = cursor;
        self.clamp_cursor_for_mode();
        if record_last_find {
            self.last_find = Some(LastFind {
                motion,
                target,
                found_offset: last_found_offset.unwrap_or(self.cursor),
            });
        }
        vec![EditOperation::SetCursor { index: self.cursor }]
    }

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

impl FindMotion {
    fn reversed(self) -> Self {
        match self {
            Self::ForwardTo => Self::BackwardTo,
            Self::ForwardBefore => Self::BackwardAfter,
            Self::BackwardTo => Self::ForwardTo,
            Self::BackwardAfter => Self::ForwardBefore,
        }
    }
}

fn find_char_forward_in_line(text: &str, cursor: usize, line_end: usize, target: char) -> Option<usize> {
    let mut scan = next_char_offset(text, cursor)?;
    while scan < line_end {
        if char_at_offset(text, scan) == Some(target) {
            return Some(scan);
        }
        scan = next_char_offset(text, scan)?;
    }
    None
}

fn find_char_backward_in_line(text: &str, cursor: usize, line_start: usize, target: char) -> Option<usize> {
    let mut scan = previous_char_offset(text, cursor)?;
    loop {
        if scan < line_start {
            return None;
        }
        if char_at_offset(text, scan) == Some(target) {
            return Some(scan);
        }
        let Some(previous) = previous_char_offset(text, scan) else {
            break;
        };
        scan = previous;
    }
    None
}
