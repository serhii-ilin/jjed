#[derive(Debug, Clone)]
pub enum EditKind {
    InsertChar { ch: char },
    DeleteChar { ch: char },
    InsertStr { text: String },
    DeleteStr { text: String },
    InsertNewline,
    DeleteNewline,
    ReplaceAll { old: String, new: String },
    ReplaceRange { old: String, new: String },
}

#[derive(Debug, Clone)]
pub struct EditOperation {
    pub kind: EditKind,
    pub line: usize,
    pub col: usize,
}

pub struct UndoHistory {
    undo_stack: Vec<EditOperation>,
    redo_stack: Vec<EditOperation>,
    max_entries: usize,
}

impl UndoHistory {
    pub fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: 500,
        }
    }

    pub fn push(&mut self, op: EditOperation) {
        self.redo_stack.clear();
        self.undo_stack.push(op);
        if self.undo_stack.len() > self.max_entries {
            self.undo_stack.remove(0);
        }
    }

    pub fn pop_undo(&mut self) -> Option<EditOperation> {
        self.undo_stack.pop()
    }

    pub fn push_redo(&mut self, op: EditOperation) {
        self.redo_stack.push(op);
    }

    pub fn pop_redo(&mut self) -> Option<EditOperation> {
        self.redo_stack.pop()
    }

    #[allow(dead_code)]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[allow(dead_code)]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Push to undo stack without clearing redo (used during redo replay)
    pub fn raw_push_undo(&mut self, op: EditOperation) {
        self.undo_stack.push(op);
        if self.undo_stack.len() > self.max_entries {
            self.undo_stack.remove(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_op(kind: EditKind, line: usize, col: usize) -> EditOperation {
        EditOperation { kind, line, col }
    }

    #[test]
    fn test_new_history_is_empty() {
        let h = UndoHistory::new();
        assert!(!h.can_undo());
        assert!(!h.can_redo());
    }

    #[test]
    fn test_push_and_pop_undo() {
        let mut h = UndoHistory::new();
        h.push(make_op(EditKind::InsertChar { ch: 'a' }, 0, 0));
        assert!(h.can_undo());
        let op = h.pop_undo().unwrap();
        assert_eq!(op.line, 0);
        assert!(!h.can_undo());
    }

    #[test]
    fn test_push_clears_redo() {
        let mut h = UndoHistory::new();
        h.push(make_op(EditKind::InsertChar { ch: 'a' }, 0, 0));
        let op = h.pop_undo().unwrap();
        h.push_redo(op);
        assert!(h.can_redo());
        // New push should clear redo
        h.push(make_op(EditKind::InsertChar { ch: 'b' }, 0, 1));
        assert!(!h.can_redo());
    }

    #[test]
    fn test_push_redo_and_pop_redo() {
        let mut h = UndoHistory::new();
        h.push_redo(make_op(EditKind::DeleteChar { ch: 'x' }, 1, 2));
        assert!(h.can_redo());
        let op = h.pop_redo().unwrap();
        assert_eq!(op.line, 1);
        assert_eq!(op.col, 2);
        assert!(!h.can_redo());
    }

    #[test]
    fn test_max_entries_limit() {
        let mut h = UndoHistory::new();
        for i in 0..600 {
            h.push(make_op(EditKind::InsertChar { ch: 'a' }, i, 0));
        }
        // Should be capped at 500
        let mut count = 0;
        while h.pop_undo().is_some() {
            count += 1;
        }
        assert_eq!(count, 500);
    }

    #[test]
    fn test_max_entries_removes_oldest() {
        let mut h = UndoHistory::new();
        // Push 501 items — item at line=0 should be evicted
        for i in 0..501 {
            h.push(make_op(EditKind::InsertChar { ch: 'a' }, i, 0));
        }
        // Pop all 500 — the last popped should be line=1 (not line=0)
        let mut last_line = 0;
        while let Some(op) = h.pop_undo() {
            last_line = op.line;
        }
        assert_eq!(last_line, 1);
    }

    #[test]
    fn test_raw_push_undo_preserves_redo() {
        let mut h = UndoHistory::new();
        h.push_redo(make_op(EditKind::InsertChar { ch: 'r' }, 0, 0));
        h.raw_push_undo(make_op(EditKind::InsertChar { ch: 'a' }, 0, 0));
        // Redo should still be there
        assert!(h.can_redo());
        assert!(h.can_undo());
    }

    #[test]
    fn test_raw_push_undo_respects_limit() {
        let mut h = UndoHistory::new();
        for i in 0..600 {
            h.raw_push_undo(make_op(EditKind::InsertChar { ch: 'a' }, i, 0));
        }
        let mut count = 0;
        while h.pop_undo().is_some() {
            count += 1;
        }
        assert_eq!(count, 500);
    }

    #[test]
    fn test_pop_undo_empty_returns_none() {
        let mut h = UndoHistory::new();
        assert!(h.pop_undo().is_none());
    }

    #[test]
    fn test_pop_redo_empty_returns_none() {
        let mut h = UndoHistory::new();
        assert!(h.pop_redo().is_none());
    }

    #[test]
    fn test_multiple_undo_redo_cycle() {
        let mut h = UndoHistory::new();
        h.push(make_op(EditKind::InsertChar { ch: 'a' }, 0, 0));
        h.push(make_op(EditKind::InsertChar { ch: 'b' }, 0, 1));

        let op2 = h.pop_undo().unwrap();
        h.push_redo(op2);
        let op1 = h.pop_undo().unwrap();
        h.push_redo(op1);

        assert!(!h.can_undo());
        assert!(h.can_redo());

        // Redo both
        let r1 = h.pop_redo().unwrap();
        h.raw_push_undo(r1);
        let r2 = h.pop_redo().unwrap();
        h.raw_push_undo(r2);

        assert!(h.can_undo());
        assert!(!h.can_redo());
    }

    #[test]
    fn test_edit_kind_variants() {
        // Ensure all EditKind variants can be stored and retrieved
        let kinds = vec![
            EditKind::InsertChar { ch: 'x' },
            EditKind::DeleteChar { ch: 'y' },
            EditKind::InsertStr {
                text: "hello".to_string(),
            },
            EditKind::DeleteStr {
                text: "world".to_string(),
            },
            EditKind::InsertNewline,
            EditKind::DeleteNewline,
            EditKind::ReplaceAll {
                old: "a".to_string(),
                new: "b".to_string(),
            },
            EditKind::ReplaceRange {
                old: "x".to_string(),
                new: "y".to_string(),
            },
        ];
        let mut h = UndoHistory::new();
        for kind in kinds {
            h.push(make_op(kind, 0, 0));
        }
        let mut count = 0;
        while h.pop_undo().is_some() {
            count += 1;
        }
        assert_eq!(count, 8);
    }
}
