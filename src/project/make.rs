use std::path::Path;
use std::process::Command;

pub fn build_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("make");
    cmd.current_dir(project_dir);
    cmd
}

pub fn test_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("make");
    cmd.arg("test").current_dir(project_dir);
    cmd
}

pub fn run_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("make");
    cmd.arg("run").current_dir(project_dir);
    cmd
}

pub fn list_goals(dir: &Path) -> Vec<(String, String)> {
    let mut goals = vec![
        ("make".to_string(), "make".to_string()),
        ("make clean".to_string(), "make clean".to_string()),
        ("make run".to_string(), "make run".to_string()),
        ("make test".to_string(), "make test".to_string()),
    ];
    // Parse Makefile for additional targets
    let makefile = dir.join("Makefile");
    if let Ok(content) = std::fs::read_to_string(&makefile) {
        for line in content.lines() {
            if let Some(target) = line.strip_suffix(':').or_else(|| {
                line.split(':').next().filter(|t| {
                    !t.contains(' ')
                        && !t.contains('\t')
                        && !t.starts_with('.')
                        && !t.starts_with('#')
                        && !t.is_empty()
                })
            }) {
                let target = target.trim();
                if !target.is_empty() && !target.starts_with('.') && !target.starts_with('#') {
                    let label = format!("make {}", target);
                    if !goals.iter().any(|(l, _)| l == &label) {
                        goals.push((label.clone(), label));
                    }
                }
            }
        }
    }
    goals
}

pub fn parse_errors(output: &str) -> Vec<crate::editor::buffer::Diagnostic> {
    let mut diagnostics = Vec::new();
    for line in output.lines() {
        // GCC/clang format: file.c:line:col: error: message
        if line.contains(": error:") || line.contains(": warning:") {
            let parts: Vec<&str> = line.splitn(4, ':').collect();
            if parts.len() >= 4 {
                if let Some(line_num) = parts.get(1).and_then(|s| s.trim().parse::<usize>().ok()) {
                    let msg = parts[3..].join(":");
                    diagnostics.push(crate::editor::buffer::Diagnostic {
                        line: line_num.saturating_sub(1),
                        col: 0,
                        message: msg.trim().to_string(),
                        severity: crate::editor::buffer::DiagnosticSeverity::Error,
                    });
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
        assert_eq!(cmd.get_program(), "make");
        let args: Vec<_> = cmd.get_args().collect();
        assert!(args.is_empty());
    }

    #[test]
    fn test_test_cmd() {
        let cmd = test_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "make");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["test"]);
    }

    #[test]
    fn test_run_cmd() {
        let cmd = run_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "make");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["run"]);
    }

    #[test]
    fn test_list_goals_no_makefile() {
        let goals = list_goals(Path::new("/nonexistent"));
        assert_eq!(goals.len(), 4);
        assert_eq!(goals[0].0, "make");
        assert_eq!(goals[1].0, "make clean");
        assert_eq!(goals[2].0, "make run");
        assert_eq!(goals[3].0, "make test");
    }

    #[test]
    fn test_list_goals_with_makefile() {
        let dir = std::env::temp_dir().join("jjed_test_make");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(
            dir.join("Makefile"),
            "all:\n\techo all\n\nlint:\n\techo lint\n\n.PHONY: all lint\n",
        )
        .unwrap();
        let goals = list_goals(&dir);
        let labels: Vec<_> = goals.iter().map(|(l, _)| l.as_str()).collect();
        assert!(labels.contains(&"make all"));
        assert!(labels.contains(&"make lint"));
        // .PHONY should be filtered out (starts with '.')
        assert!(!labels.contains(&"make .PHONY"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_parse_errors_gcc() {
        let output = "main.c:10:5: error: expected ';' after expression";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 9);
        assert!(diags[0].message.contains("error"));
    }

    #[test]
    fn test_parse_errors_warning() {
        let output = "util.c:20:3: warning: unused variable 'x'";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 19);
    }

    #[test]
    fn test_parse_errors_no_match() {
        let output = "make: Nothing to be done for 'all'.";
        let diags = parse_errors(output);
        assert!(diags.is_empty());
    }

    #[test]
    fn test_parse_errors_multiple() {
        let output = "a.c:1:0: error: e1\nb.c:2:0: error: e2\n";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 2);
    }
}
