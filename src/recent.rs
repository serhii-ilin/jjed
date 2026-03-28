use std::path::{Path, PathBuf};

const MAX_ENTRIES: usize = 10;

fn config_dir() -> PathBuf {
    dirs_home()
        .join(".config")
        .join("jjed")
}

fn dirs_home() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/"))
}

pub fn recent_file_path() -> PathBuf {
    config_dir().join("recent.txt")
}

pub fn load() -> Vec<PathBuf> {
    let path = recent_file_path();
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    content
        .lines()
        .filter_map(|line| {
            let p = PathBuf::from(line.trim());
            if p.exists() {
                Some(p)
            } else {
                None
            }
        })
        .collect()
}

pub fn save(paths: &[PathBuf]) {
    let dir = config_dir();
    let _ = std::fs::create_dir_all(&dir);
    let content: String = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    let _ = std::fs::write(recent_file_path(), content);
}

pub fn add(paths: &mut Vec<PathBuf>, path: PathBuf) {
    let canonical = match canonicalize(&path) {
        Some(p) => p,
        None => path,
    };
    paths.retain(|p| canonicalize(p).as_ref() != Some(&canonical));
    paths.insert(0, canonical);
    paths.truncate(MAX_ENTRIES);
}

fn canonicalize(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok()
}
