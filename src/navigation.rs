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
        index.classes.sort_by(|a, b| a.label.cmp(&b.label).then(a.detail.cmp(&b.detail)));
        index.members.sort_by(|a, b| a.label.cmp(&b.label).then(a.detail.cmp(&b.detail)));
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
                matcher.fuzzy_match(&haystack, trimmed).map(|score| (score, idx))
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
    entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_string().to_lowercase());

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

    collect_symbols(
        root,
        path,
        &source,
        tree.root_node(),
        None,
        index,
    );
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
        "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" => {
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
                index.members.push(make_item(root, path, &label, source, name_node));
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
                        index.members.push(make_item(root, path, &label, source, name_node));
                    }
                }
            }
        }
        _ => {}
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_symbols(
            root,
            path,
            source,
            child,
            current_container.clone(),
            index,
        );
    }
}

fn make_item(root: &Path, path: &Path, label: &str, source: &str, node: Node<'_>) -> NavigationItem {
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
    name.starts_with('.')
        || matches!(name, "target" | "build" | "node_modules" | ".git")
}
