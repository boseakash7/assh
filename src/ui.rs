use crate::{app::{App, AppMode}, host::{self, Host}};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, List, ListItem, Paragraph},
};

pub fn ui(f: &mut Frame, app: &mut App) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Max(3)])
        .split(f.area());

    let top = outer[0];
    let bottom = outer[1];

    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(top);

    let items: Vec<&Host> = app
        .hosts
        .iter()
        .filter(|h| {
            if app.mode == AppMode::Search {
                let hostname = h.hostname.clone().unwrap();
                return h.name.contains(&app.input_buffer) || hostname.contains(&app.input_buffer);
            }
            true
        }).collect();

    let items: Vec<ListItem> = items
        .iter()        
        .map(|h| {
            let hostname = h.hostname.clone().unwrap();
            let file = match h.identity_file {
                None => "(p)",
                _ => "(i)"
            };
            ListItem::new(Line::from(vec![
                Span::raw(format!("{} ", h.name.clone())),
                Span::styled(format!("{} ", hostname), Style::default().fg(Color::DarkGray)),
                Span::styled(format!("{} ", file), Style::default().fg(Color::LightRed))
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .title("SSH Hosts from ~/.ssh/config")
                .borders(Borders::ALL)
                .title_style(Style::default().fg(Color::Cyan)),
        )
        .highlight_style(Style::default().fg(Color::Black).bg(Color::Yellow))
        .highlight_symbol(">> ");

    f.render_stateful_widget(list, chunks[0], &mut app.state);

    let right_content = match app.mode {
        AppMode::Default | AppMode::Search => app.status.clone(),
        AppMode::Password =>  format!("{}\n> {}|", app.status, "*".repeat(app.input_buffer.len())),        
        AppMode::Upload => format!("{}\n> {}|", app.status, app.input_buffer)
    };

    let right = Paragraph::new(right_content)
        .block(
            Block::default()
                .title("Status")
                .borders(Borders::ALL)
                .title_style(Style::default().fg(Color::Green)),
        )
        .wrap(ratatui::widgets::Wrap::default());

    f.render_widget(right, chunks[1]);

    let footer = if app.search_mode {
        _build_search(&app)
    } else {
        _build_footer()
    };

    f.render_widget(
        footer,
        bottom.inner(Margin {
            horizontal: 0,
            vertical: 0,
        }),
    );
}

fn _build_footer<'a>() -> Paragraph<'a> {
    Paragraph::new(Line::from(vec![
        Span::raw(" ↑↓ "),
        Span::styled("navigate", Style::default().fg(Color::Yellow)),
        Span::raw("  •  "),
        Span::raw("Enter "),
        Span::styled("connect", Style::default().fg(Color::Yellow)),
        Span::raw("  •  "),
        Span::raw("u "),
        Span::styled("upload file", Style::default().fg(Color::Yellow)),
        Span::raw("  •  "),
        Span::raw("e "),
        Span::styled("edit config", Style::default().fg(Color::Yellow)),
        Span::raw("  •  "),
        Span::raw("q / Esc "),
        Span::styled("quit", Style::default().fg(Color::Yellow)),
    ]))
    .alignment(Alignment::Center)
    .block(Block::default().borders(Borders::ALL))
}

fn _build_search<'a>( app: &App ) -> Paragraph<'a> {
    Paragraph::new(Line::from(vec![
        Span::styled("Search: ", Style::default().fg(Color::Yellow)),
        Span::raw(format!("{}|", app.input_buffer)),
    ]))
    .alignment(Alignment::Left)
    .block(Block::default().borders(Borders::ALL))
}
