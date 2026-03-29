use std::collections::HashSet;
use std::fmt;
use std::path::PathBuf;

use ropey::Rope;

use crate::editor::history::{EditKind, EditOperation, UndoHistory};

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
    JavaScript,
    TypeScript,
    Python,
    Rust,
    Go,
    C,
    Cpp,
    Kotlin,
    Groovy,
    Sql,
    Json,
    Yaml,
    Html,
    Css,
    Bash,
    Toml,
    Xml,
    Properties,
    GitConfig,
    Dockerfile,
    Markdown,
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
    pub history: UndoHistory,
    pub breakpoints: HashSet<usize>,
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
            history: UndoHistory::new(),
            breakpoints: HashSet::new(),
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
            history: UndoHistory::new(),
            breakpoints: HashSet::new(),
        };

        buffer.parse_tree();
        Ok(buffer)
    }

    fn detect_language(path: &std::path::Path) -> Language {
        let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // Check full filename first for special files
        match filename {
            "Dockerfile" | "Containerfile" => return Language::Dockerfile,
            "Makefile" | "GNUmakefile" => return Language::Bash,
            ".gitignore" | ".dockerignore" | ".gitattributes" => return Language::GitConfig,
            ".editorconfig" => return Language::Properties,
            _ => {}
        }
        if filename.starts_with(".env") {
            return Language::Properties;
        }
        match path.extension().and_then(|e| e.to_str()) {
            Some("java") => Language::Java,
            Some("js" | "jsx" | "mjs" | "cjs") => Language::JavaScript,
            Some("ts" | "tsx") => Language::TypeScript,
            Some("kt" | "kts") => Language::Kotlin,
            Some("gradle" | "groovy" | "gvy" | "gy" | "gsh") => Language::Groovy,
            Some("sql") => Language::Sql,
            Some("py" | "pyi") => Language::Python,
            Some("rs") => Language::Rust,
            Some("go") => Language::Go,
            Some("c" | "h") => Language::C,
            Some("cpp" | "cxx" | "cc" | "hpp" | "hxx") => Language::Cpp,
            Some("json") => Language::Json,
            Some("yml" | "yaml") => Language::Yaml,
            Some("html" | "htm") => Language::Html,
            Some("css" | "scss") => Language::Css,
            Some("sh" | "bash" | "zsh") => Language::Bash,
            Some("toml") => Language::Toml,
            Some("xml" | "xsd" | "xsl" | "svg" | "fxml") => Language::Xml,
            Some("properties" | "ini" | "cfg" | "conf") => Language::Properties,
            Some("md" | "markdown") => Language::Markdown,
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
            self.content
                .line(self.content.len_lines().saturating_sub(1))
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
        self.history.push(EditOperation {
            kind: EditKind::InsertChar { ch },
            line,
            col,
        });
        let char_idx = self.line_col_to_char(line, col);
        self.content.insert_char(char_idx, ch);
        self.modified = true;
        self.parse_tree();
    }

    pub fn delete_char(&mut self, line: usize, col: usize) {
        let char_idx = self.line_col_to_char(line, col);
        if char_idx < self.content.len_chars() {
            let ch = self.content.char(char_idx);
            self.history.push(EditOperation {
                kind: if ch == '\n' {
                    EditKind::DeleteNewline
                } else {
                    EditKind::DeleteChar { ch }
                },
                line,
                col,
            });
            self.content.remove(char_idx..char_idx + 1);
            self.modified = true;
            self.parse_tree();
        }
    }

    pub fn insert_str(&mut self, line: usize, col: usize, s: &str) {
        self.history.push(EditOperation {
            kind: EditKind::InsertStr {
                text: s.to_string(),
            },
            line,
            col,
        });
        let char_idx = self.line_col_to_char(line, col);
        self.content.insert(char_idx, s);
        self.modified = true;
        self.parse_tree();
    }

    #[allow(dead_code)]
    pub fn delete_range(
        &mut self,
        start_line: usize,
        start_col: usize,
        end_line: usize,
        end_col: usize,
    ) {
        let start = self.line_col_to_char(start_line, start_col);
        let end = self.line_col_to_char(end_line, end_col);
        if start < end && end <= self.content.len_chars() {
            let text: String = self.content.slice(start..end).to_string();
            self.history.push(EditOperation {
                kind: EditKind::DeleteStr { text },
                line: start_line,
                col: start_col,
            });
            self.content.remove(start..end);
            self.modified = true;
            self.parse_tree();
        }
    }

    pub fn insert_newline(&mut self, line: usize, col: usize) {
        self.history.push(EditOperation {
            kind: EditKind::InsertNewline,
            line,
            col,
        });
        let char_idx = self.line_col_to_char(line, col);
        self.content.insert(char_idx, "\n");
        self.modified = true;
        self.parse_tree();
    }

    /// Raw insert without recording history (used by undo/redo)
    pub fn raw_insert_char(&mut self, line: usize, col: usize, ch: char) {
        let char_idx = self.line_col_to_char(line, col);
        self.content.insert_char(char_idx, ch);
        self.modified = true;
        self.parse_tree();
    }

    /// Raw delete without recording history (used by undo/redo)
    pub fn raw_delete_char(&mut self, line: usize, col: usize) {
        let char_idx = self.line_col_to_char(line, col);
        if char_idx < self.content.len_chars() {
            self.content.remove(char_idx..char_idx + 1);
            self.modified = true;
            self.parse_tree();
        }
    }

    /// Raw insert string without recording history
    pub fn raw_insert_str(&mut self, line: usize, col: usize, s: &str) {
        let char_idx = self.line_col_to_char(line, col);
        self.content.insert(char_idx, s);
        self.modified = true;
        self.parse_tree();
    }

    /// Raw delete range without recording history
    pub fn raw_delete_range_by_chars(&mut self, line: usize, col: usize, char_count: usize) {
        let start = self.line_col_to_char(line, col);
        let end = (start + char_count).min(self.content.len_chars());
        if start < end {
            self.content.remove(start..end);
            self.modified = true;
            self.parse_tree();
        }
    }

    pub fn line_col_to_char(&self, line: usize, col: usize) -> usize {
        if line >= self.content.len_lines() {
            return self.content.len_chars();
        }
        let line_start = self.content.line_to_char(line);
        let line_len = self.content.line(line).len_chars();
        line_start + col.min(line_len.saturating_sub(0))
    }

    pub fn filename(&self) -> &str {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("[untitled]")
    }

    pub fn parse_tree(&mut self) {
        let source = self.content.to_string();
        self.tree = crate::editor::syntax::parse_source(&source, self.language);
    }
}

impl fmt::Display for Buffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn make_buf(text: &str) -> Buffer {
        let mut buf = Buffer::new();
        buf.content = Rope::from_str(text);
        buf
    }

    // ── detect_language ─────────────────────────────────────

    #[test]
    fn test_detect_java() {
        assert_eq!(
            Buffer::detect_language(Path::new("Foo.java")),
            Language::Java
        );
    }

    #[test]
    fn test_detect_javascript() {
        assert_eq!(
            Buffer::detect_language(Path::new("app.js")),
            Language::JavaScript
        );
        assert_eq!(
            Buffer::detect_language(Path::new("app.jsx")),
            Language::JavaScript
        );
        assert_eq!(
            Buffer::detect_language(Path::new("app.mjs")),
            Language::JavaScript
        );
        assert_eq!(
            Buffer::detect_language(Path::new("app.cjs")),
            Language::JavaScript
        );
    }

    #[test]
    fn test_detect_typescript() {
        assert_eq!(
            Buffer::detect_language(Path::new("app.ts")),
            Language::TypeScript
        );
        assert_eq!(
            Buffer::detect_language(Path::new("app.tsx")),
            Language::TypeScript
        );
    }

    #[test]
    fn test_detect_kotlin_groovy_and_sql() {
        assert_eq!(
            Buffer::detect_language(Path::new("App.kt")),
            Language::Kotlin
        );
        assert_eq!(
            Buffer::detect_language(Path::new("build.gradle.kts")),
            Language::Kotlin
        );
        assert_eq!(
            Buffer::detect_language(Path::new("build.gradle")),
            Language::Groovy
        );
        assert_eq!(
            Buffer::detect_language(Path::new("script.groovy")),
            Language::Groovy
        );
        assert_eq!(
            Buffer::detect_language(Path::new("query.sql")),
            Language::Sql
        );
    }

    #[test]
    fn test_detect_python() {
        assert_eq!(
            Buffer::detect_language(Path::new("script.py")),
            Language::Python
        );
        assert_eq!(
            Buffer::detect_language(Path::new("stub.pyi")),
            Language::Python
        );
    }

    #[test]
    fn test_detect_rust() {
        assert_eq!(
            Buffer::detect_language(Path::new("main.rs")),
            Language::Rust
        );
    }

    #[test]
    fn test_detect_go() {
        assert_eq!(Buffer::detect_language(Path::new("main.go")), Language::Go);
    }

    #[test]
    fn test_detect_c_cpp() {
        assert_eq!(Buffer::detect_language(Path::new("main.c")), Language::C);
        assert_eq!(Buffer::detect_language(Path::new("header.h")), Language::C);
        assert_eq!(
            Buffer::detect_language(Path::new("main.cpp")),
            Language::Cpp
        );
        assert_eq!(
            Buffer::detect_language(Path::new("main.cxx")),
            Language::Cpp
        );
        assert_eq!(Buffer::detect_language(Path::new("main.cc")), Language::Cpp);
        assert_eq!(
            Buffer::detect_language(Path::new("header.hpp")),
            Language::Cpp
        );
        assert_eq!(
            Buffer::detect_language(Path::new("header.hxx")),
            Language::Cpp
        );
    }

    #[test]
    fn test_detect_json() {
        assert_eq!(
            Buffer::detect_language(Path::new("data.json")),
            Language::Json
        );
    }

    #[test]
    fn test_detect_yaml() {
        assert_eq!(
            Buffer::detect_language(Path::new("config.yml")),
            Language::Yaml
        );
        assert_eq!(
            Buffer::detect_language(Path::new("config.yaml")),
            Language::Yaml
        );
    }

    #[test]
    fn test_detect_html_css() {
        assert_eq!(
            Buffer::detect_language(Path::new("index.html")),
            Language::Html
        );
        assert_eq!(
            Buffer::detect_language(Path::new("index.htm")),
            Language::Html
        );
        assert_eq!(
            Buffer::detect_language(Path::new("style.css")),
            Language::Css
        );
        assert_eq!(
            Buffer::detect_language(Path::new("style.scss")),
            Language::Css
        );
    }

    #[test]
    fn test_detect_bash() {
        assert_eq!(Buffer::detect_language(Path::new("run.sh")), Language::Bash);
        assert_eq!(
            Buffer::detect_language(Path::new("run.bash")),
            Language::Bash
        );
        assert_eq!(
            Buffer::detect_language(Path::new("run.zsh")),
            Language::Bash
        );
    }

    #[test]
    fn test_detect_toml_xml() {
        assert_eq!(
            Buffer::detect_language(Path::new("Cargo.toml")),
            Language::Toml
        );
        assert_eq!(Buffer::detect_language(Path::new("pom.xml")), Language::Xml);
        assert_eq!(
            Buffer::detect_language(Path::new("schema.xsd")),
            Language::Xml
        );
        assert_eq!(
            Buffer::detect_language(Path::new("image.svg")),
            Language::Xml
        );
        assert_eq!(
            Buffer::detect_language(Path::new("layout.fxml")),
            Language::Xml
        );
    }

    #[test]
    fn test_detect_special_files() {
        assert_eq!(
            Buffer::detect_language(Path::new("Dockerfile")),
            Language::Dockerfile
        );
        assert_eq!(
            Buffer::detect_language(Path::new("Containerfile")),
            Language::Dockerfile
        );
        assert_eq!(
            Buffer::detect_language(Path::new("Makefile")),
            Language::Bash
        );
        assert_eq!(
            Buffer::detect_language(Path::new("GNUmakefile")),
            Language::Bash
        );
        assert_eq!(
            Buffer::detect_language(Path::new(".gitignore")),
            Language::GitConfig
        );
        assert_eq!(
            Buffer::detect_language(Path::new(".dockerignore")),
            Language::GitConfig
        );
        assert_eq!(
            Buffer::detect_language(Path::new(".gitattributes")),
            Language::GitConfig
        );
        assert_eq!(
            Buffer::detect_language(Path::new(".editorconfig")),
            Language::Properties
        );
        assert_eq!(
            Buffer::detect_language(Path::new(".env")),
            Language::Properties
        );
        assert_eq!(
            Buffer::detect_language(Path::new(".env.local")),
            Language::Properties
        );
    }

    #[test]
    fn test_detect_other() {
        assert_eq!(
            Buffer::detect_language(Path::new("app.properties")),
            Language::Properties
        );
        assert_eq!(
            Buffer::detect_language(Path::new("app.ini")),
            Language::Properties
        );
        assert_eq!(
            Buffer::detect_language(Path::new("server.conf")),
            Language::Properties
        );
        assert_eq!(
            Buffer::detect_language(Path::new("README.md")),
            Language::Markdown
        );
        assert_eq!(
            Buffer::detect_language(Path::new("notes.markdown")),
            Language::Markdown
        );
        assert_eq!(
            Buffer::detect_language(Path::new("file.unknown")),
            Language::Plain
        );
        assert_eq!(Buffer::detect_language(Path::new("noext")), Language::Plain);
    }

    // ── Buffer operations ───────────────────────────────────

    #[test]
    fn test_new_buffer() {
        let buf = Buffer::new();
        assert_eq!(buf.language, Language::Plain);
        assert!(!buf.modified);
        assert!(buf.path.is_none());
        assert!(buf.breakpoints.is_empty());
    }

    #[test]
    fn test_line_count() {
        let buf = make_buf("hello\nworld\n");
        assert_eq!(buf.line_count(), 3); // ropey counts trailing empty line
    }

    #[test]
    fn test_line_len() {
        let buf = make_buf("hello\nworld\n");
        assert_eq!(buf.line_len(0), 5); // "hello" without newline
        assert_eq!(buf.line_len(1), 5); // "world" without newline
    }

    #[test]
    fn test_line_len_out_of_bounds() {
        let buf = make_buf("hello\n");
        assert_eq!(buf.line_len(999), 0);
    }

    #[test]
    fn test_line_col_to_char() {
        let buf = make_buf("hello\nworld\n");
        assert_eq!(buf.line_col_to_char(0, 0), 0);
        assert_eq!(buf.line_col_to_char(0, 5), 5);
        assert_eq!(buf.line_col_to_char(1, 0), 6);
        assert_eq!(buf.line_col_to_char(1, 3), 9);
    }

    #[test]
    fn test_line_col_to_char_beyond_lines() {
        let buf = make_buf("ab\n");
        // Beyond line count should return len_chars
        assert_eq!(buf.line_col_to_char(999, 0), buf.content.len_chars());
    }

    #[test]
    fn test_insert_char() {
        let mut buf = make_buf("hello");
        buf.insert_char(0, 5, '!');
        assert_eq!(buf.content.to_string(), "hello!");
        assert!(buf.modified);
        assert!(buf.history.can_undo());
    }

    #[test]
    fn test_delete_char() {
        let mut buf = make_buf("hello!");
        buf.delete_char(0, 5);
        assert_eq!(buf.content.to_string(), "hello");
        assert!(buf.modified);
    }

    #[test]
    fn test_delete_char_newline() {
        let mut buf = make_buf("hello\nworld");
        buf.delete_char(0, 5); // delete the \n
        assert_eq!(buf.content.to_string(), "helloworld");
    }

    #[test]
    fn test_insert_str() {
        let mut buf = make_buf("hd");
        buf.insert_str(0, 1, "ello worl");
        assert_eq!(buf.content.to_string(), "hello world");
    }

    #[test]
    fn test_delete_range() {
        let mut buf = make_buf("hello world");
        buf.delete_range(0, 5, 0, 11);
        assert_eq!(buf.content.to_string(), "hello");
    }

    #[test]
    fn test_insert_newline() {
        let mut buf = make_buf("helloworld");
        buf.insert_newline(0, 5);
        assert_eq!(buf.content.to_string(), "hello\nworld");
    }

    #[test]
    fn test_filename() {
        let mut buf = Buffer::new();
        assert_eq!(buf.filename(), "[untitled]");
        buf.path = Some(PathBuf::from("/tmp/test.java"));
        assert_eq!(buf.filename(), "test.java");
    }

    #[test]
    fn test_to_string() {
        let buf = make_buf("hello world");
        assert_eq!(buf.to_string(), "hello world");
    }

    // ── Raw operations (no history) ─────────────────────────

    #[test]
    fn test_raw_insert_char() {
        let mut buf = make_buf("ab");
        buf.raw_insert_char(0, 1, 'X');
        assert_eq!(buf.content.to_string(), "aXb");
        assert!(buf.modified);
        assert!(!buf.history.can_undo()); // raw = no history
    }

    #[test]
    fn test_raw_delete_char() {
        let mut buf = make_buf("abc");
        buf.raw_delete_char(0, 1);
        assert_eq!(buf.content.to_string(), "ac");
    }

    #[test]
    fn test_raw_insert_str() {
        let mut buf = make_buf("ac");
        buf.raw_insert_str(0, 1, "bb");
        assert_eq!(buf.content.to_string(), "abbc");
    }

    #[test]
    fn test_raw_delete_range_by_chars() {
        let mut buf = make_buf("hello world");
        buf.raw_delete_range_by_chars(0, 5, 6);
        assert_eq!(buf.content.to_string(), "hello");
    }

    #[test]
    fn test_raw_delete_range_clamps() {
        let mut buf = make_buf("ab");
        // Try to delete 100 chars from position 0 — should clamp
        buf.raw_delete_range_by_chars(0, 0, 100);
        assert_eq!(buf.content.to_string(), "");
    }

    // ── History recording ───────────────────────────────────

    #[test]
    fn test_insert_char_records_history() {
        let mut buf = make_buf("a");
        buf.insert_char(0, 1, 'b');
        let op = buf.history.pop_undo().unwrap();
        assert_eq!(op.line, 0);
        assert_eq!(op.col, 1);
        match op.kind {
            crate::editor::history::EditKind::InsertChar { ch } => assert_eq!(ch, 'b'),
            _ => panic!("Expected InsertChar"),
        }
    }

    #[test]
    fn test_delete_char_records_history() {
        let mut buf = make_buf("ab");
        buf.delete_char(0, 0);
        let op = buf.history.pop_undo().unwrap();
        match op.kind {
            crate::editor::history::EditKind::DeleteChar { ch } => assert_eq!(ch, 'a'),
            _ => panic!("Expected DeleteChar"),
        }
    }

    #[test]
    fn test_insert_newline_records_history() {
        let mut buf = make_buf("ab");
        buf.insert_newline(0, 1);
        let op = buf.history.pop_undo().unwrap();
        match op.kind {
            crate::editor::history::EditKind::InsertNewline => {}
            _ => panic!("Expected InsertNewline"),
        }
    }

    // ── Breakpoints ─────────────────────────────────────────

    #[test]
    fn test_breakpoints() {
        let mut buf = Buffer::new();
        buf.breakpoints.insert(5);
        buf.breakpoints.insert(10);
        assert!(buf.breakpoints.contains(&5));
        assert!(buf.breakpoints.contains(&10));
        assert!(!buf.breakpoints.contains(&3));
        buf.breakpoints.remove(&5);
        assert!(!buf.breakpoints.contains(&5));
    }

    // ── Line out of bounds ──────────────────────────────────

    #[test]
    fn test_line_out_of_bounds_returns_last() {
        let buf = make_buf("hello\nworld");
        // Requesting beyond should return last line
        let line = buf.line(999);
        assert_eq!(line.to_string(), "world");
    }
}
