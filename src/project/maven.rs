use std::path::Path;
use std::process::Command;

pub fn build_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("mvn");
    cmd.arg("compile").current_dir(project_dir);
    cmd
}

pub fn test_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("mvn");
    cmd.arg("test").current_dir(project_dir);
    cmd
}

/// Build a run command for a Maven project.
/// For Spring Boot projects, use `mvn spring-boot:run`.
/// For plain Java projects with a known main class, use `mvn exec:java`.
pub fn run_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("mvn");
    cmd.arg("spring-boot:run").current_dir(project_dir);
    cmd
}

/// Build a run command for a plain Maven Java project using exec:java.
pub fn run_main_cmd(project_dir: &Path, main_class: &str) -> Command {
    let mut cmd = Command::new("mvn");
    cmd.arg("-q")
        .arg("-DskipTests")
        .arg("exec:java")
        .arg(format!("-Dexec.mainClass={}", main_class))
        .current_dir(project_dir);
    cmd
}

/// Build a run command for a Spring Boot Maven project.
#[allow(dead_code)]
pub fn run_spring_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("mvn");
    cmd.arg("spring-boot:run").current_dir(project_dir);
    cmd
}

pub fn parse_errors(output: &str) -> Vec<crate::editor::buffer::Diagnostic> {
    let mut diagnostics = Vec::new();
    for line in output.lines() {
        // Maven error format: [ERROR] /path/to/File.java:[line,col] error message
        if line.contains("[ERROR]") && line.contains(".java:") {
            if let Some(rest) = line.split(".java:").nth(1) {
                let parts: Vec<&str> = rest.splitn(4, &['[', ',', ']'][..]).collect();
                // rest = "[10,5] msg" -> parts = ["", "10", "5", " msg"]
                let line_num = parts
                    .get(1)
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(1)
                    .saturating_sub(1);
                let msg = parts.get(3).unwrap_or(&"").to_string();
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_build_cmd() {
        let cmd = build_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "mvn");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["compile"]);
    }

    #[test]
    fn test_test_cmd() {
        let cmd = test_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "mvn");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["test"]);
    }

    #[test]
    fn test_run_cmd() {
        let cmd = run_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "mvn");
        let args: Vec<_> = cmd.get_args().collect();
        assert!(args
            .iter()
            .any(|a| a.to_string_lossy().contains("spring-boot:run")));
    }

    #[test]
    fn test_run_main_cmd() {
        let cmd = run_main_cmd(Path::new("/project"), "com.example.Main");
        assert_eq!(cmd.get_program(), "mvn");
        let args: Vec<_> = cmd.get_args().collect();
        assert!(args
            .iter()
            .any(|a| a.to_string_lossy().contains("exec:java")));
        assert!(args.iter().any(|a| a
            .to_string_lossy()
            .contains("exec.mainClass=com.example.Main")));
    }

    #[test]
    fn test_run_spring_cmd() {
        let cmd = run_spring_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "mvn");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["spring-boot:run"]);
    }

    #[test]
    fn test_parse_errors_basic() {
        let output = "[ERROR] /src/Main.java:[10,5] cannot find symbol";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 9); // 0-based
        assert!(diags[0].message.contains("cannot find symbol"));
    }

    #[test]
    fn test_parse_errors_no_match() {
        let output = "[INFO] BUILD SUCCESS";
        let diags = parse_errors(output);
        assert!(diags.is_empty());
    }

    #[test]
    fn test_parse_errors_multiple() {
        let output = "[ERROR] /a/B.java:[1,0] e1\n[ERROR] /a/C.java:[5,0] e2\n";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 2);
    }
}
