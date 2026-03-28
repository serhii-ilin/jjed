use std::path::Path;
use std::process::Command;

pub fn build_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("./gradlew");
    cmd.arg("build")
        .arg("-x")
        .arg("test")
        .current_dir(project_dir);
    cmd
}

pub fn test_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("./gradlew");
    cmd.arg("test")
        .current_dir(project_dir);
    cmd
}

pub fn run_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("./gradlew");
    cmd.arg("bootRun")
        .current_dir(project_dir);
    cmd
}

pub fn parse_errors(output: &str) -> Vec<crate::editor::buffer::Diagnostic> {
    let mut diagnostics = Vec::new();
    for line in output.lines() {
        // Gradle error format: e: /path/to/File.java:line: error message
        if (line.starts_with("e:") || line.contains("error:")) && line.contains(".java:") {
            if let Some(rest) = line.split(".java:").nth(1) {
                let parts: Vec<&str> = rest.splitn(2, ':').collect();
                let line_num = parts.first()
                    .and_then(|s| s.trim().parse::<usize>().ok())
                    .unwrap_or(1)
                    .saturating_sub(1);
                let msg = parts.get(1).unwrap_or(&"").to_string();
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
