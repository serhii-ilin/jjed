use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use crate::app::{App, FocusedPanel};
use crate::config::Theme;
use crate::editor::syntax::{self, HighlightKind};

pub fn draw(f: &mut Frame, app: &mut App, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let theme = app.config.theme.clone();
    f.render_widget(
        Block::default().style(Style::default().bg(theme.surface_bg)),
        area,
    );

    let buf = match app.current_buffer() {
        Some(buffer) => buffer,
        None => {
            let welcome = vec![
                Line::from(""),
                Line::from(""),
                Line::from(Span::styled(
                    "  jjed - Console IDE for Java",
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "  Ctrl+O        Open file",
                    Style::default().fg(theme.muted),
                )),
                Line::from(Span::styled(
                    "  Ctrl+Shift+N  Go to file",
                    Style::default().fg(theme.muted),
                )),
                Line::from(Span::styled(
                    "  Ctrl+Shift+P  Command palette",
                    Style::default().fg(theme.muted),
                )),
                Line::from(Span::styled(
                    "  Alt+1         Toggle sidebar",
                    Style::default().fg(theme.muted),
                )),
                Line::from(Span::styled(
                    "  Alt+2         Focus editor",
                    Style::default().fg(theme.muted),
                )),
                Line::from(Span::styled(
                    "  Ctrl+Q        Quit",
                    Style::default().fg(theme.muted),
                )),
            ];
            f.render_widget(Paragraph::new(welcome), area);
            return;
        }
    };

    let total_lines = buf.line_count();
    let visible_height = area.height as usize;
    let scroll = app.editor.scroll_offset as usize;
    let line_num_width = format!("{}", total_lines.max(1)).len().max(3);
    let source = buf.content.to_string();

    let highlights = syntax::highlight_source(&source, buf.language, buf.tree.as_ref());

    let mut line_highlights: std::collections::HashMap<usize, Vec<(usize, usize, HighlightKind)>> =
        std::collections::HashMap::new();
    for highlight in &highlights {
        let start_line = source[..highlight.start.min(source.len())].lines().count();
        let end_line = source[..highlight.end.min(source.len())].lines().count();
        for line in start_line..=end_line {
            line_highlights.entry(line).or_default().push((
                highlight.start,
                highlight.end,
                highlight.kind,
            ));
        }
    }

    let mut line_search_matches: std::collections::HashMap<usize, Vec<(usize, usize, bool)>> =
        std::collections::HashMap::new();
    for (idx, search_match) in app.editor.search_matches.iter().enumerate() {
        line_search_matches
            .entry(search_match.line)
            .or_default()
            .push((
                search_match.col,
                search_match.len,
                app.editor.selected_search_match == Some(idx),
            ));
    }

    let mut lines: Vec<Line> = Vec::new();
    for visible_index in 0..visible_height {
        let line_index = scroll + visible_index;
        if line_index >= total_lines {
            lines.push(Line::from(Span::styled(
                format!("  {:>width$} ", "~", width = line_num_width),
                Style::default().fg(theme.muted),
            )));
            continue;
        }

        let rope_line = buf.content.line(line_index);
        let line_text = rope_line.to_string();
        let display_text = line_text.trim_end_matches('\n').to_string();
        let has_breakpoint = buf.breakpoints.contains(&line_index);
        let is_debug_line = app.debug.active
            && app.debug.current_line == Some(line_index)
            && app.debug.current_file.as_deref() == buf.path.as_deref();
        let line_number = format!("{:>width$}", line_index + 1, width = line_num_width);
        let gutter_marker = if is_debug_line {
            "->"
        } else if has_breakpoint {
            "* "
        } else {
            "  "
        };
        let line_byte_start = buf.content.line_to_byte(line_index);
        let line_byte_end = line_byte_start + display_text.len();

        let gutter_style = if has_breakpoint {
            Style::default().fg(theme.error)
        } else if is_debug_line {
            Style::default()
                .fg(theme.warning)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.muted)
        };
        let mut spans = vec![
            Span::styled(gutter_marker.to_string(), gutter_style),
            Span::styled(
                format!("{} ", line_number),
                Style::default().fg(theme.muted),
            ),
        ];

        if let Some(matches) = line_search_matches.get(&line_index) {
            spans.extend(render_search_spans(&display_text, matches, &theme));
        } else if !line_highlights.contains_key(&line_index) || highlights.is_empty() {
            spans.push(Span::styled(
                display_text.clone(),
                Style::default().fg(theme.text),
            ));
        } else {
            let line_items = line_highlights
                .get(&line_index)
                .cloned()
                .unwrap_or_default();
            let mut sorted = line_items;
            sorted.sort_by_key(|item| item.0);

            let chars: Vec<char> = display_text.chars().collect();
            let mut char_pos = 0;
            let mut highlight_index = 0;

            while char_pos < chars.len() {
                let byte_pos = line_byte_start + chars[..char_pos].iter().collect::<String>().len();

                while highlight_index < sorted.len() && sorted[highlight_index].1 <= byte_pos {
                    highlight_index += 1;
                }

                if highlight_index < sorted.len() && sorted[highlight_index].0 <= byte_pos {
                    let (_, end, kind) = sorted[highlight_index];
                    let highlight_end = end.min(line_byte_end);
                    let remaining: String = chars[char_pos..].iter().collect();
                    let take_bytes = highlight_end.saturating_sub(byte_pos).min(remaining.len());
                    let take_chars = prefix_char_count_for_bytes(&remaining, take_bytes);

                    if take_chars == 0 {
                        spans.push(Span::styled(
                            chars[char_pos].to_string(),
                            highlight_style(kind, &theme),
                        ));
                        char_pos += 1;
                        continue;
                    }

                    let segment: String = chars[char_pos..char_pos + take_chars].iter().collect();
                    spans.push(Span::styled(segment, highlight_style(kind, &theme)));
                    char_pos += take_chars;
                } else {
                    let next_chars = if highlight_index < sorted.len() {
                        let next_byte = sorted[highlight_index].0;
                        let remaining: String = chars[char_pos..].iter().collect();
                        let skip_bytes = next_byte.saturating_sub(byte_pos).min(remaining.len());
                        prefix_char_count_for_bytes(&remaining, skip_bytes).max(1)
                    } else {
                        chars.len() - char_pos
                    };

                    let segment: String = chars[char_pos..char_pos + next_chars].iter().collect();
                    spans.push(Span::styled(segment, Style::default().fg(theme.text)));
                    char_pos += next_chars;
                }
            }
        }

        lines.push(Line::from(spans));
    }

    f.render_widget(Paragraph::new(lines).block(Block::default()), area);

    if app.ui.focused_panel == FocusedPanel::Editor {
        let visible_line = app.editor.cursor.line.saturating_sub(scroll);
        if visible_line < visible_height {
            // 2 for gutter marker + line_num_width + 1 space
            let cursor_x = 2 + line_num_width as u16 + 1 + app.editor.cursor.col as u16;
            let cursor_y = visible_line as u16;
            if cursor_x < area.width && cursor_y < area.height {
                f.set_cursor_position((area.x + cursor_x, area.y + cursor_y));
            }
        }
    }
}

fn prefix_char_count_for_bytes(text: &str, byte_count: usize) -> usize {
    if byte_count >= text.len() {
        return text.chars().count();
    }

    let mut chars = 0;
    for (idx, ch) in text.char_indices() {
        if idx + ch.len_utf8() > byte_count {
            break;
        }
        chars += 1;
    }
    chars
}

fn highlight_style(kind: HighlightKind, theme: &Theme) -> Style {
    match kind {
        HighlightKind::Keyword => Style::default()
            .fg(theme.editor_keyword)
            .add_modifier(Modifier::BOLD),
        HighlightKind::Type => Style::default().fg(theme.editor_type),
        HighlightKind::String => Style::default().fg(theme.editor_string),
        HighlightKind::Comment => Style::default().fg(theme.editor_comment),
        HighlightKind::Number => Style::default().fg(theme.editor_number),
        HighlightKind::Annotation => Style::default()
            .fg(theme.editor_annotation)
            .add_modifier(Modifier::BOLD),
        HighlightKind::Modifier => Style::default().fg(theme.editor_modifier),
        HighlightKind::Operator => Style::default().fg(theme.text),
        HighlightKind::Default => Style::default().fg(theme.text),
    }
}

fn render_search_spans(
    text: &str,
    matches: &[(usize, usize, bool)],
    theme: &Theme,
) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut cursor = 0usize;

    for (start, len, is_selected) in matches {
        let start = (*start).min(chars.len());
        let end = start.saturating_add(*len).min(chars.len());

        if start > cursor {
            spans.push(Span::styled(
                chars[cursor..start].iter().collect::<String>(),
                Style::default().fg(theme.text),
            ));
        }

        if end > start {
            spans.push(Span::styled(
                chars[start..end].iter().collect::<String>(),
                Style::default()
                    .fg(theme.selected_fg)
                    .bg(if *is_selected {
                        theme.selected_bg
                    } else {
                        theme.warning
                    })
                    .add_modifier(Modifier::BOLD),
            ));
        }

        cursor = end;
    }

    if cursor < chars.len() {
        spans.push(Span::styled(
            chars[cursor..].iter().collect::<String>(),
            Style::default().fg(theme.text),
        ));
    }

    spans
}

#[cfg(test)]
mod tests {
    use super::prefix_char_count_for_bytes;

    #[test]
    fn test_prefix_char_count_for_bytes_ascii() {
        assert_eq!(prefix_char_count_for_bytes("hello", 2), 2);
    }

    #[test]
    fn test_prefix_char_count_for_bytes_unicode_boundary() {
        assert_eq!(prefix_char_count_for_bytes("a→b", 2), 1);
        assert_eq!(prefix_char_count_for_bytes("a→b", 4), 2);
    }
}
