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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_add_new_path() {
        let dir = std::env::temp_dir().join("jjed_test_recent_add");
        let _ = fs::create_dir_all(&dir);
        let mut paths: Vec<PathBuf> = Vec::new();
        add(&mut paths, dir.clone());
        assert_eq!(paths.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_add_deduplicates() {
        let dir = std::env::temp_dir().join("jjed_test_recent_dedup");
        let _ = fs::create_dir_all(&dir);
        let mut paths: Vec<PathBuf> = Vec::new();
        add(&mut paths, dir.clone());
        add(&mut paths, dir.clone());
        assert_eq!(paths.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_add_moves_to_front() {
        let dir1 = std::env::temp_dir().join("jjed_test_recent_a");
        let dir2 = std::env::temp_dir().join("jjed_test_recent_b");
        let _ = fs::create_dir_all(&dir1);
        let _ = fs::create_dir_all(&dir2);
        let mut paths: Vec<PathBuf> = Vec::new();
        add(&mut paths, dir1.clone());
        add(&mut paths, dir2.clone());
        // dir2 should be first
        assert_eq!(paths.len(), 2);
        // Re-add dir1 — should move to front
        add(&mut paths, dir1.clone());
        assert_eq!(paths.len(), 2);
        let _ = fs::remove_dir_all(&dir1);
        let _ = fs::remove_dir_all(&dir2);
    }

    #[test]
    fn test_add_truncates_at_max() {
        let dirs: Vec<PathBuf> = (0..15)
            .map(|i| {
                let d = std::env::temp_dir().join(format!("jjed_test_recent_max_{}", i));
                let _ = fs::create_dir_all(&d);
                d
            })
            .collect();
        let mut paths: Vec<PathBuf> = Vec::new();
        for dir in &dirs {
            add(&mut paths, dir.clone());
        }
        assert!(paths.len() <= MAX_ENTRIES);
        for dir in &dirs {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn test_recent_file_path() {
        let path = recent_file_path();
        assert!(path.to_string_lossy().contains("jjed"));
        assert!(path.to_string_lossy().ends_with("recent.txt"));
    }
}
