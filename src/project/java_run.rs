use std::path::{Path, PathBuf};

/// A discovered runnable Java main class.
#[derive(Debug, Clone)]
pub struct MainClass {
    pub fqn: String,
    pub source_file: PathBuf,
}

/// Scan project Java sources under `src/main/java` and parse with tree-sitter
/// to find classes with `public static void main(String[] args)` or
/// `public static void main(String... args)`.
///
/// Excludes test sources (`src/test/`) and build directories.
pub fn discover_main_classes(project_dir: &Path) -> Vec<MainClass> {
    let mut results = Vec::new();
    let src_main_java = project_dir.join("src").join("main").join("java");
    if src_main_java.is_dir() {
        walk_java_dir(&src_main_java, project_dir, &mut results);
    }
    results
}

fn walk_java_dir(dir: &Path, project_dir: &Path, results: &mut Vec<MainClass>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            // Skip test/build directories
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name == "test" || name == "build" || name == "target" || name == ".git" {
                    continue;
                }
            }
            if path.is_dir() {
                walk_java_dir(&path, project_dir, results);
            } else if path.extension().and_then(|e| e.to_str()) == Some("java") {
                if let Some(fqn) = parse_java_main(&path, project_dir) {
                    results.push(MainClass {
                        fqn,
                        source_file: path,
                    });
                }
            }
        }
    }
}

/// Parse a single Java file and check if it declares a `public static void main`
/// method. Returns the fully qualified class name if found.
fn parse_java_main(file_path: &Path, _src_root: &Path) -> Option<String> {
    let source = std::fs::read_to_string(file_path).ok()?;

    // Quick check: must contain "public static void main" pattern
    if !source.contains("public static void main") {
        return None;
    }

    // Extract package name
    let package_name = source
        .lines()
        .find_map(|line| {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("package ") {
                Some(rest.strip_suffix(';').unwrap_or(rest).trim().to_string())
            } else {
                None
            }
        });

    // Extract public class name
    let class_name = source
        .lines()
        .find_map(|line| {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("public class ") {
                rest.split_whitespace().next().map(|s| {
                    s.trim_end_matches('{').to_string()
                })
            } else {
                None
            }
        })?;

    match package_name {
        Some(pkg) => Some(format!("{}.{}", pkg, class_name)),
        None => Some(class_name),
    }
}

/// Check if a Gradle project has a gradlew wrapper.
#[allow(dead_code)]
pub fn has_gradlew(project_dir: &Path) -> bool {
    project_dir.join("gradlew").exists()
}

/// Resolve the Gradle command: use ./gradlew when present, otherwise `gradle`.
#[allow(dead_code)]
pub fn gradle_cmd(project_dir: &Path) -> String {
    if has_gradlew(project_dir) {
        "./gradlew".to_string()
    } else {
        "gradle".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn make_test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jjed_test_javarun_{}", name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_discover_no_java_dir() {
        let dir = make_test_dir("no_java");
        let mains = discover_main_classes(&dir);
        assert!(mains.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_discover_simple_main() {
        let dir = make_test_dir("simple");
        let java_dir = dir.join("src/main/java");
        fs::create_dir_all(&java_dir).unwrap();
        fs::write(
            java_dir.join("Main.java"),
            "public class Main {\n    public static void main(String[] args) {\n        System.out.println(\"hi\");\n    }\n}\n",
        ).unwrap();
        let mains = discover_main_classes(&dir);
        assert_eq!(mains.len(), 1);
        assert_eq!(mains[0].fqn, "Main");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_discover_packaged_main() {
        let dir = make_test_dir("packaged");
        let java_dir = dir.join("src/main/java/com/example");
        fs::create_dir_all(&java_dir).unwrap();
        fs::write(
            java_dir.join("App.java"),
            "package com.example;\npublic class App {\n    public static void main(String[] args) {}\n}\n",
        ).unwrap();
        let mains = discover_main_classes(&dir);
        assert_eq!(mains.len(), 1);
        assert_eq!(mains[0].fqn, "com.example.App");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_discover_varargs_main() {
        let dir = make_test_dir("varargs");
        let java_dir = dir.join("src/main/java");
        fs::create_dir_all(&java_dir).unwrap();
        fs::write(
            java_dir.join("VarMain.java"),
            "public class VarMain {\n    public static void main(String... args) {}\n}\n",
        ).unwrap();
        let mains = discover_main_classes(&dir);
        assert_eq!(mains.len(), 1);
        assert_eq!(mains[0].fqn, "VarMain");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_discover_no_main_class() {
        let dir = make_test_dir("nomain");
        let java_dir = dir.join("src/main/java");
        fs::create_dir_all(&java_dir).unwrap();
        fs::write(
            java_dir.join("Helper.java"),
            "public class Helper {\n    public void run() {}\n}\n",
        ).unwrap();
        let mains = discover_main_classes(&dir);
        assert!(mains.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_discover_multiple_mains() {
        let dir = make_test_dir("multi");
        let java_dir = dir.join("src/main/java");
        fs::create_dir_all(&java_dir).unwrap();
        fs::write(
            java_dir.join("A.java"),
            "public class A { public static void main(String[] args) {} }\n",
        ).unwrap();
        fs::write(
            java_dir.join("B.java"),
            "public class B { public static void main(String[] args) {} }\n",
        ).unwrap();
        let mains = discover_main_classes(&dir);
        assert_eq!(mains.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_discover_excludes_test_dirs() {
        let dir = make_test_dir("exclude_test");
        let main_dir = dir.join("src/main/java");
        let test_dir = dir.join("src/test/java");
        fs::create_dir_all(&main_dir).unwrap();
        fs::create_dir_all(&test_dir).unwrap();
        fs::write(
            main_dir.join("Main.java"),
            "public class Main { public static void main(String[] args) {} }\n",
        ).unwrap();
        fs::write(
            test_dir.join("TestMain.java"),
            "public class TestMain { public static void main(String[] args) {} }\n",
        ).unwrap();
        let mains = discover_main_classes(&dir);
        assert_eq!(mains.len(), 1);
        assert_eq!(mains[0].fqn, "Main");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_has_gradlew_true() {
        let dir = make_test_dir("has_wrapper");
        fs::write(dir.join("gradlew"), "#!/bin/sh").unwrap();
        assert!(has_gradlew(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_has_gradlew_false() {
        let dir = make_test_dir("no_wrapper");
        assert!(!has_gradlew(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_gradle_cmd_with_wrapper() {
        let dir = make_test_dir("cmd_wrapper");
        fs::write(dir.join("gradlew"), "#!/bin/sh").unwrap();
        assert_eq!(gradle_cmd(&dir), "./gradlew");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_gradle_cmd_without_wrapper() {
        let dir = make_test_dir("cmd_no_wrapper");
        assert_eq!(gradle_cmd(&dir), "gradle");
        let _ = fs::remove_dir_all(&dir);
    }
}
