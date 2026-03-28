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
                if name.starts_with('.') || name == "target" || name == "build" || name == "node_modules" || name == ".git" {
                    continue;
                }

                let is_dir = path.is_dir();
                entries.push((name, path, is_dir));
            }
        }

        // Sort: directories first, then files, alphabetically within each group
        entries.sort_by(|a, b| {
            match (a.2, b.2) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
            }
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

                if name.starts_with('.') || name == "target" || name == "build" || name == "node_modules" || name == ".git" {
                    continue;
                }

                let is_dir = path.is_dir();
                raw.push((name, path, is_dir));
            }
        }

        raw.sort_by(|a, b| {
            match (a.2, b.2) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
            }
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
