use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState},
    Terminal,
};
use std::io;

pub enum MenuAction {
    Clean,
    Uninstall,
    Optimize,
    Analyze,
    Status,
    Purge,
    Quit,
}

pub fn show_main_menu() -> Result<MenuAction> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let menu_items = vec![
        "Clean        Free up disk space",
        "Uninstall    Remove apps completely",
        "Optimize     Check and maintain system",
        "Analyze      Explore disk usage",
        "Status       Monitor system health",
        "Purge        Clean project artifacts",
        "Quit",
    ];

    let mut list_state = ListState::default();
    list_state.select(Some(0));

    let result = loop {
        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .margin(2)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Min(0),
                    Constraint::Length(3),
                ])
                .split(f.area());

            // Title
            let title = Block::default()
                .borders(Borders::ALL)
                .title("🐹 Mole - Deep clean and optimize your Arch Linux");
            f.render_widget(title, chunks[0]);

            // Menu
            let items: Vec<ListItem> = menu_items
                .iter()
                .map(|i| ListItem::new(Line::from(vec![Span::raw(*i)])))
                .collect();

            let list = List::new(items)
                .block(Block::default().borders(Borders::ALL).title("Menu"))
                .highlight_style(
                    Style::default()
                        .bg(Color::Blue)
                        .add_modifier(Modifier::BOLD),
                )
                .highlight_symbol("▶ ");

            f.render_stateful_widget(list, chunks[1], &mut list_state);

            // Help
            let help = Block::default()
                .borders(Borders::ALL)
                .title("↑↓ Navigate | Enter Select | Q Quit");
            f.render_widget(help, chunks[2]);
        })?;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('q') | KeyCode::Char('Q') => break Ok(MenuAction::Quit),
                KeyCode::Down | KeyCode::Char('j') => {
                    let i = match list_state.selected() {
                        Some(i) => {
                            if i >= menu_items.len() - 1 {
                                0
                            } else {
                                i + 1
                            }
                        }
                        None => 0,
                    };
                    list_state.select(Some(i));
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    let i = match list_state.selected() {
                        Some(i) => {
                            if i == 0 {
                                menu_items.len() - 1
                            } else {
                                i - 1
                            }
                        }
                        None => 0,
                    };
                    list_state.select(Some(i));
                }
                KeyCode::Enter => {
                    let action = match list_state.selected() {
                        Some(0) => MenuAction::Clean,
                        Some(1) => MenuAction::Uninstall,
                        Some(2) => MenuAction::Optimize,
                        Some(3) => MenuAction::Analyze,
                        Some(4) => MenuAction::Status,
                        Some(5) => MenuAction::Purge,
                        _ => MenuAction::Quit,
                    };
                    break Ok(action);
                }
                _ => {}
            }
        }
    };

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;

    result
}
