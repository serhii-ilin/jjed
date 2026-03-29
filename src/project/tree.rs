use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct TreeEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub expanded: bool,
    pub depth: usize,
}

#[derive(Debug, Clone)]
pub struct FileTree {
    pub entries: Vec<TreeEntry>,
    #[allow(dead_code)]
    pub root: Option<PathBuf>,
}

impl FileTree {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            root: None,
        }
    }

    pub fn from_dir(dir: &Path) -> Self {
        let mut tree = Self {
            entries: Vec::new(),
            root: Some(dir.to_path_buf()),
        };
        tree.build_entries(dir, 0);
        tree
    }

    fn build_entries(&mut self, dir: &Path, depth: usize) {
        let mut entries: Vec<(String, PathBuf, bool)> = Vec::new();

        if let Ok(read_dir) = std::fs::read_dir(dir) {
            for entry in read_dir.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let path = entry.path();

                // Skip hidden files and common non-source dirs
                if name.starts_with('.')
                    || name == "target"
                    || name == "build"
                    || name == "node_modules"
                    || name == ".git"
                {
                    continue;
                }

                let is_dir = path.is_dir();
                entries.push((name, path, is_dir));
            }
        }

        // Sort: directories first, then files, alphabetically within each group
        entries.sort_by(|a, b| match (a.2, b.2) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
        });

        for (name, path, is_dir) in entries {
            self.entries.push(TreeEntry {
                name,
                path: path.clone(),
                is_dir,
                expanded: depth == 0, // Top-level dirs expanded
                depth,
            });

            // Recursively add children if directory and expanded
            if is_dir && depth == 0 {
                self.build_entries(&path, depth + 1);
            }
        }
    }

    pub fn toggle_expand(&mut self, idx: usize) {
        if idx >= self.entries.len() {
            return;
        }
        if !self.entries[idx].is_dir {
            return;
        }

        let was_expanded = self.entries[idx].expanded;
        self.entries[idx].expanded = !was_expanded;

        let dir_path = self.entries[idx].path.clone();
        let dir_depth = self.entries[idx].depth;

        if !was_expanded {
            // Expand: insert children after this entry
            let children = self.read_dir_entries(&dir_path, dir_depth + 1);
            let insert_pos = idx + 1;
            for (i, entry) in children.into_iter().enumerate() {
                self.entries.insert(insert_pos + i, entry);
            }
        } else {
            // Collapse: remove all entries that are children (deeper and after this entry)
            let mut remove_count = 0;
            for i in (idx + 1)..self.entries.len() {
                if self.entries[i].depth > dir_depth {
                    remove_count += 1;
                } else {
                    break;
                }
            }
            for _ in 0..remove_count {
                self.entries.remove(idx + 1);
            }
        }
    }

    fn read_dir_entries(&self, dir: &Path, depth: usize) -> Vec<TreeEntry> {
        let mut entries: Vec<TreeEntry> = Vec::new();
        let mut raw: Vec<(String, PathBuf, bool)> = Vec::new();

        if let Ok(read_dir) = std::fs::read_dir(dir) {
            for entry in read_dir.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let path = entry.path();

                if name.starts_with('.')
                    || name == "target"
                    || name == "build"
                    || name == "node_modules"
                    || name == ".git"
                {
                    continue;
                }

                let is_dir = path.is_dir();
                raw.push((name, path, is_dir));
            }
        }

        raw.sort_by(|a, b| match (a.2, b.2) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
        });

        for (name, path, is_dir) in raw {
            entries.push(TreeEntry {
                name,
                path,
                is_dir,
                expanded: false,
                depth,
            });
        }

        entries
    }

    #[allow(dead_code)]
    pub fn get_entry_path(&self, idx: usize) -> Option<&Path> {
        self.entries.get(idx).map(|e| e.path.as_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn make_test_tree_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jjed_test_tree_{}", name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_new_empty() {
        let tree = FileTree::new();
        assert!(tree.entries.is_empty());
        assert!(tree.root.is_none());
    }

    #[test]
    fn test_from_dir_basic() {
        let dir = make_test_tree_dir("basic");
        fs::write(dir.join("a.txt"), "hello").unwrap();
        fs::write(dir.join("b.txt"), "world").unwrap();

        let tree = FileTree::from_dir(&dir);
        assert!(tree.root.is_some());
        assert!(tree.entries.len() >= 2);
        let names: Vec<_> = tree.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"a.txt"));
        assert!(names.contains(&"b.txt"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_from_dir_skips_hidden() {
        let dir = make_test_tree_dir("hidden");
        fs::write(dir.join("visible.txt"), "ok").unwrap();
        fs::write(dir.join(".hidden"), "skip").unwrap();

        let tree = FileTree::from_dir(&dir);
        let names: Vec<_> = tree.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"visible.txt"));
        assert!(!names.contains(&".hidden"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_from_dir_skips_target() {
        let dir = make_test_tree_dir("target_skip");
        fs::create_dir_all(dir.join("target")).unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();

        let tree = FileTree::from_dir(&dir);
        let names: Vec<_> = tree.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(!names.contains(&"target"));
        assert!(names.contains(&"src"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_dirs_sorted_before_files() {
        let dir = make_test_tree_dir("sort_order");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("README.md"), "").unwrap();

        let tree = FileTree::from_dir(&dir);
        // Find the indices
        let src_idx = tree.entries.iter().position(|e| e.name == "src");
        let readme_idx = tree.entries.iter().position(|e| e.name == "README.md");
        assert!(src_idx.is_some() && readme_idx.is_some());
        assert!(src_idx.unwrap() < readme_idx.unwrap());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_toggle_expand() {
        let dir = make_test_tree_dir("toggle");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/inner.txt"), "").unwrap();
        fs::write(dir.join("root.txt"), "").unwrap();

        let mut tree = FileTree::from_dir(&dir);
        let sub_idx = tree.entries.iter().position(|e| e.name == "sub").unwrap();
        let initial_len = tree.entries.len();

        // Top-level dirs are auto-expanded, so collapse first
        if tree.entries[sub_idx].expanded {
            tree.toggle_expand(sub_idx);
            assert!(!tree.entries[sub_idx].expanded);
            assert!(tree.entries.len() < initial_len);
        }

        // Now expand
        tree.toggle_expand(sub_idx);
        assert!(tree.entries[sub_idx].expanded);
        let names: Vec<_> = tree.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"inner.txt"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_toggle_expand_file_noop() {
        let dir = make_test_tree_dir("toggle_file");
        fs::write(dir.join("file.txt"), "").unwrap();

        let mut tree = FileTree::from_dir(&dir);
        let file_idx = tree
            .entries
            .iter()
            .position(|e| e.name == "file.txt")
            .unwrap();
        let len_before = tree.entries.len();
        tree.toggle_expand(file_idx);
        assert_eq!(tree.entries.len(), len_before);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_toggle_expand_out_of_bounds() {
        let mut tree = FileTree::new();
        tree.toggle_expand(999); // should not panic
    }

    #[test]
    fn test_get_entry_path() {
        let dir = make_test_tree_dir("entry_path");
        fs::write(dir.join("test.txt"), "").unwrap();

        let tree = FileTree::from_dir(&dir);
        assert!(tree.get_entry_path(0).is_some());
        assert!(tree.get_entry_path(999).is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
