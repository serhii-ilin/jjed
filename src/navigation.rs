use std::path::{Path, PathBuf};

use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use tree_sitter::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationScope {
    File,
    Class,
    Member,
}

#[derive(Debug, Clone)]
pub struct NavigationItem {
    pub label: String,
    pub detail: String,
    pub path: PathBuf,
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, Default)]
pub struct NavigationIndex {
    pub files: Vec<NavigationItem>,
    pub classes: Vec<NavigationItem>,
    pub members: Vec<NavigationItem>,
}

impl NavigationIndex {
    pub fn build(root: &Path) -> Self {
        let mut index = Self::default();
        build_dir(root, root, &mut index);
        index.files.sort_by(|a, b| a.label.cmp(&b.label));
        index
            .classes
            .sort_by(|a, b| a.label.cmp(&b.label).then(a.detail.cmp(&b.detail)));
        index
            .members
            .sort_by(|a, b| a.label.cmp(&b.label).then(a.detail.cmp(&b.detail)));
        index
    }

    pub fn search(&self, scope: NavigationScope, query: &str, limit: usize) -> Vec<NavigationItem> {
        let items = match scope {
            NavigationScope::File => &self.files,
            NavigationScope::Class => &self.classes,
            NavigationScope::Member => &self.members,
        };

        let trimmed = query.trim();
        if trimmed.is_empty() {
            return items.iter().take(limit).cloned().collect();
        }

        let matcher = SkimMatcherV2::default().ignore_case();
        let mut scored: Vec<(i64, usize)> = items
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| {
                let haystack = format!("{} {}", item.label, item.detail);
                matcher
                    .fuzzy_match(&haystack, trimmed)
                    .map(|score| (score, idx))
            })
            .collect();

        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| items[a.1].label.cmp(&items[b.1].label))
                .then_with(|| items[a.1].detail.cmp(&items[b.1].detail))
        });

        scored
            .into_iter()
            .take(limit)
            .map(|(_, idx)| items[idx].clone())
            .collect()
    }
}

fn build_dir(root: &Path, dir: &Path, index: &mut NavigationIndex) {
    let mut entries: Vec<std::fs::DirEntry> = match std::fs::read_dir(dir) {
        Ok(read_dir) => read_dir.flatten().collect(),
        Err(_) => return,
    };
    entries.sort_by_key(|entry| {
        entry
            .file_name()
            .to_string_lossy()
            .to_string()
            .to_lowercase()
    });

    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if skip_name(&name) {
            continue;
        }

        if path.is_dir() {
            build_dir(root, &path, index);
            continue;
        }

        let relative = path
            .strip_prefix(root)
            .unwrap_or(path.as_path())
            .to_string_lossy()
            .replace('\\', "/");

        index.files.push(NavigationItem {
            label: name.clone(),
            detail: relative.clone(),
            path: path.clone(),
            line: 0,
            col: 0,
        });

        if name.ends_with(".java") {
            collect_java_items(root, &path, index);
        }
    }
}

fn collect_java_items(root: &Path, path: &Path, index: &mut NavigationIndex) {
    let Ok(source) = std::fs::read_to_string(path) else {
        return;
    };
    let Some(tree) = crate::editor::syntax::parse_java(&source) else {
        return;
    };

    collect_symbols(root, path, &source, tree.root_node(), None, index);
}

fn collect_symbols(
    root: &Path,
    path: &Path,
    source: &str,
    node: Node<'_>,
    current_container: Option<String>,
    index: &mut NavigationIndex,
) {
    match node.kind() {
        "class_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                let name = node_text(name_node, source);
                let item = make_item(root, path, &name, source, name_node);
                index.classes.push(item);

                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    collect_symbols(root, path, source, child, Some(name.clone()), index);
                }
                return;
            }
        }
        "method_declaration" | "constructor_declaration" => {
            if let Some(name_node) = node.child_by_field_name("name") {
                let name = node_text(name_node, source);
                let label = if let Some(container) = &current_container {
                    format!("{container}.{name}()")
                } else {
                    format!("{name}()")
                };
                index
                    .members
                    .push(make_item(root, path, &label, source, name_node));
            }
        }
        "field_declaration" => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "variable_declarator" {
                    if let Some(name_node) = child.child_by_field_name("name") {
                        let name = node_text(name_node, source);
                        let label = if let Some(container) = &current_container {
                            format!("{container}.{name}")
                        } else {
                            name
                        };
                        index
                            .members
                            .push(make_item(root, path, &label, source, name_node));
                    }
                }
            }
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_symbols(root, path, source, child, current_container.clone(), index);
    }
}

fn make_item(
    root: &Path,
    path: &Path,
    label: &str,
    source: &str,
    node: Node<'_>,
) -> NavigationItem {
    let relative = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let pos = node.start_position();
    let line_text = source.lines().nth(pos.row).unwrap_or_default().trim();

    NavigationItem {
        label: label.to_string(),
        detail: format!("{relative}:{}  {line_text}", pos.row + 1),
        path: path.to_path_buf(),
        line: pos.row,
        col: pos.column,
    }
}

fn node_text(node: Node<'_>, source: &str) -> String {
    source
        .get(node.byte_range())
        .unwrap_or_default()
        .to_string()
}

fn skip_name(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "target" | "build" | "node_modules" | ".git")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_skip_name() {
        assert!(skip_name(".git"));
        assert!(skip_name(".hidden"));
        assert!(skip_name("target"));
        assert!(skip_name("build"));
        assert!(skip_name("node_modules"));
        assert!(!skip_name("src"));
        assert!(!skip_name("main.java"));
    }

    #[test]
    fn test_navigation_index_default() {
        let idx = NavigationIndex::default();
        assert!(idx.files.is_empty());
        assert!(idx.classes.is_empty());
        assert!(idx.members.is_empty());
    }

    #[test]
    fn test_navigation_scope_variants() {
        // Ensure all variants exist
        let _f = NavigationScope::File;
        let _c = NavigationScope::Class;
        let _m = NavigationScope::Member;
    }

    #[test]
    fn test_build_from_dir() {
        let dir = std::env::temp_dir().join("jjed_test_nav");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("src/Main.java"),
            "public class Main { void run() {} }",
        )
        .unwrap();
        fs::write(dir.join("src/util.txt"), "text file").unwrap();

        let idx = NavigationIndex::build(&dir);
        // Should have at least 2 files (Main.java and util.txt) + src dir
        assert!(!idx.files.is_empty());
        let file_names: Vec<_> = idx.files.iter().map(|f| f.label.as_str()).collect();
        assert!(file_names.contains(&"Main.java"));
        assert!(file_names.contains(&"util.txt"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_build_skips_hidden() {
        let dir = std::env::temp_dir().join("jjed_test_nav_hidden");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("visible.txt"), "ok").unwrap();
        fs::write(dir.join(".hidden"), "skip").unwrap();

        let idx = NavigationIndex::build(&dir);
        let file_names: Vec<_> = idx.files.iter().map(|f| f.label.as_str()).collect();
        assert!(file_names.contains(&"visible.txt"));
        assert!(!file_names.contains(&".hidden"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_search_empty_query_returns_all() {
        let mut idx = NavigationIndex::default();
        idx.files.push(NavigationItem {
            label: "a.txt".to_string(),
            detail: "a.txt".to_string(),
            path: PathBuf::from("a.txt"),
            line: 0,
            col: 0,
        });
        idx.files.push(NavigationItem {
            label: "b.txt".to_string(),
            detail: "b.txt".to_string(),
            path: PathBuf::from("b.txt"),
            line: 0,
            col: 0,
        });
        let results = idx.search(NavigationScope::File, "", 10);
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_search_fuzzy() {
        let mut idx = NavigationIndex::default();
        idx.files.push(NavigationItem {
            label: "MainController.java".to_string(),
            detail: "src/MainController.java".to_string(),
            path: PathBuf::from("src/MainController.java"),
            line: 0,
            col: 0,
        });
        idx.files.push(NavigationItem {
            label: "util.txt".to_string(),
            detail: "util.txt".to_string(),
            path: PathBuf::from("util.txt"),
            line: 0,
            col: 0,
        });
        let results = idx.search(NavigationScope::File, "Main", 10);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].label, "MainController.java");
    }

    #[test]
    fn test_search_respects_limit() {
        let mut idx = NavigationIndex::default();
        for i in 0..20 {
            idx.files.push(NavigationItem {
                label: format!("file{}.txt", i),
                detail: format!("file{}.txt", i),
                path: PathBuf::from(format!("file{}.txt", i)),
                line: 0,
                col: 0,
            });
        }
        let results = idx.search(NavigationScope::File, "", 5);
        assert_eq!(results.len(), 5);
    }

    #[test]
    fn test_search_no_match() {
        let mut idx = NavigationIndex::default();
        idx.files.push(NavigationItem {
            label: "abc.txt".to_string(),
            detail: "abc.txt".to_string(),
            path: PathBuf::from("abc.txt"),
            line: 0,
            col: 0,
        });
        let results = idx.search(NavigationScope::File, "xyz", 10);
        assert!(results.is_empty());
    }

    #[test]
    fn test_search_scope_class() {
        let mut idx = NavigationIndex::default();
        idx.classes.push(NavigationItem {
            label: "MyClass".to_string(),
            detail: "src/MyClass.java:1".to_string(),
            path: PathBuf::from("src/MyClass.java"),
            line: 0,
            col: 0,
        });
        let results = idx.search(NavigationScope::Class, "My", 10);
        assert_eq!(results.len(), 1);
        // File search should not return classes
        let file_results = idx.search(NavigationScope::File, "My", 10);
        assert!(file_results.is_empty());
    }

    #[test]
    fn test_build_java_indexes_classes() {
        let dir = std::env::temp_dir().join("jjed_test_nav_java");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("Foo.java"),
            "public class Foo {\n    public void bar() {}\n}\n",
        )
        .unwrap();

        let idx = NavigationIndex::build(&dir);
        let class_labels: Vec<_> = idx.classes.iter().map(|c| c.label.as_str()).collect();
        assert!(class_labels.contains(&"Foo"));
        let member_labels: Vec<_> = idx.members.iter().map(|m| m.label.as_str()).collect();
        assert!(member_labels.contains(&"Foo.bar()"));

        let _ = fs::remove_dir_all(&dir);
    }
}
