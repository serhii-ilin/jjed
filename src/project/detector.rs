use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ProjectInfo {
    pub name: String,
    pub root_dir: PathBuf,
    pub build_system: BuildSystem,
    #[allow(dead_code)]
    pub is_spring_boot: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildSystem {
    Maven,
    Gradle,
    Cargo,
    Npm,
    Make,
    None,
}

impl BuildSystem {
    pub fn as_str(&self) -> &'static str {
        match self {
            BuildSystem::Maven => "Maven",
            BuildSystem::Gradle => "Gradle",
            BuildSystem::Cargo => "Cargo",
            BuildSystem::Npm => "npm",
            BuildSystem::Make => "Make",
            BuildSystem::None => "Folder",
        }
    }
}

pub fn detect_project(dir: &Path) -> Option<ProjectInfo> {
    if !dir.is_dir() {
        return None;
    }

    // Try Maven
    let pom = dir.join("pom.xml");
    if pom.exists() {
        let is_spring = is_spring_boot_pom(&pom);
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project")
            .to_string();
        return Some(ProjectInfo {
            name,
            root_dir: dir.to_path_buf(),
            build_system: BuildSystem::Maven,
            is_spring_boot: is_spring,
        });
    }

    // Try Gradle: build.gradle(.kts), settings.gradle(.kts), or gradle wrapper
    let gradle_build = dir.join("build.gradle");
    let gradle_kts = dir.join("build.gradle.kts");
    let settings_gradle = dir.join("settings.gradle");
    let settings_kts = dir.join("settings.gradle.kts");
    let gradlew = dir.join("gradlew");
    let gradlew_bat = dir.join("gradlew.bat");

    if gradle_build.exists()
        || gradle_kts.exists()
        || settings_gradle.exists()
        || settings_kts.exists()
        || gradlew.exists()
        || gradlew_bat.exists()
    {
        let gradle_file = if gradle_kts.exists() {
            &gradle_kts
        } else if gradle_build.exists() {
            &gradle_build
        } else {
            // No build script to check for Spring — use any settings file as fallback
            if settings_kts.exists() {
                &settings_kts
            } else {
                &settings_gradle
            }
        };
        let is_spring = is_spring_boot_gradle(gradle_file);
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project")
            .to_string();
        return Some(ProjectInfo {
            name,
            root_dir: dir.to_path_buf(),
            build_system: BuildSystem::Gradle,
            is_spring_boot: is_spring,
        });
    }

    // Try Cargo
    let cargo_toml = dir.join("Cargo.toml");
    if cargo_toml.exists() {
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project")
            .to_string();
        return Some(ProjectInfo {
            name,
            root_dir: dir.to_path_buf(),
            build_system: BuildSystem::Cargo,
            is_spring_boot: false,
        });
    }

    // Try npm
    let package_json = dir.join("package.json");
    if package_json.exists() {
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project")
            .to_string();
        return Some(ProjectInfo {
            name,
            root_dir: dir.to_path_buf(),
            build_system: BuildSystem::Npm,
            is_spring_boot: false,
        });
    }

    // Try Make
    let makefile = dir.join("Makefile");
    let gnumakefile = dir.join("GNUmakefile");
    if makefile.exists() || gnumakefile.exists() {
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project")
            .to_string();
        return Some(ProjectInfo {
            name,
            root_dir: dir.to_path_buf(),
            build_system: BuildSystem::Make,
            is_spring_boot: false,
        });
    }

    // Plain folder — still return project info
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("project")
        .to_string();
    Some(ProjectInfo {
        name,
        root_dir: dir.to_path_buf(),
        build_system: BuildSystem::None,
        is_spring_boot: false,
    })
}

fn is_spring_boot_pom(pom_path: &Path) -> bool {
    let content = std::fs::read_to_string(pom_path).unwrap_or_default();
    content.contains("spring-boot") || content.contains("springframework.boot")
}

fn is_spring_boot_gradle(gradle_path: &Path) -> bool {
    let content = std::fs::read_to_string(gradle_path).unwrap_or_default();
    content.contains("spring-boot")
        || content.contains("springframework.boot")
        || content.contains("org.springframework.boot")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn make_test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jjed_test_detector_{}", name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_detect_non_dir() {
        assert!(detect_project(Path::new("/nonexistent_xyz_123")).is_none());
    }

    #[test]
    fn test_detect_maven() {
        let dir = make_test_dir("maven");
        fs::write(dir.join("pom.xml"), "<project></project>").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Maven);
        assert!(!info.is_spring_boot);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_maven_spring_boot() {
        let dir = make_test_dir("maven_spring");
        fs::write(
            dir.join("pom.xml"),
            "<project>spring-boot-starter</project>",
        )
        .unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Maven);
        assert!(info.is_spring_boot);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_gradle() {
        let dir = make_test_dir("gradle");
        fs::write(dir.join("build.gradle"), "apply plugin: 'java'").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Gradle);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_gradle_kts() {
        let dir = make_test_dir("gradle_kts");
        fs::write(dir.join("build.gradle.kts"), "plugins { java }").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Gradle);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_gradle_wrapper() {
        let dir = make_test_dir("gradle_wrapper");
        fs::write(dir.join("gradlew"), "#!/bin/sh").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Gradle);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_cargo() {
        let dir = make_test_dir("cargo");
        fs::write(dir.join("Cargo.toml"), "[package]\nname = \"test\"").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Cargo);
        assert!(!info.is_spring_boot);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_npm() {
        let dir = make_test_dir("npm");
        fs::write(dir.join("package.json"), "{}").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Npm);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_make() {
        let dir = make_test_dir("make");
        fs::write(dir.join("Makefile"), "all:\n\techo ok").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Make);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_gnumakefile() {
        let dir = make_test_dir("gnumake");
        fs::write(dir.join("GNUmakefile"), "all:\n\techo ok").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Make);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_empty_dir() {
        let dir = make_test_dir("empty");
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_priority_maven_over_gradle() {
        let dir = make_test_dir("priority");
        fs::write(dir.join("pom.xml"), "<project/>").unwrap();
        fs::write(dir.join("build.gradle"), "").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Maven);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_priority_cargo_over_npm() {
        let dir = make_test_dir("priority_cargo");
        fs::write(dir.join("Cargo.toml"), "[package]").unwrap();
        fs::write(dir.join("package.json"), "{}").unwrap();
        let info = detect_project(&dir).unwrap();
        assert_eq!(info.build_system, BuildSystem::Cargo);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_project_name_from_dir() {
        let dir = make_test_dir("myproject");
        let info = detect_project(&dir).unwrap();
        assert!(info.name.contains("myproject"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_build_system_as_str() {
        assert_eq!(BuildSystem::Maven.as_str(), "Maven");
        assert_eq!(BuildSystem::Gradle.as_str(), "Gradle");
        assert_eq!(BuildSystem::Cargo.as_str(), "Cargo");
        assert_eq!(BuildSystem::Npm.as_str(), "npm");
        assert_eq!(BuildSystem::Make.as_str(), "Make");
        assert_eq!(BuildSystem::None.as_str(), "Folder");
    }
}
