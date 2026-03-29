use std::path::Path;
use std::process::Command;

pub fn build_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("npm");
    cmd.arg("run").arg("build").current_dir(project_dir);
    cmd
}

pub fn test_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("npm");
    cmd.arg("test").current_dir(project_dir);
    cmd
}

pub fn run_cmd(project_dir: &Path) -> Command {
    let mut cmd = Command::new("npm");
    cmd.arg("start").current_dir(project_dir);
    cmd
}

pub fn list_goals(dir: &Path) -> Vec<(String, String)> {
    let package_json = dir.join("package.json");
    let mut goals = vec![
        ("npm install".to_string(), "npm install".to_string()),
        ("npm run build".to_string(), "npm run build".to_string()),
        ("npm start".to_string(), "npm start".to_string()),
        ("npm test".to_string(), "npm test".to_string()),
    ];
    if let Ok(content) = std::fs::read_to_string(&package_json) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(scripts) = json.get("scripts").and_then(|s| s.as_object()) {
                for key in scripts.keys() {
                    let label = format!("npm run {}", key);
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
        // Common node error format: file.js:line:col
        if let Some(rest) = line
            .split(".js:")
            .nth(1)
            .or_else(|| line.split(".ts:").nth(1))
        {
            let parts: Vec<&str> = rest.splitn(3, ':').collect();
            if let Some(line_num) = parts.first().and_then(|s| s.trim().parse::<usize>().ok()) {
                let msg = parts.get(2).unwrap_or(&"").to_string();
                diagnostics.push(crate::editor::buffer::Diagnostic {
                    line: line_num.saturating_sub(1),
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
        assert_eq!(cmd.get_program(), "npm");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["run", "build"]);
    }

    #[test]
    fn test_test_cmd() {
        let cmd = test_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "npm");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["test"]);
    }

    #[test]
    fn test_run_cmd() {
        let cmd = run_cmd(Path::new("/project"));
        assert_eq!(cmd.get_program(), "npm");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, &["start"]);
    }

    #[test]
    fn test_list_goals_no_package_json() {
        let goals = list_goals(Path::new("/nonexistent"));
        assert_eq!(goals.len(), 4);
        assert_eq!(goals[0].0, "npm install");
        assert_eq!(goals[1].0, "npm run build");
        assert_eq!(goals[2].0, "npm start");
        assert_eq!(goals[3].0, "npm test");
    }

    #[test]
    fn test_list_goals_with_package_json() {
        let dir = std::env::temp_dir().join("jjed_test_npm");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(
            dir.join("package.json"),
            r#"{"scripts": {"lint": "eslint .", "dev": "vite"}}"#,
        )
        .unwrap();
        let goals = list_goals(&dir);
        assert!(goals.len() >= 6); // 4 default + 2 from scripts
        let labels: Vec<_> = goals.iter().map(|(l, _)| l.as_str()).collect();
        assert!(labels.contains(&"npm run lint"));
        assert!(labels.contains(&"npm run dev"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_list_goals_deduplicates() {
        let dir = std::env::temp_dir().join("jjed_test_npm_dedup");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("package.json"), r#"{"scripts": {"build": "tsc"}}"#).unwrap();
        let goals = list_goals(&dir);
        // "npm run build" is already in defaults, shouldn't be duplicated
        let build_count = goals.iter().filter(|(l, _)| l == "npm run build").count();
        assert_eq!(build_count, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_parse_errors_js() {
        let output = "src/app.js:10:5: SyntaxError: unexpected token";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 9); // 0-based
    }

    #[test]
    fn test_parse_errors_ts() {
        let output = "src/index.ts:25:10: Type error";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 24);
    }

    #[test]
    fn test_parse_errors_no_match() {
        let output = "Build successful!";
        let diags = parse_errors(output);
        assert!(diags.is_empty());
    }

    #[test]
    fn test_parse_errors_multiple() {
        let output = "a.js:1:0: err1\nb.ts:2:0: err2\nok line";
        let diags = parse_errors(output);
        assert_eq!(diags.len(), 2);
    }
}
