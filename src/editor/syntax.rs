use tree_sitter::{Parser, Tree};

use crate::editor::buffer::Language;

pub fn parse_source(source: &str, language: Language) -> Option<Tree> {
    let ts_lang = ts_language_for(language)?;
    let mut parser = Parser::new();
    parser.set_language(&ts_lang).ok()?;
    parser.parse(source, None)
}

fn ts_language_for(language: Language) -> Option<tree_sitter::Language> {
    match language {
        Language::Java => Some(tree_sitter_java::LANGUAGE.into()),
        Language::JavaScript => Some(tree_sitter_javascript::LANGUAGE.into()),
        Language::TypeScript => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        Language::Python => Some(tree_sitter_python::LANGUAGE.into()),
        Language::Rust => Some(tree_sitter_rust::LANGUAGE.into()),
        Language::Go => Some(tree_sitter_go::LANGUAGE.into()),
        Language::C => Some(tree_sitter_c::LANGUAGE.into()),
        Language::Cpp => Some(tree_sitter_cpp::LANGUAGE.into()),
        Language::Json => Some(tree_sitter_json::LANGUAGE.into()),
        Language::Yaml => Some(tree_sitter_yaml::LANGUAGE.into()),
        Language::Html => Some(tree_sitter_html::LANGUAGE.into()),
        Language::Css => Some(tree_sitter_css::LANGUAGE.into()),
        Language::Bash => Some(tree_sitter_bash::LANGUAGE.into()),
        Language::Toml => Some(tree_sitter_toml_ng::LANGUAGE.into()),
        Language::Kotlin
        | Language::Groovy
        | Language::Sql
        | Language::Xml
        | Language::Properties
        | Language::GitConfig
        | Language::Dockerfile
        | Language::Markdown
        | Language::Plain => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightKind {
    Keyword,
    Type,
    String,
    Comment,
    Number,
    Annotation,
    Modifier,
    #[allow(dead_code)]
    Operator,
    Default,
}

pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
    pub kind: HighlightKind,
}

pub fn highlight_source(
    source: &str,
    language: Language,
    tree: Option<&Tree>,
) -> Vec<HighlightSpan> {
    let mut spans = tree
        .map(|tree| highlight(tree, source, language))
        .unwrap_or_default();
    if spans.is_empty() {
        spans = highlight_fallback(source, language);
    }
    spans.sort_by_key(|span| span.start);
    spans
}

pub fn highlight(tree: &Tree, source: &str, language: Language) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    let mapper: fn(&str, &str) -> HighlightKind = match language {
        Language::Java => map_java_node,
        Language::JavaScript | Language::TypeScript => map_js_node,
        Language::Python => map_python_node,
        Language::Rust => map_rust_node,
        Language::Go => map_go_node,
        Language::C | Language::Cpp => map_c_node,
        Language::Json => map_json_node,
        Language::Yaml => map_yaml_node,
        Language::Html => map_html_node,
        Language::Css => map_css_node,
        Language::Bash => map_bash_node,
        Language::Toml => map_toml_node,
        _ => return spans,
    };
    collect_highlights(&tree.root_node(), source, &mut spans, mapper);
    spans.sort_by_key(|s| s.start);
    spans
}

/// Kept for backward compatibility
#[allow(dead_code)]
pub fn highlight_java(tree: &Tree, source: &str) -> Vec<HighlightSpan> {
    highlight(tree, source, Language::Java)
}

/// Kept for backward compatibility
#[allow(dead_code)]
pub fn parse_java(source: &str) -> Option<Tree> {
    parse_source(source, Language::Java)
}

fn collect_highlights(
    node: &tree_sitter::Node,
    source: &str,
    spans: &mut Vec<HighlightSpan>,
    mapper: fn(&str, &str) -> HighlightKind,
) {
    let kind = node.kind();
    let start = node.start_byte();
    let end = node.end_byte();
    let text = &source[start.min(source.len())..end.min(source.len())];

    let hl_kind = mapper(kind, text);

    if hl_kind != HighlightKind::Default {
        spans.push(HighlightSpan {
            start,
            end,
            kind: hl_kind,
        });
    }

    let mut child = node.child(0);
    let mut i = 0;
    while let Some(c) = child {
        collect_highlights(&c, source, spans, mapper);
        i += 1;
        child = node.child(i);
    }
}

// ── Common fallback ──────────────────────────────────────

fn map_common_node(kind: &str) -> Option<HighlightKind> {
    match kind {
        "line_comment" | "block_comment" | "comment" => Some(HighlightKind::Comment),
        "string_literal"
        | "string"
        | "string_content"
        | "raw_string_literal"
        | "interpreted_string_literal"
        | "template_string" => Some(HighlightKind::String),
        "integer_literal"
        | "float_literal"
        | "number"
        | "integer"
        | "decimal_floating_point_literal"
        | "hex_integer_literal"
        | "binary_integer_literal"
        | "octal_integer_literal"
        | "float" => Some(HighlightKind::Number),
        "type_identifier" | "primitive_type" | "builtin_type" => Some(HighlightKind::Type),
        _ => None,
    }
}

// ── Java ─────────────────────────────────────────────────

fn map_java_node(kind: &str, _text: &str) -> HighlightKind {
    match kind {
        "public" | "private" | "protected" | "static" | "final" | "abstract" | "class"
        | "interface" | "enum" | "extends" | "implements" | "new" | "return" | "if" | "else"
        | "for" | "while" | "do" | "switch" | "case" | "default" | "break" | "continue" | "try"
        | "catch" | "finally" | "throw" | "throws" | "import" | "package" | "void" | "this"
        | "super" | "instanceof" | "assert" | "synchronized" | "volatile" | "transient"
        | "native" | "strictfp" | "goto" | "const" => HighlightKind::Keyword,
        "true" | "false" | "null" => HighlightKind::Keyword,
        "string_literal" | "text_block" => HighlightKind::String,
        "line_comment" | "block_comment" | "javadoc_comment" => HighlightKind::Comment,
        "marker_annotation" | "annotation" => HighlightKind::Annotation,
        "modifier" => HighlightKind::Modifier,
        _ => map_common_node(kind).unwrap_or(HighlightKind::Default),
    }
}

// ── JavaScript / TypeScript ──────────────────────────────

fn map_js_node(kind: &str, text: &str) -> HighlightKind {
    match kind {
        "function" | "const" | "let" | "var" | "return" | "if" | "else" | "for" | "while"
        | "do" | "switch" | "case" | "default" | "break" | "continue" | "throw" | "try"
        | "catch" | "finally" | "new" | "class" | "extends" | "import" | "export" | "from"
        | "async" | "await" | "yield" | "typeof" | "instanceof" | "in" | "of" | "delete"
        | "void" | "this" | "super" | "with" | "static" | "get" | "set" | "interface" | "type"
        | "enum" | "implements" | "abstract" | "declare" | "readonly" | "as" | "namespace"
        | "module" => HighlightKind::Keyword,
        "true" | "false" | "null" | "undefined" => HighlightKind::Keyword,
        "string" | "template_string" | "string_fragment" => HighlightKind::String,
        "comment" | "line_comment" | "block_comment" => HighlightKind::Comment,
        "decorator" => HighlightKind::Annotation,
        "type_identifier" | "predefined_type" => HighlightKind::Type,
        "identifier" => match text {
            "console" | "Promise" | "Array" | "Object" | "Map" | "Set" | "Error" | "RegExp"
            | "Date" | "Math" | "JSON" | "Number" | "String" | "Boolean" | "Symbol" | "BigInt" => {
                HighlightKind::Type
            }
            _ => HighlightKind::Default,
        },
        _ => map_common_node(kind).unwrap_or(HighlightKind::Default),
    }
}

// ── Python ───────────────────────────────────────────────

fn map_python_node(kind: &str, text: &str) -> HighlightKind {
    match kind {
        "def" | "class" | "return" | "if" | "elif" | "else" | "for" | "while" | "break"
        | "continue" | "pass" | "import" | "from" | "as" | "with" | "try" | "except"
        | "finally" | "raise" | "yield" | "lambda" | "global" | "nonlocal" | "del" | "assert"
        | "async" | "await" | "and" | "or" | "not" | "is" | "in" => HighlightKind::Keyword,
        "true" | "false" | "True" | "False" | "None" => HighlightKind::Keyword,
        "string" | "concatenated_string" | "string_content" => HighlightKind::String,
        "comment" => HighlightKind::Comment,
        "decorator" => HighlightKind::Annotation,
        "identifier" => match text {
            "True" | "False" | "None" | "self" | "cls" => HighlightKind::Keyword,
            "int" | "float" | "str" | "bool" | "list" | "dict" | "tuple" | "set" | "bytes"
            | "type" | "object" => HighlightKind::Type,
            _ => HighlightKind::Default,
        },
        _ => map_common_node(kind).unwrap_or(HighlightKind::Default),
    }
}

// ── Rust ─────────────────────────────────────────────────

fn map_rust_node(kind: &str, _text: &str) -> HighlightKind {
    match kind {
        "fn" | "let" | "mut" | "const" | "static" | "pub" | "crate" | "mod" | "use" | "struct"
        | "enum" | "impl" | "trait" | "type" | "where" | "as" | "if" | "else" | "match" | "for"
        | "while" | "loop" | "break" | "continue" | "return" | "self" | "super" | "Self"
        | "unsafe" | "async" | "await" | "move" | "ref" | "dyn" | "extern" | "macro_rules!"
        | "in" => HighlightKind::Keyword,
        "true" | "false" => HighlightKind::Keyword,
        "string_literal" | "raw_string_literal" | "char_literal" => HighlightKind::String,
        "line_comment" | "block_comment" => HighlightKind::Comment,
        "attribute_item" | "inner_attribute_item" => HighlightKind::Annotation,
        "mutable_specifier" | "visibility_modifier" => HighlightKind::Modifier,
        _ => map_common_node(kind).unwrap_or(HighlightKind::Default),
    }
}

// ── Go ───────────────────────────────────────────────────

fn map_go_node(kind: &str, _text: &str) -> HighlightKind {
    match kind {
        "func" | "var" | "const" | "type" | "struct" | "interface" | "map" | "chan" | "go"
        | "select" | "case" | "default" | "if" | "else" | "for" | "range" | "switch" | "break"
        | "continue" | "return" | "defer" | "fallthrough" | "goto" | "import" | "package" => {
            HighlightKind::Keyword
        }
        "true" | "false" | "nil" | "iota" => HighlightKind::Keyword,
        "interpreted_string_literal" | "raw_string_literal" | "rune_literal" => {
            HighlightKind::String
        }
        "comment" => HighlightKind::Comment,
        _ => map_common_node(kind).unwrap_or(HighlightKind::Default),
    }
}

// ── C / C++ ──────────────────────────────────────────────

fn map_c_node(kind: &str, _text: &str) -> HighlightKind {
    match kind {
        "if" | "else" | "for" | "while" | "do" | "switch" | "case" | "default" | "break"
        | "continue" | "return" | "goto" | "typedef" | "struct" | "union" | "enum" | "sizeof"
        | "static" | "extern" | "const" | "volatile" | "register" | "inline" | "auto"
        | "restrict" | "class" | "namespace" | "template" | "typename" | "virtual" | "override"
        | "final" | "public" | "private" | "protected" | "new" | "delete" | "throw" | "try"
        | "catch" | "using" | "nullptr" | "constexpr" | "noexcept" | "decltype" | "include"
        | "define" | "ifdef" | "ifndef" | "endif" | "pragma" => HighlightKind::Keyword,
        "true" | "false" | "NULL" => HighlightKind::Keyword,
        "string_literal" | "char_literal" | "raw_string_literal" | "system_lib_string" => {
            HighlightKind::String
        }
        "comment" | "line_comment" | "block_comment" => HighlightKind::Comment,
        "preproc_include" | "preproc_def" | "preproc_ifdef" | "preproc_call" => {
            HighlightKind::Annotation
        }
        "storage_class_specifier" | "type_qualifier" => HighlightKind::Modifier,
        _ => map_common_node(kind).unwrap_or(HighlightKind::Default),
    }
}

// ── JSON ─────────────────────────────────────────────────

fn map_json_node(kind: &str, _text: &str) -> HighlightKind {
    match kind {
        "string" | "string_content" => HighlightKind::String,
        "number" => HighlightKind::Number,
        "true" | "false" | "null" => HighlightKind::Keyword,
        "pair" => HighlightKind::Default,
        _ => HighlightKind::Default,
    }
}

// ── YAML ─────────────────────────────────────────────────

fn map_yaml_node(kind: &str, text: &str) -> HighlightKind {
    match kind {
        "comment" => HighlightKind::Comment,
        "string_scalar"
        | "double_quote_scalar"
        | "single_quote_scalar"
        | "block_scalar"
        | "escape_sequence" => HighlightKind::String,
        "integer_scalar" | "float_scalar" => HighlightKind::Number,
        "null_scalar" | "boolean_scalar" => HighlightKind::Keyword,
        "anchor" | "alias" | "tag" => HighlightKind::Annotation,
        "block_mapping_pair" | "flow_pair" => HighlightKind::Type,
        "plain_scalar" => match text {
            "true" | "false" | "null" | "~" | "yes" | "no" | "on" | "off" => HighlightKind::Keyword,
            _ => HighlightKind::Default,
        },
        _ => HighlightKind::Default,
    }
}

// ── HTML ─────────────────────────────────────────────────

fn map_html_node(kind: &str, _text: &str) -> HighlightKind {
    match kind {
        "tag_name" | "doctype" => HighlightKind::Keyword,
        "attribute_name" => HighlightKind::Type,
        "attribute_value" | "quoted_attribute_value" => HighlightKind::String,
        "comment" => HighlightKind::Comment,
        _ => HighlightKind::Default,
    }
}

// ── CSS ──────────────────────────────────────────────────

fn map_css_node(kind: &str, _text: &str) -> HighlightKind {
    match kind {
        "tag_name"
        | "class_name"
        | "id_name"
        | "pseudo_class_selector"
        | "pseudo_element_selector" => HighlightKind::Keyword,
        "property_name" => HighlightKind::Type,
        "string_value" | "color_value" => HighlightKind::String,
        "integer_value" | "float_value" => HighlightKind::Number,
        "comment" => HighlightKind::Comment,
        "important" => HighlightKind::Annotation,
        _ => HighlightKind::Default,
    }
}

// ── Bash ─────────────────────────────────────────────────

fn map_bash_node(kind: &str, _text: &str) -> HighlightKind {
    match kind {
        "if" | "then" | "else" | "elif" | "fi" | "for" | "while" | "do" | "done" | "case"
        | "esac" | "in" | "function" | "return" | "exit" | "local" | "export" | "readonly"
        | "declare" | "typeset" | "unset" | "shift" | "source" => HighlightKind::Keyword,
        "string" | "raw_string" | "ansi_c_string" | "heredoc_body" | "string_content" => {
            HighlightKind::String
        }
        "comment" => HighlightKind::Comment,
        "variable_name" | "special_variable_name" => HighlightKind::Type,
        _ => HighlightKind::Default,
    }
}

// ── TOML ─────────────────────────────────────────────────

fn map_toml_node(kind: &str, _text: &str) -> HighlightKind {
    match kind {
        "bare_key" | "dotted_key" | "table" | "table_array_element" => HighlightKind::Type,
        "string"
        | "basic_string"
        | "literal_string"
        | "multi_line_basic_string"
        | "multi_line_literal_string" => HighlightKind::String,
        "integer" | "float" => HighlightKind::Number,
        "boolean" => HighlightKind::Keyword,
        "comment" => HighlightKind::Comment,
        _ => HighlightKind::Default,
    }
}

fn highlight_fallback(source: &str, language: Language) -> Vec<HighlightSpan> {
    match language {
        Language::Xml => highlight_xml_fallback(source),
        Language::Properties => highlight_properties_fallback(source),
        Language::GitConfig => highlight_git_config_fallback(source),
        Language::Dockerfile => highlight_dockerfile_fallback(source),
        Language::Markdown => highlight_markdown_fallback(source),
        Language::Kotlin => highlight_kotlin_fallback(source),
        Language::Groovy => highlight_groovy_fallback(source),
        Language::Sql => highlight_sql_fallback(source),
        _ => Vec::new(),
    }
}

fn highlight_xml_fallback(source: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    push_block_comment_spans(source, "<!--", "-->", HighlightKind::Comment, &mut spans);

    let mut cursor = 0usize;
    while let Some(rel_open) = source[cursor..].find('<') {
        let open = cursor + rel_open;
        if source[open..].starts_with("<!--") {
            if let Some(rel_end) = source[open + 4..].find("-->") {
                cursor = open + 4 + rel_end + 3;
            } else {
                break;
            }
            continue;
        }

        let Some(rel_close) = source[open..].find('>') else {
            break;
        };
        let close = open + rel_close;
        let inside = &source[open + 1..close];
        let mut local = 0usize;
        let bytes = inside.as_bytes();

        while local < inside.len() && bytes[local].is_ascii_whitespace() {
            local += 1;
        }
        if local < inside.len() && matches!(bytes[local], b'/' | b'?' | b'!') {
            local += 1;
        }
        while local < inside.len() && bytes[local].is_ascii_whitespace() {
            local += 1;
        }

        let name_start = local;
        while local < inside.len() && is_xml_name_char(bytes[local] as char) {
            local += 1;
        }
        if local > name_start {
            spans.push(HighlightSpan {
                start: open + 1 + name_start,
                end: open + 1 + local,
                kind: HighlightKind::Keyword,
            });
        }

        while local < inside.len() {
            while local < inside.len() && bytes[local].is_ascii_whitespace() {
                local += 1;
            }
            if local >= inside.len() || matches!(bytes[local], b'/' | b'?') {
                break;
            }

            let attr_start = local;
            while local < inside.len() && is_xml_name_char(bytes[local] as char) {
                local += 1;
            }
            if local > attr_start {
                spans.push(HighlightSpan {
                    start: open + 1 + attr_start,
                    end: open + 1 + local,
                    kind: HighlightKind::Type,
                });
            }

            while local < inside.len() && bytes[local].is_ascii_whitespace() {
                local += 1;
            }
            if local < inside.len() && bytes[local] == b'=' {
                local += 1;
            }
            while local < inside.len() && bytes[local].is_ascii_whitespace() {
                local += 1;
            }
            if local >= inside.len() {
                break;
            }

            let quote = bytes[local] as char;
            if quote == '"' || quote == '\'' {
                let value_start = local;
                local += 1;
                while local < inside.len() && bytes[local] as char != quote {
                    local += 1;
                }
                if local < inside.len() {
                    local += 1;
                }
                spans.push(HighlightSpan {
                    start: open + 1 + value_start,
                    end: open + 1 + local,
                    kind: HighlightKind::String,
                });
            } else {
                while local < inside.len()
                    && !bytes[local].is_ascii_whitespace()
                    && bytes[local] != b'/'
                {
                    local += 1;
                }
            }
        }

        cursor = close + 1;
    }

    spans
}

fn highlight_properties_fallback(source: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    for_each_line(source, |line_start, line| {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') || trimmed.starts_with('!') {
            spans.push(HighlightSpan {
                start: line_start + (line.len() - trimmed.len()),
                end: line_start + line.trim_end_matches('\n').len(),
                kind: HighlightKind::Comment,
            });
            return;
        }

        let content = line.trim_end_matches('\n');
        if let Some((key_end, value_start)) = split_properties_line(content) {
            let key = content[..key_end].trim_end();
            if !key.is_empty() {
                spans.push(HighlightSpan {
                    start: line_start,
                    end: line_start + key.len(),
                    kind: HighlightKind::Type,
                });
            }

            let value = content[value_start..].trim_start();
            let value_offset = value_start + (content[value_start..].len() - value.len());
            if let Some(kind) = classify_scalar(value) {
                spans.push(HighlightSpan {
                    start: line_start + value_offset,
                    end: line_start + value_offset + value.len(),
                    kind,
                });
            } else if value.starts_with('"') || value.starts_with('\'') {
                spans.push(HighlightSpan {
                    start: line_start + value_offset,
                    end: line_start + value_offset + value.len(),
                    kind: HighlightKind::String,
                });
            }
        }
    });
    spans
}

fn highlight_git_config_fallback(source: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    for_each_line(source, |line_start, line| {
        let content = line.trim_end_matches('\n');
        let trimmed = content.trim_start();
        let indent = content.len() - trimmed.len();

        if trimmed.is_empty() {
            return;
        }
        if trimmed.starts_with('#') {
            spans.push(HighlightSpan {
                start: line_start + indent,
                end: line_start + content.len(),
                kind: HighlightKind::Comment,
            });
            return;
        }

        let marker_len = trimmed
            .chars()
            .take_while(|ch| matches!(ch, '!' | '/' | '*' | '[' | ']'))
            .map(char::len_utf8)
            .sum::<usize>();
        if marker_len > 0 {
            spans.push(HighlightSpan {
                start: line_start + indent,
                end: line_start + indent + marker_len,
                kind: HighlightKind::Annotation,
            });
        }
    });
    spans
}

fn highlight_dockerfile_fallback(source: &str) -> Vec<HighlightSpan> {
    const DOCKER_KEYWORDS: &[&str] = &[
        "ADD",
        "ARG",
        "CMD",
        "COPY",
        "ENTRYPOINT",
        "ENV",
        "EXPOSE",
        "FROM",
        "HEALTHCHECK",
        "LABEL",
        "ONBUILD",
        "RUN",
        "SHELL",
        "STOPSIGNAL",
        "USER",
        "VOLUME",
        "WORKDIR",
    ];

    let mut spans = Vec::new();
    push_line_comment_spans(source, "#", HighlightKind::Comment, false, &mut spans);
    push_quoted_spans(source, '"', HighlightKind::String, &mut spans);
    push_quoted_spans(source, '\'', HighlightKind::String, &mut spans);
    push_word_spans(
        source,
        DOCKER_KEYWORDS,
        HighlightKind::Keyword,
        false,
        &mut spans,
    );
    push_prefixed_identifier_spans(source, '$', HighlightKind::Annotation, &mut spans);
    spans
}

fn highlight_markdown_fallback(source: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    for_each_line(source, |line_start, line| {
        let content = line.trim_end_matches('\n');
        let trimmed = content.trim_start();
        let indent = content.len() - trimmed.len();

        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            spans.push(HighlightSpan {
                start: line_start + indent,
                end: line_start + content.len(),
                kind: HighlightKind::Annotation,
            });
            return;
        }

        let heading_len = trimmed.chars().take_while(|ch| *ch == '#').count();
        if heading_len > 0 && trimmed[heading_len..].starts_with(' ') {
            spans.push(HighlightSpan {
                start: line_start + indent,
                end: line_start + content.len(),
                kind: HighlightKind::Keyword,
            });
        } else if trimmed.starts_with("- ")
            || trimmed.starts_with("* ")
            || trimmed.starts_with("+ ")
            || trimmed.chars().take_while(|ch| ch.is_ascii_digit()).count() > 0
                && trimmed.contains(". ")
        {
            spans.push(HighlightSpan {
                start: line_start + indent,
                end: line_start + indent + 2.min(trimmed.len()),
                kind: HighlightKind::Modifier,
            });
        }
    });

    push_delimited_spans(source, '`', '`', HighlightKind::String, &mut spans);
    spans
}

fn highlight_kotlin_fallback(source: &str) -> Vec<HighlightSpan> {
    const KOTLIN_KEYWORDS: &[&str] = &[
        "as",
        "break",
        "class",
        "companion",
        "continue",
        "data",
        "do",
        "else",
        "enum",
        "false",
        "for",
        "fun",
        "if",
        "import",
        "in",
        "interface",
        "is",
        "null",
        "object",
        "override",
        "package",
        "private",
        "protected",
        "public",
        "return",
        "sealed",
        "super",
        "this",
        "throw",
        "true",
        "try",
        "typealias",
        "val",
        "var",
        "when",
        "while",
    ];

    let mut spans = Vec::new();
    push_block_comment_spans(source, "/*", "*/", HighlightKind::Comment, &mut spans);
    push_line_comment_spans(source, "//", HighlightKind::Comment, false, &mut spans);
    push_quoted_spans(source, '"', HighlightKind::String, &mut spans);
    push_quoted_spans(source, '\'', HighlightKind::String, &mut spans);
    push_word_spans(
        source,
        KOTLIN_KEYWORDS,
        HighlightKind::Keyword,
        false,
        &mut spans,
    );
    push_prefixed_identifier_spans(source, '@', HighlightKind::Annotation, &mut spans);
    push_number_spans(source, &mut spans);
    spans
}

fn highlight_groovy_fallback(source: &str) -> Vec<HighlightSpan> {
    const GROOVY_KEYWORDS: &[&str] = &[
        "as",
        "break",
        "case",
        "class",
        "continue",
        "def",
        "default",
        "else",
        "enum",
        "extends",
        "false",
        "finally",
        "for",
        "if",
        "implements",
        "import",
        "in",
        "instanceof",
        "interface",
        "new",
        "null",
        "package",
        "return",
        "super",
        "switch",
        "this",
        "throw",
        "trait",
        "true",
        "try",
        "while",
    ];

    let mut spans = Vec::new();
    push_block_comment_spans(source, "/*", "*/", HighlightKind::Comment, &mut spans);
    push_line_comment_spans(source, "//", HighlightKind::Comment, false, &mut spans);
    push_quoted_spans(source, '"', HighlightKind::String, &mut spans);
    push_quoted_spans(source, '\'', HighlightKind::String, &mut spans);
    push_word_spans(
        source,
        GROOVY_KEYWORDS,
        HighlightKind::Keyword,
        false,
        &mut spans,
    );
    push_prefixed_identifier_spans(source, '@', HighlightKind::Annotation, &mut spans);
    push_number_spans(source, &mut spans);
    spans
}

fn highlight_sql_fallback(source: &str) -> Vec<HighlightSpan> {
    const SQL_KEYWORDS: &[&str] = &[
        "and", "as", "by", "case", "create", "delete", "desc", "distinct", "drop", "else",
        "exists", "false", "from", "group", "having", "in", "insert", "into", "is", "join", "left",
        "limit", "not", "null", "on", "or", "order", "outer", "right", "select", "set", "table",
        "then", "true", "union", "update", "values", "when", "where",
    ];

    let mut spans = Vec::new();
    push_block_comment_spans(source, "/*", "*/", HighlightKind::Comment, &mut spans);
    push_line_comment_spans(source, "--", HighlightKind::Comment, false, &mut spans);
    push_quoted_spans(source, '\'', HighlightKind::String, &mut spans);
    push_quoted_spans(source, '"', HighlightKind::Type, &mut spans);
    push_word_spans(
        source,
        SQL_KEYWORDS,
        HighlightKind::Keyword,
        true,
        &mut spans,
    );
    push_number_spans(source, &mut spans);
    spans
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn is_xml_name_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | ':' | '.')
}

fn for_each_line(source: &str, mut f: impl FnMut(usize, &str)) {
    let mut offset = 0usize;
    for line in source.split_inclusive('\n') {
        f(offset, line);
        offset += line.len();
    }
    if !source.is_empty() && !source.ends_with('\n') && offset < source.len() {
        f(offset, &source[offset..]);
    }
}

fn push_line_comment_spans(
    source: &str,
    prefix: &str,
    kind: HighlightKind,
    trimmed_only: bool,
    spans: &mut Vec<HighlightSpan>,
) {
    for_each_line(source, |line_start, line| {
        let content = line.trim_end_matches('\n');
        let comment_start = if trimmed_only {
            let trimmed = content.trim_start();
            trimmed
                .starts_with(prefix)
                .then_some(content.len() - trimmed.len())
        } else {
            content.find(prefix)
        };
        if let Some(start) = comment_start {
            spans.push(HighlightSpan {
                start: line_start + start,
                end: line_start + content.len(),
                kind,
            });
        }
    });
}

fn push_block_comment_spans(
    source: &str,
    open: &str,
    close: &str,
    kind: HighlightKind,
    spans: &mut Vec<HighlightSpan>,
) {
    let mut cursor = 0usize;
    while let Some(rel_open) = source[cursor..].find(open) {
        let start = cursor + rel_open;
        let end = source[start + open.len()..]
            .find(close)
            .map(|rel| start + open.len() + rel + close.len())
            .unwrap_or(source.len());
        spans.push(HighlightSpan { start, end, kind });
        cursor = end;
    }
}

fn push_quoted_spans(
    source: &str,
    quote: char,
    kind: HighlightKind,
    spans: &mut Vec<HighlightSpan>,
) {
    let mut open = None;
    let mut escaped = false;
    for (index, ch) in source.char_indices() {
        if ch == '\\' && !escaped {
            escaped = true;
            continue;
        }
        if ch == quote && !escaped {
            if let Some(start) = open.take() {
                spans.push(HighlightSpan {
                    start,
                    end: index + ch.len_utf8(),
                    kind,
                });
            } else {
                open = Some(index);
            }
        }
        escaped = false;
    }
}

fn push_delimited_spans(
    source: &str,
    open: char,
    close: char,
    kind: HighlightKind,
    spans: &mut Vec<HighlightSpan>,
) {
    let mut start = None;
    for (index, ch) in source.char_indices() {
        if ch == open && start.is_none() {
            start = Some(index);
        } else if ch == close {
            if let Some(span_start) = start.take() {
                spans.push(HighlightSpan {
                    start: span_start,
                    end: index + ch.len_utf8(),
                    kind,
                });
            }
        }
    }
}

fn push_prefixed_identifier_spans(
    source: &str,
    prefix: char,
    kind: HighlightKind,
    spans: &mut Vec<HighlightSpan>,
) {
    let mut iter = source.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        if ch != prefix {
            continue;
        }
        let mut end = start + ch.len_utf8();
        while let Some((index, next)) = iter.peek().copied() {
            if is_word_char(next) {
                end = index + next.len_utf8();
                iter.next();
            } else {
                break;
            }
        }
        if end > start + ch.len_utf8() {
            spans.push(HighlightSpan { start, end, kind });
        }
    }
}

fn push_word_spans(
    source: &str,
    words: &[&str],
    kind: HighlightKind,
    case_insensitive: bool,
    spans: &mut Vec<HighlightSpan>,
) {
    let mut iter = source.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        if !is_word_char(ch) {
            continue;
        }
        let mut end = start + ch.len_utf8();
        while let Some((index, next)) = iter.peek().copied() {
            if is_word_char(next) {
                end = index + next.len_utf8();
                iter.next();
            } else {
                break;
            }
        }
        let token = &source[start..end];
        let matched = if case_insensitive {
            words.iter().any(|word| token.eq_ignore_ascii_case(word))
        } else {
            words.contains(&token)
        };
        if matched {
            spans.push(HighlightSpan { start, end, kind });
        }
    }
}

fn push_number_spans(source: &str, spans: &mut Vec<HighlightSpan>) {
    let chars: Vec<(usize, char)> = source.char_indices().collect();
    let mut index = 0usize;
    while index < chars.len() {
        let (start, ch) = chars[index];
        if !ch.is_ascii_digit() {
            index += 1;
            continue;
        }
        let mut end = start + ch.len_utf8();
        index += 1;
        while index < chars.len() {
            let (byte_index, next) = chars[index];
            if next.is_ascii_digit() || next == '.' {
                end = byte_index + next.len_utf8();
                index += 1;
            } else {
                break;
            }
        }
        spans.push(HighlightSpan {
            start,
            end,
            kind: HighlightKind::Number,
        });
    }
}

fn split_properties_line(line: &str) -> Option<(usize, usize)> {
    for (index, ch) in line.char_indices() {
        if matches!(ch, '=' | ':') {
            return Some((index, index + ch.len_utf8()));
        }
    }

    let mut saw_key = false;
    for (index, ch) in line.char_indices() {
        if ch.is_whitespace() && saw_key {
            return Some((index, index + ch.len_utf8()));
        }
        if !ch.is_whitespace() {
            saw_key = true;
        }
    }
    None
}

fn classify_scalar(value: &str) -> Option<HighlightKind> {
    if value.is_empty() {
        return None;
    }
    if value.parse::<f64>().is_ok() {
        return Some(HighlightKind::Number);
    }
    if matches!(
        value,
        "true" | "false" | "null" | "~" | "yes" | "no" | "on" | "off"
    ) {
        return Some(HighlightKind::Keyword);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_source_java() {
        let tree = parse_source("class Foo {}", Language::Java);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_javascript() {
        let tree = parse_source("const x = 1;", Language::JavaScript);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_typescript() {
        let tree = parse_source("const x: number = 1;", Language::TypeScript);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_python() {
        let tree = parse_source("def foo(): pass", Language::Python);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_rust() {
        let tree = parse_source("fn main() {}", Language::Rust);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_go() {
        let tree = parse_source("package main\nfunc main() {}", Language::Go);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_c() {
        let tree = parse_source("int main() { return 0; }", Language::C);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_cpp() {
        let tree = parse_source("int main() { return 0; }", Language::Cpp);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_json() {
        let tree = parse_source("{\"key\": \"value\"}", Language::Json);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_yaml() {
        let tree = parse_source("name: jjed\nenabled: true\n", Language::Yaml);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_html() {
        let tree = parse_source("<div>hello</div>", Language::Html);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_css() {
        let tree = parse_source("body { color: red; }", Language::Css);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_bash() {
        let tree = parse_source("echo hello", Language::Bash);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_toml() {
        let tree = parse_source("[package]\nname = \"test\"", Language::Toml);
        assert!(tree.is_some());
    }

    #[test]
    fn test_parse_source_unsupported() {
        assert!(parse_source("text", Language::Plain).is_none());
        assert!(parse_source("text", Language::Kotlin).is_none());
        assert!(parse_source("text", Language::Groovy).is_none());
        assert!(parse_source("text", Language::Sql).is_none());
        assert!(parse_source("text", Language::Xml).is_none());
        assert!(parse_source("text", Language::Properties).is_none());
        assert!(parse_source("text", Language::GitConfig).is_none());
        assert!(parse_source("text", Language::Dockerfile).is_none());
        assert!(parse_source("text", Language::Markdown).is_none());
    }

    #[test]
    fn test_highlight_java_keywords() {
        let source = "public class Foo {}";
        let tree = parse_source(source, Language::Java).unwrap();
        let spans = highlight(&tree, source, Language::Java);
        let keywords: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::Keyword)
            .collect();
        assert!(!keywords.is_empty());
    }

    #[test]
    fn test_highlight_java_string() {
        let source = "String s = \"hello\";";
        let tree = parse_source(source, Language::Java).unwrap();
        let spans = highlight(&tree, source, Language::Java);
        let strings: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::String)
            .collect();
        assert!(!strings.is_empty());
    }

    #[test]
    fn test_highlight_java_comment() {
        let source = "// comment\nclass A {}";
        let tree = parse_source(source, Language::Java).unwrap();
        let spans = highlight(&tree, source, Language::Java);
        let comments: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::Comment)
            .collect();
        assert!(!comments.is_empty());
    }

    #[test]
    fn test_highlight_sorted() {
        let source = "public class Foo { int x = 42; }";
        let tree = parse_source(source, Language::Java).unwrap();
        let spans = highlight(&tree, source, Language::Java);
        for window in spans.windows(2) {
            assert!(window[0].start <= window[1].start);
        }
    }

    #[test]
    fn test_highlight_unsupported_returns_empty() {
        let source = "some text";
        let tree = parse_source(source, Language::Bash).unwrap();
        let spans = highlight(&tree, source, Language::Plain);
        assert!(spans.is_empty());
    }

    #[test]
    fn test_highlight_python_keywords() {
        let source = "def foo():\n    return True";
        let tree = parse_source(source, Language::Python).unwrap();
        let spans = highlight(&tree, source, Language::Python);
        let keywords: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::Keyword)
            .collect();
        assert!(!keywords.is_empty());
    }

    #[test]
    fn test_highlight_rust_keywords() {
        let source = "fn main() { let x = 42; }";
        let tree = parse_source(source, Language::Rust).unwrap();
        let spans = highlight(&tree, source, Language::Rust);
        let keywords: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::Keyword)
            .collect();
        assert!(!keywords.is_empty());
    }

    #[test]
    fn test_highlight_json() {
        let source = "{\"key\": true, \"num\": 42}";
        let tree = parse_source(source, Language::Json).unwrap();
        let spans = highlight(&tree, source, Language::Json);
        let keywords: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::Keyword)
            .collect();
        assert!(!keywords.is_empty()); // "true"
        let numbers: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::Number)
            .collect();
        assert!(!numbers.is_empty()); // 42
    }

    #[test]
    fn test_highlight_yaml() {
        let source = "name: \"jjed\"\nenabled: true\ncount: 42\n# note\n";
        let tree = parse_source(source, Language::Yaml).unwrap();
        let spans = highlight(&tree, source, Language::Yaml);
        let strings: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::String)
            .collect();
        assert!(!strings.is_empty());
        let keywords: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::Keyword)
            .collect();
        assert!(!keywords.is_empty());
        let numbers: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::Number)
            .collect();
        assert!(!numbers.is_empty());
        let comments: Vec<_> = spans
            .iter()
            .filter(|s| s.kind == HighlightKind::Comment)
            .collect();
        assert!(!comments.is_empty());
    }

    #[test]
    fn test_highlight_xml_fallback() {
        let source = "<project id=\"jjed\"><name>jjed</name><!-- note --></project>";
        let spans = highlight_source(source, Language::Xml, None);
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Keyword));
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Type));
        assert!(spans.iter().any(|s| s.kind == HighlightKind::String));
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Comment));
    }

    #[test]
    fn test_highlight_properties_fallback() {
        let source = "# comment\nserver.port=8080\nenabled=true\n";
        let spans = highlight_source(source, Language::Properties, None);
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Comment));
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Type));
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Number));
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Keyword));
    }

    #[test]
    fn test_highlight_markdown_fallback() {
        let source = "# Title\n- item\n`code`\n";
        let spans = highlight_source(source, Language::Markdown, None);
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Keyword));
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Modifier));
        assert!(spans.iter().any(|s| s.kind == HighlightKind::String));
    }

    #[test]
    fn test_highlight_dockerfile_fallback() {
        let source = "FROM rust:1.77\nENV APP_ENV=dev\n# note\n";
        let spans = highlight_source(source, Language::Dockerfile, None);
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Keyword));
        assert!(spans.iter().any(|s| s.kind == HighlightKind::Comment));
    }

    #[test]
    fn test_highlight_kotlin_and_sql_fallbacks() {
        let kotlin = "package demo\n@Serializable\ndata class User(val id: Int)\n";
        let kotlin_spans = highlight_source(kotlin, Language::Kotlin, None);
        assert!(kotlin_spans
            .iter()
            .any(|s| s.kind == HighlightKind::Keyword));
        assert!(kotlin_spans
            .iter()
            .any(|s| s.kind == HighlightKind::Annotation));

        let sql = "SELECT * FROM users WHERE id = 42 AND active = true;";
        let sql_spans = highlight_source(sql, Language::Sql, None);
        assert!(sql_spans.iter().any(|s| s.kind == HighlightKind::Keyword));
        assert!(sql_spans.iter().any(|s| s.kind == HighlightKind::Number));
    }

    #[test]
    fn test_highlight_groovy_and_git_config_fallbacks() {
        let groovy = "@Grab('x')\ndef app = 42\n";
        let groovy_spans = highlight_source(groovy, Language::Groovy, None);
        assert!(groovy_spans
            .iter()
            .any(|s| s.kind == HighlightKind::Annotation));
        assert!(groovy_spans
            .iter()
            .any(|s| s.kind == HighlightKind::Keyword));

        let ignore = "# comment\n!target/\n";
        let ignore_spans = highlight_source(ignore, Language::GitConfig, None);
        assert!(ignore_spans
            .iter()
            .any(|s| s.kind == HighlightKind::Comment));
        assert!(ignore_spans
            .iter()
            .any(|s| s.kind == HighlightKind::Annotation));
    }

    #[test]
    fn test_highlight_empty_source() {
        let source = "";
        let tree = parse_source(source, Language::Java).unwrap();
        let spans = highlight(&tree, source, Language::Java);
        assert!(spans.is_empty());
    }

    #[test]
    fn test_backward_compat_functions() {
        let tree = parse_java("class A {}");
        assert!(tree.is_some());
        let spans = highlight_java(&tree.unwrap(), "class A {}");
        assert!(!spans.is_empty());
    }
}
