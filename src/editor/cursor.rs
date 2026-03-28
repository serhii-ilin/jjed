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
