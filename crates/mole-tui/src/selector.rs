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
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Terminal,
};
use std::io;
use mole_core::purge::ProjectArtifact;
use mole_core::uninstall::Package;

pub enum SelectableItem {
    Artifact(ProjectArtifact),
    Package(Package),
}

pub struct SelectionResult {
    pub selected_indices: Vec<usize>,
    pub confirmed: bool,
}

pub fn show_selector(title: &str, items: &[SelectableItem]) -> Result<SelectionResult> {
    // Basic multi-select TUI
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut list_state = ListState::default();
    list_state.select(Some(0));
    
    // Track selected state: true = selected for deletion
    let mut selected_items = vec![false; items.len()];
    
    // Auto-select items older than 30 days (only for Artifacts)
    for (i, item) in items.iter().enumerate() {
        match item {
            SelectableItem::Artifact(art) => {
                if art.modified_days_ago > 30 {
                    selected_items[i] = true;
                }
            },
            _ => {}
        }
    }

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
            let title_block = Block::default()
                .borders(Borders::ALL)
                .title(title);
            f.render_widget(title_block, chunks[0]);

            // List
            let list_items: Vec<ListItem> = items
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let checkbox = if selected_items[i] { "[x]" } else { "[ ]" };
                    let content = match item {
                        SelectableItem::Artifact(art) => format!(
                            "{} {} ({}) - {} days old", 
                            checkbox, 
                            art.path.display(), 
                            mole_core::utils::format_size(art.size),
                            art.modified_days_ago
                        ),
                        SelectableItem::Package(pkg) => format!(
                            "{} {} v{} ({}) - {}",
                            checkbox,
                            pkg.name,
                            pkg.version,
                            pkg.display_size(),
                            pkg.description.chars().take(40).collect::<String>()
                        ),
                    };
                    
                    let style = if selected_items[i] {
                         Style::default().fg(Color::Red)
                    } else {
                         Style::default()
                    };
                    
                    ListItem::new(Line::from(vec![Span::styled(content, style)]))
                })
                .collect();

            let list = List::new(list_items)
                .block(Block::default().borders(Borders::ALL).title("Artifacts"))
                .highlight_style(
                    Style::default()
                        .bg(Color::Blue)
                        .add_modifier(Modifier::BOLD),
                )
                .highlight_symbol("▶ ");

            f.render_stateful_widget(list, chunks[1], &mut list_state);

            // Instructions
            let total_selected_size: u64 = items.iter().enumerate()
                .filter(|(i, _)| selected_items[*i])
                .map(|(_, item)| match item {
                    SelectableItem::Artifact(a) => a.size,
                    SelectableItem::Package(p) => p.size,
                })
                .sum();
                
            let help_text = format!(
                "Space: Toggle | Enter: Confirm Delete ({}) | Q: Cancel", 
                mole_core::utils::format_size(total_selected_size)
            );
            
            let help = Paragraph::new(help_text)
                .block(Block::default().borders(Borders::ALL));
            f.render_widget(help, chunks[2]);
        })?;

        if let Event::Key(key) = event::read()? {
             match key.code {
                KeyCode::Char('q') | KeyCode::Char('Q') => break SelectionResult { selected_indices: vec![], confirmed: false },
                KeyCode::Down | KeyCode::Char('j') => {
                    let i = match list_state.selected() {
                        Some(i) => if i >= items.len() - 1 { 0 } else { i + 1 },
                        None => 0,
                    };
                    list_state.select(Some(i));
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    let i = match list_state.selected() {
                        Some(i) => if i == 0 { items.len() - 1 } else { i - 1 },
                        None => 0,
                    };
                    list_state.select(Some(i));
                }
                KeyCode::Char(' ') => {
                    if let Some(i) = list_state.selected() {
                        selected_items[i] = !selected_items[i];
                    }
                }
                KeyCode::Enter => {
                    let indices: Vec<usize> = selected_items.iter().enumerate()
                        .filter(|(_, &selected)| selected)
                        .map(|(i, _)| i)
                        .collect();
                    break SelectionResult { selected_indices: indices, confirmed: true };
                }
                _ => {}
            }
        }
    };

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;

    Ok(result)
}
