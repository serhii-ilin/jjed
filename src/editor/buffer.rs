use std::path::PathBuf;

use ropey::Rope;

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub line: usize,
    pub col: usize,
    pub message: String,
    #[allow(dead_code)]
    pub severity: DiagnosticSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
    #[allow(dead_code)]
    Warning,
    #[allow(dead_code)]
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Java,
    Xml,
    Properties,
    Yaml,
    Plain,
}

pub struct Buffer {
    pub path: Option<PathBuf>,
    pub content: Rope,
    pub modified: bool,
    pub language: Language,
    #[allow(dead_code)]
    pub diagnostics: Vec<Diagnostic>,
    pub tree: Option<tree_sitter::Tree>,
}

impl Buffer {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self {
            path: None,
            content: Rope::new(),
            modified: false,
            language: Language::Plain,
            diagnostics: Vec::new(),
            tree: None,
        }
    }

    pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Cannot read {}: {}", path.display(), e))?;

        let language = Self::detect_language(path);

        let mut buffer = Self {
            path: Some(path.to_path_buf()),
            content: Rope::from_str(&content),
            modified: false,
            language,
            diagnostics: Vec::new(),
            tree: None,
        };

        buffer.parse_tree();
        Ok(buffer)
    }

    fn detect_language(path: &std::path::Path) -> Language {
        match path.extension().and_then(|e| e.to_str()) {
            Some("java") => Language::Java,
            Some("xml") => Language::Xml,
            Some("properties") => Language::Properties,
            Some("yml" | "yaml") => Language::Yaml,
            _ => Language::Plain,
        }
    }

    pub fn line_count(&self) -> usize {
        self.content.len_lines()
    }

    pub fn line(&self, idx: usize) -> ropey::RopeSlice<'_> {
        if idx < self.content.len_lines() {
            self.content.line(idx)
        } else {
            self.content.line(self.content.len_lines().saturating_sub(1))
        }
    }

    pub fn line_len(&self, line_idx: usize) -> usize {
        if line_idx >= self.content.len_lines() {
            return 0;
        }
        let line = self.content.line(line_idx);
        // ropey lines include the newline char
        let len = line.len_chars();
        if len > 0 && line.char(len - 1) == '\n' {
            len - 1
        } else {
            len
        }
    }

    pub fn insert_char(&mut self, line: usize, col: usize, ch: char) {
        let char_idx = self.line_col_to_char(line, col);
        self.content.insert_char(char_idx, ch);
        self.modified = true;
        self.parse_tree();
    }

    pub fn delete_char(&mut self, line: usize, col: usize) {
        let char_idx = self.line_col_to_char(line, col);
        if char_idx < self.content.len_chars() {
            self.content.remove(char_idx..char_idx + 1);
            self.modified = true;
            self.parse_tree();
        }
    }

    pub fn insert_str(&mut self, line: usize, col: usize, s: &str) {
        let char_idx = self.line_col_to_char(line, col);
        self.content.insert(char_idx, s);
        self.modified = true;
        self.parse_tree();
    }

    #[allow(dead_code)]
    pub fn delete_range(&mut self, start_line: usize, start_col: usize, end_line: usize, end_col: usize) {
        let start = self.line_col_to_char(start_line, start_col);
        let end = self.line_col_to_char(end_line, end_col);
        if start < end && end <= self.content.len_chars() {
            self.content.remove(start..end);
            self.modified = true;
            self.parse_tree();
        }
    }

    pub fn insert_newline(&mut self, line: usize, col: usize) {
        let char_idx = self.line_col_to_char(line, col);
        self.content.insert(char_idx, "\n");
        self.modified = true;
        self.parse_tree();
    }

    fn line_col_to_char(&self, line: usize, col: usize) -> usize {
        if line >= self.content.len_lines() {
            return self.content.len_chars();
        }
        let line_start = self.content.line_to_char(line);
        let line_len = self.content.line(line).len_chars();
        line_start + col.min(line_len.saturating_sub(0))
    }

    #[allow(dead_code)]
    pub fn to_string(&self) -> String {
        self.content.to_string()
    }

    pub fn filename(&self) -> &str {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("[untitled]")
    }

    pub fn parse_tree(&mut self) {
        if self.language != Language::Java {
            return;
        }
        self.tree = crate::editor::syntax::parse_java(&self.content.to_string());
    }
}
