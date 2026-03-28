use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    CloseTab(usize),
}

#[derive(Debug)]
pub enum Popup {
    Message {
        title: String,
        message: String,
    },
    Confirm {
        title: String,
        message: String,
        action: ConfirmAction,
    },
    GotoLine {
        input: String,
    },
    Search {
        input: String,
    },
    OpenPath {
        input: String,
    },
}

pub fn draw(f: &mut Frame, popup: &Popup, area: Rect) {
    let width = 50.min(area.width);
    let height = 7.min(area.height);
    let x = (area.width.saturating_sub(width)) / 2;
    let y = area.height / 3;

    let popup_area = Rect::new(x, y, width, height);
    f.render_widget(Clear, popup_area);

    match popup {
        Popup::Message { title, message } => {
            let lines = vec![
                Line::from(""),
                Line::from(Span::styled(format!("  {}", message), Style::default().fg(Color::White))),
                Line::from(""),
                Line::from(Span::styled("  Press Enter to close", Style::default().fg(Color::DarkGray))),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(format!(" {} ", title));
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
        }
        Popup::Confirm { title, message, .. } => {
            let lines = vec![
                Line::from(""),
                Line::from(Span::styled(format!("  {}", message), Style::default().fg(Color::White))),
                Line::from(""),
                Line::from(vec![
                    Span::styled("  [Y]es ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                    Span::styled(" [N]o", Style::default().fg(Color::Red)),
                ]),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(format!(" {} ", title));
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
        }
        Popup::GotoLine { input } => {
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  Go to line: ", Style::default().fg(Color::Cyan)),
                    Span::styled(input.clone(), Style::default().fg(Color::White)),
                ]),
                Line::from(""),
                Line::from(Span::styled("  Press Enter to go, Esc to cancel", Style::default().fg(Color::DarkGray))),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(" Go to Line ");
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
            f.set_cursor_position((x + 14 + input.len() as u16, y + 2));
        }
        Popup::Search { input } => {
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  Find: ", Style::default().fg(Color::Cyan)),
                    Span::styled(input.clone(), Style::default().fg(Color::White)),
                ]),
                Line::from(""),
                Line::from(Span::styled("  Enter to search, n/N to jump, Esc to close", Style::default().fg(Color::DarkGray))),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(" Find ");
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
            f.set_cursor_position((x + 9 + input.len() as u16, y + 2));
        }
        Popup::OpenPath { input } => {
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  Path: ", Style::default().fg(Color::Cyan)),
                    Span::styled(input.clone(), Style::default().fg(Color::White)),
                ]),
                Line::from(""),
                Line::from(Span::styled("  Enter to open, Esc to cancel", Style::default().fg(Color::DarkGray))),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(" Open Project ");
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
            f.set_cursor_position((x + 8 + input.len() as u16, y + 2));
        }
    }
}
