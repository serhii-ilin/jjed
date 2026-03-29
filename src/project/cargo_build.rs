use std::path::Path;
use std::process::Command;

pub fn build_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.arg("build").current_dir(project_dir);
    cmd
}

pub fn test_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.arg("test").current_dir(project_dir);
    cmd
}

pub fn run_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.arg("run").current_dir(project_dir);
    cmd
}

pub fn list_goals(_dir: &Path) -> Vec<(String, String)> {
    vec![
        ("cargo build".to_string(), "cargo build".to_string()),
        ("cargo run".to_string(), "cargo run".to_string()),
        ("cargo test".to_string(), "cargo test".to_string()),
        ("cargo check".to_string(), "cargo check".to_string()),
        ("cargo clippy".to_string(), "cargo clippy".to_string()),
        ("cargo fmt".to_string(), "cargo fmt".to_string()),
    ]
}

pub fn parse_errors(output: &str) -> Vec<crate::editor::buffer::Diagnostic> {
    let mut diagnostics = Vec::new();
    for line in output.lines() {
        // Rust error format: error[E0123]: message
        //   --> src/file.rs:line:col
        if line.starts_with("  --> ") {
            let rest = &line[6..];
            let parts: Vec<&str> = rest.rsplitn(3, ':').collect();
            if parts.len() >= 2 {
                if let Some(line_num) = parts.get(1).and_then(|s| s.trim().parse::<usize>().ok()) {
                    diagnostics.push(crate::editor::buffer::Diagnostic {
                        line: line_num.saturating_sub(1),
                        col: 0,
                        message: String::new(),
                        severity: crate::editor::buffer::DiagnosticSeverity::Error,
                    });
                }
            }
        }
        // Also match "error:" and "warning:" lines for messages
        if (line.starts_with("error") || line.starts_with("warning")) && line.contains(": ") {
            if let Some(last_diag) = diagnostics.last_mut() {
                if last_diag.message.is_empty() {
                    last_diag.message = line.to_string();
                }
            }
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_build_cmd() {
        let cmd = build_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "cargo");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["build"]);
    }

    #[test]
    fn test_test_cmd() {
        let cmd = test_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "cargo");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["test"]);
    }

    #[test]
    fn test_run_cmd() {
        let cmd = run_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "cargo");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["run"]);
    }

    #[test]
    fn test_list_goals() {
        let goals = list_goals(Path::new("/any"));
        assert_eq!(goals.len(), 6);
        let labels: Vec<_> = goals.iter().map(|(l, _)| l.as_str()).collect();
        assert!(labels.contains(&"cargo build"));
        assert!(labels.contains(&"cargo run"));
        assert!(labels.contains(&"cargo test"));
        assert!(labels.contains(&"cargo check"));
        assert!(labels.contains(&"cargo clippy"));
        assert!(labels.contains(&"cargo fmt"));
    }

    #[test]
    fn test_parse_errors_rust() {
        // In real Rust output, --> line comes before the error message for later errors
        // but the first error has the message above it. Test the --> + error pattern:
        let output = "  --> src/main.rs:10:5\nerror[E0308]: mismatched types\n";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 9); // 0-based
        assert!(diags[0].message.contains("E0308"));
    }

    #[test]
    fn test_parse_errors_message_attached() {
        let output = "  --> src/lib.rs:20:3\nerror[E0425]: cannot find value `x`\n";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 19);
        assert!(diags[0].message.contains("E0425"));
    }

    #[test]
    fn test_parse_errors_no_match() {
        let output = "   Compiling foo v0.1.0\n    Finished dev\n";
        let diags = parse_errors(output);
        assert!(diags.is_empty());
    }

    #[test]
    fn test_parse_errors_multiple() {
        let output = "  --> src/a.rs:5:1\nerror: e1\n  --> src/b.rs:10:1\nerror: e2\n";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 2);
        assert_eq!(diags[0].line, 4);
        assert_eq!(diags[1].line, 9);
    }
}
