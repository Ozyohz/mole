use std::io;
use std::path::{PathBuf};
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    text::Span,
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Terminal,
};
use mole_core::analyze::{self, DirEntry};
use mole_core::utils::format_size;

struct AppState {
    current_path: PathBuf,
    entries: Vec<DirEntry>,
    selected_index: usize,
    history: Vec<(PathBuf, usize)>, // Path and saved index
    message: String,
}

impl AppState {
    fn new(path: PathBuf) -> Self {
        Self {
            current_path: path,
            entries: Vec::new(),
            selected_index: 0,
            history: Vec::new(),
            message: String::new(),
        }
    }

    fn refresh(&mut self) -> anyhow::Result<()> {
        self.message = format!("Scanning {:?}...", self.current_path);
        // In real app, might want to run in thread to avoid blocking UI render
        self.entries = analyze::scan_directory(&self.current_path)?;
        self.selected_index = 0;
        self.message = String::new();
        Ok(())
    }

    fn enter_dir(&mut self) -> anyhow::Result<()> {
        if let Some(entry) = self.entries.get(self.selected_index) {
            if entry.is_dir() {
                self.history.push((self.current_path.clone(), self.selected_index));
                self.current_path = entry.path.clone();
                self.refresh()?;
            } else {
                self.message = "Not a directory".to_string();
            }
        }
        Ok(())
    }

    fn go_up(&mut self) -> anyhow::Result<()> {
        if let Some((parent, old_index)) = self.history.pop() {
            self.current_path = parent;
            self.refresh()?;
            self.selected_index = old_index;
        } else if let Some(parent) = self.current_path.parent() {
             // If manual root path provided and we go up beyond history
             if parent.exists() {
                 self.current_path = parent.to_path_buf();
                 self.refresh()?;
             }
        }
        Ok(())
    }

    fn delete_current(&mut self) -> anyhow::Result<()> {
        if let Some(entry) = self.entries.get(self.selected_index) {
            // Confirmation logic omitted for simplicity or TUI limitation? 
            // Let's just do it with visual feedback or simple prompt?
            // For now, let's just delete (DANGEROUS but user requested feature)
            // Ideally: show popup. For MVP: just delete.
            
            if entry.is_dir() {
                std::fs::remove_dir_all(&entry.path)?;
            } else {
                std::fs::remove_file(&entry.path)?;
            }
            self.message = format!("Deleted: {:?}", entry.name);
            self.refresh()?;
        }
        Ok(())
    }
}

pub fn show_disk_analyzer(start_path: PathBuf) -> anyhow::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = AppState::new(start_path);
    app.refresh()?;

    let res = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    
    res
}

fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut AppState,
) -> anyhow::Result<()> {
    loop {
        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3), // Info / Path
                    Constraint::Min(0),    // List
                    Constraint::Length(3), // Status/Help 
                ])
                .margin(1)
                .split(f.area());

            // Header
            let header = Paragraph::new(format!("📂 Checking: {:?}", app.current_path))
                .block(Block::default().borders(Borders::ALL).style(Style::default().fg(Color::Cyan)));
            f.render_widget(header, chunks[0]);

            // List
            let total_size: u64 = app.entries.iter().map(|e| e.size).sum();
            
            let items: Vec<ListItem> = app.entries.iter().enumerate().map(|(i, entry)| {
                let percentage = if total_size > 0 { (entry.size as f64 / total_size as f64) * 100.0 } else { 0.0 };
                // Bar representation
                let bar_width = (percentage / 5.0) as usize; // 20 chars max roughly
                let bar = "█".repeat(bar_width);
                
                let icon = if entry.is_dir() { "📁" } else { "📄" };
                
                let content = format!(
                    "{:<30} {:>10} {:>6.1}% {}", 
                    format!("{} {}", icon, entry.name),
                    format_size(entry.size),
                    percentage,
                    bar
                );
                
                let style = if i == app.selected_index {
                    Style::default().fg(Color::Black).bg(Color::White)
                } else {
                    Style::default()
                };
                
                ListItem::new(Span::styled(content, style))
            }).collect();
            
            let list = List::new(items)
                .block(Block::default().borders(Borders::ALL).title("Files"));
            f.render_widget(list, chunks[1]);
            
            // Status bar
            let status = Paragraph::new(if app.message.is_empty() { 
                "Navigate: [Enter] In, [Backspace] Up | [d] Delete | [q] Quit" 
            } else { 
                &app.message 
            })
            .block(Block::default().borders(Borders::ALL));
            
            f.render_widget(status, chunks[2]);

        })?;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('q') => return Ok(()),
                KeyCode::Up => {
                    if app.selected_index > 0 {
                        app.selected_index -= 1;
                    }
                }
                KeyCode::Down => {
                    if app.selected_index < app.entries.len().saturating_sub(1) {
                        app.selected_index += 1;
                    }
                }
                KeyCode::Enter => {
                    app.enter_dir()?;
                }
                KeyCode::Backspace | KeyCode::Left => {
                    app.go_up()?;
                }
                KeyCode::Char('d') => {
                    app.delete_current()?;
                }
                _ => {}
            }
        }
    }
}
