use std::path::Path;
use std::process::Command;

/// Resolve the Gradle executable: use `./gradlew` when present, otherwise `gradle`.
pub fn gradle_cmd(project_dir: &Path) -> String {
    if project_dir.join("gradlew").exists() {
        "./gradlew".to_string()
    } else {
        "gradle".to_string()
    }
}

pub fn build_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new(gradle_cmd(project_dir));
    cmd.arg("build")
        .arg("-x")
        .arg("test")
        .current_dir(project_dir);
    cmd
}

pub fn test_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new(gradle_cmd(project_dir));
    cmd.arg("test").current_dir(project_dir);
    cmd
}

/// Default run command: uses bootRun (for Spring Boot).
pub fn run_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new(gradle_cmd(project_dir));
    cmd.arg("bootRun").current_dir(project_dir);
    cmd
}

/// Build a run command for a plain Gradle Java project using a temporary init script.
pub fn run_main_cmd(project_dir: &Path, main_class: &str) -> Command {
    let init_script = format!(
        r#"allprojects {{
    tasks.register('jjedRunMain', JavaExec) {{
        mainClass.set('{}')
        classpath = sourceSets.main.runtimeClasspath
    }}
}}
"#,
        main_class
    );
    let init_path = std::env::temp_dir().join("jjed-gradle-init.gradle");
    let _ = std::fs::write(&init_path, &init_script);

    let mut cmd = Command::new(gradle_cmd(project_dir));
    cmd.arg("jjedRunMain")
        .arg("--init-script")
        .arg(&init_path)
        .arg(format!("-PjjedMainClass={}", main_class))
        .current_dir(project_dir);
    cmd
}

/// Build a run command for a Spring Boot Gradle project.
#[allow(dead_code)]
pub fn run_spring_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new(gradle_cmd(project_dir));
    cmd.arg("bootRun").current_dir(project_dir);
    cmd
}

pub fn parse_errors(output: &str) -> Vec<crate::editor::buffer::Diagnostic> {
    let mut diagnostics = Vec::new();
    for line in output.lines() {
        // Gradle error format: e: /path/to/File.java:line: error message
        if (line.starts_with("e:") || line.contains("error:")) && line.contains(".java:") {
            if let Some(rest) = line.split(".java:").nth(1) {
                let parts: Vec<&str> = rest.splitn(2, ':').collect();
                let line_num = parts
                    .first()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gradle_cmd_with_wrapper() {
        let dir = std::env::temp_dir().join("jjed_test_gradle_wrapper");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("gradlew"), "#!/bin/sh").unwrap();
        assert_eq!(gradle_cmd(&dir), "./gradlew");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_gradle_cmd_without_wrapper() {
        let dir = std::env::temp_dir().join("jjed_test_gradle_no_wrapper");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(gradle_cmd(&dir), "gradle");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_build_cmd_no_wrapper() {
        let dir = std::env::temp_dir().join("jjed_test_build_no_wrapper");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cmd = build_cmd(&dir);
        assert_eq!(cmd.get_program(), "gradle");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["build", "-x", "test"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_test_cmd_no_wrapper() {
        let dir = std::env::temp_dir().join("jjed_test_test_no_wrapper");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cmd = test_cmd(&dir);
        assert_eq!(cmd.get_program(), "gradle");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_run_cmd_no_wrapper() {
        let dir = std::env::temp_dir().join("jjed_test_run_no_wrapper");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cmd = run_cmd(&dir);
        assert_eq!(cmd.get_program(), "gradle");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_run_main_cmd() {
        let dir = std::env::temp_dir().join("jjed_test_run_main");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cmd = run_main_cmd(&dir, "com.example.Main");
        let args: Vec<_> = cmd.get_args().collect();
        assert!(args
            .iter()
            .any(|a| a.to_string_lossy().contains("jjedRunMain")));
        assert!(args
            .iter()
            .any(|a| a.to_string_lossy().contains("com.example.Main")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_run_spring_cmd_no_wrapper() {
        let dir = std::env::temp_dir().join("jjed_test_spring_no_wrapper");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cmd = run_spring_cmd(&dir);
        assert_eq!(cmd.get_program(), "gradle");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["bootRun"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_parse_errors_basic() {
        let output = "e: /src/Main.java:10: some error";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 9);
    }

    #[test]
    fn test_parse_errors_error_colon() {
        let output = "some/Foo.java:5: error: something wrong";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 4);
    }

    #[test]
    fn test_parse_errors_no_match() {
        let output = "BUILD SUCCESSFUL";
        let diags = parse_errors(output);
        assert!(diags.is_empty());
    }
}
