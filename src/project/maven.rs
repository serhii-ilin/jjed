use std::path::Path;
use std::process::Command;

pub fn build_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("mvn");
    cmd.arg("compile")
        .current_dir(project_dir);
    cmd
}

pub fn test_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("mvn");
    cmd.arg("test")
        .current_dir(project_dir);
    cmd
}

pub fn run_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("mvn");
    cmd.arg("spring-boot:run")
        .current_dir(project_dir);
    cmd
}

pub fn parse_errors(output: &str) -> Vec<crate::editor::buffer::Diagnostic> {
    let mut diagnostics = Vec::new();
    for line in output.lines() {
        // Maven error format: [ERROR] /path/to/File.java:[line,col] error message
        if line.contains("[ERROR]") && line.contains(".java:") {
            if let Some(rest) = line.split(".java:").nth(1) {
                let parts: Vec<&str> = rest.splitn(3, &['[', ',', ']'][..]).collect();
                let line_num = parts.first()
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(1)
                    .saturating_sub(1);
                let msg = parts.get(2).unwrap_or(&"").to_string();
                diagnostics.push(crate::editor::buffer::Diagnostic {
                    line: line_num,
                    col: 0,
                    message: msg.trim().to_string(),
                    severity: crate::editor::buffer::DiagnosticSeverity::Error,
                });
            }
        }
    }
    diagnostics
}
