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
    None,
}

impl BuildSystem {
    pub fn as_str(&self) -> &'static str {
        match self {
            BuildSystem::Maven => "Maven",
            BuildSystem::Gradle => "Gradle",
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
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("project").to_string();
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

    if gradle_build.exists() || gradle_kts.exists()
        || settings_gradle.exists() || settings_kts.exists()
        || gradlew.exists() || gradlew_bat.exists()
    {
        let gradle_file = if gradle_kts.exists() {
            &gradle_kts
        } else if gradle_build.exists() {
            &gradle_build
        } else {
            // No build script to check for Spring — use any settings file as fallback
            if settings_kts.exists() { &settings_kts } else { &settings_gradle }
        };
        let is_spring = is_spring_boot_gradle(gradle_file);
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("project").to_string();
        return Some(ProjectInfo {
            name,
            root_dir: dir.to_path_buf(),
            build_system: BuildSystem::Gradle,
            is_spring_boot: is_spring,
        });
    }

    // Plain folder — still return project info
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("project").to_string();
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
    content.contains("spring-boot") || content.contains("springframework.boot")
        || content.contains("org.springframework.boot")
}
