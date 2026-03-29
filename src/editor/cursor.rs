#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub line: usize,
    pub col: usize,
    pub preferred_col: usize,
    // Selection anchor (if selecting)
    pub selection_start: Option<(usize, usize)>,
}

impl Default for Cursor {
    fn default() -> Self {
        Self {
            line: 0,
            col: 0,
            preferred_col: 0,
            selection_start: None,
        }
    }
}

impl Cursor {
    #[allow(dead_code)]
    pub fn new(line: usize, col: usize) -> Self {
        Self {
            line,
            col,
            preferred_col: col,
            selection_start: None,
        }
    }

    pub fn move_left(&mut self, _line_len: usize) {
        if self.col > 0 {
            self.col -= 1;
            self.preferred_col = self.col;
        }
    }

    pub fn move_right(&mut self, line_len: usize) {
        if self.col < line_len {
            self.col += 1;
            self.preferred_col = self.col;
        }
    }

    pub fn move_up(&mut self, _total_lines: usize) {
        if self.line > 0 {
            self.line -= 1;
        }
    }

    pub fn move_down(&mut self, total_lines: usize) {
        if self.line + 1 < total_lines {
            self.line += 1;
        }
    }

    pub fn move_home(&mut self) {
        self.col = 0;
        self.preferred_col = 0;
    }

    pub fn move_end(&mut self, line_len: usize) {
        self.col = line_len;
        self.preferred_col = self.col;
    }

    pub fn clamp_col(&mut self, line_len: usize) {
        self.col = self.preferred_col.min(line_len);
    }

    pub fn move_word_forward(&mut self, line_text: &str, line_len: usize) {
        let chars: Vec<char> = line_text.chars().collect();
        let mut pos = self.col;
        // Skip current word characters
        while pos < chars.len() && !chars[pos].is_whitespace() {
            pos += 1;
        }
        // Skip whitespace
        while pos < chars.len() && chars[pos].is_whitespace() {
            pos += 1;
        }
        self.col = pos.min(line_len);
        self.preferred_col = self.col;
    }

    pub fn move_word_backward(&mut self, line_text: &str) {
        let chars: Vec<char> = line_text.chars().collect();
        if self.col == 0 {
            return;
        }
        let mut pos = self.col.saturating_sub(1);
        // Skip whitespace backwards
        while pos > 0 && chars[pos].is_whitespace() {
            pos -= 1;
        }
        // Skip word characters backwards
        while pos > 0 && !chars[pos.saturating_sub(1)].is_whitespace() {
            pos -= 1;
        }
        if chars[pos].is_whitespace() {
            // nothing
        } else {
            self.col = pos;
        }
        self.preferred_col = self.col;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default() {
        let c = Cursor::default();
        assert_eq!(c.line, 0);
        assert_eq!(c.col, 0);
        assert_eq!(c.preferred_col, 0);
        assert!(c.selection_start.is_none());
    }

    #[test]
    fn test_new() {
        let c = Cursor::new(5, 10);
        assert_eq!(c.line, 5);
        assert_eq!(c.col, 10);
        assert_eq!(c.preferred_col, 10);
    }

    #[test]
    fn test_move_left() {
        let mut c = Cursor::new(0, 5);
        c.move_left(10);
        assert_eq!(c.col, 4);
        assert_eq!(c.preferred_col, 4);
    }

    #[test]
    fn test_move_left_at_zero() {
        let mut c = Cursor::new(0, 0);
        c.move_left(10);
        assert_eq!(c.col, 0);
    }

    #[test]
    fn test_move_right() {
        let mut c = Cursor::new(0, 5);
        c.move_right(10);
        assert_eq!(c.col, 6);
        assert_eq!(c.preferred_col, 6);
    }

    #[test]
    fn test_move_right_at_end() {
        let mut c = Cursor::new(0, 10);
        c.move_right(10);
        assert_eq!(c.col, 10);
    }

    #[test]
    fn test_move_up() {
        let mut c = Cursor::new(5, 0);
        c.move_up(10);
        assert_eq!(c.line, 4);
    }

    #[test]
    fn test_move_up_at_top() {
        let mut c = Cursor::new(0, 0);
        c.move_up(10);
        assert_eq!(c.line, 0);
    }

    #[test]
    fn test_move_down() {
        let mut c = Cursor::new(5, 0);
        c.move_down(10);
        assert_eq!(c.line, 6);
    }

    #[test]
    fn test_move_down_at_bottom() {
        let mut c = Cursor::new(9, 0);
        c.move_down(10);
        assert_eq!(c.line, 9);
    }

    #[test]
    fn test_move_home() {
        let mut c = Cursor::new(0, 15);
        c.move_home();
        assert_eq!(c.col, 0);
        assert_eq!(c.preferred_col, 0);
    }

    #[test]
    fn test_move_end() {
        let mut c = Cursor::new(0, 0);
        c.move_end(20);
        assert_eq!(c.col, 20);
        assert_eq!(c.preferred_col, 20);
    }

    #[test]
    fn test_clamp_col() {
        let mut c = Cursor::new(0, 0);
        c.preferred_col = 100;
        c.clamp_col(10);
        assert_eq!(c.col, 10);
    }

    #[test]
    fn test_clamp_col_within_bounds() {
        let mut c = Cursor::new(0, 0);
        c.preferred_col = 5;
        c.clamp_col(10);
        assert_eq!(c.col, 5);
    }

    #[test]
    fn test_move_word_forward() {
        let mut c = Cursor::new(0, 0);
        c.move_word_forward("hello world foo", 15);
        assert_eq!(c.col, 6); // after "hello "
    }

    #[test]
    fn test_move_word_forward_at_end() {
        let mut c = Cursor::new(0, 15);
        c.move_word_forward("hello world foo", 15);
        assert_eq!(c.col, 15);
    }

    #[test]
    fn test_move_word_backward() {
        let mut c = Cursor::new(0, 11);
        c.move_word_backward("hello world");
        assert_eq!(c.col, 6);
    }

    #[test]
    fn test_move_word_backward_at_start() {
        let mut c = Cursor::new(0, 0);
        c.move_word_backward("hello world");
        assert_eq!(c.col, 0);
    }

    #[test]
    fn test_eq() {
        let a = Cursor::new(1, 2);
        let b = Cursor::new(1, 2);
        assert_eq!(a, b);
    }

    #[test]
    fn test_ne() {
        let a = Cursor::new(1, 2);
        let b = Cursor::new(3, 4);
        assert_ne!(a, b);
    }
}
