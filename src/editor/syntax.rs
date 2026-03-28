use tree_sitter::{Parser, Tree};

pub fn java_language() -> tree_sitter::Language {
    tree_sitter_java::LANGUAGE.into()
}

pub fn parse_java(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&java_language()).ok()?;
    parser.parse(source, None)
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

pub fn highlight_java(tree: &Tree, source: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    collect_highlights(&tree.root_node(), source, &mut spans);
    spans.sort_by_key(|s| s.start);
    spans
}

fn collect_highlights(node: &tree_sitter::Node, source: &str, spans: &mut Vec<HighlightSpan>) {
    let kind = node.kind();
    let start = node.start_byte();
    let end = node.end_byte();

    let hl_kind = match kind {
        // Keywords
        "public" | "private" | "protected" | "static" | "final" | "abstract"
        | "class" | "interface" | "enum" | "extends" | "implements"
        | "new" | "return" | "if" | "else" | "for" | "while" | "do"
        | "switch" | "case" | "default" | "break" | "continue"
        | "try" | "catch" | "finally" | "throw" | "throws"
        | "import" | "package" | "void" | "this" | "super"
        | "instanceof" | "assert" | "synchronized" | "volatile"
        | "transient" | "native" | "strictfp" | "goto" | "const" => HighlightKind::Keyword,

        // Boolean literals
        "true" | "false" | "null" => HighlightKind::Keyword,

        // Types
        "type_identifier" | "primitive_type" => HighlightKind::Type,

        // Strings
        "string_literal" | "text_block" => HighlightKind::String,

        // Comments
        "line_comment" | "block_comment" | "javadoc_comment" => HighlightKind::Comment,

        // Numbers
        "integer_literal" | "decimal_floating_point_literal" | "hex_integer_literal"
        | "binary_integer_literal" | "octal_integer_literal" => HighlightKind::Number,

        // Annotations
        "marker_annotation" | "annotation" => HighlightKind::Annotation,

        // Modifiers
        "modifier" => HighlightKind::Modifier,

        _ => HighlightKind::Default,
    };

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
        collect_highlights(&c, source, spans);
        i += 1;
        child = node.child(i);
    }
}
