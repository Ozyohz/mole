use std::io;
use std::time::{Duration, Instant};
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{
        Block, Borders, Gauge, List, ListItem, Paragraph, Row, Table,
    },
    Terminal,
};
use mole_core::status::SystemMonitor;

pub fn show_system_monitor() -> anyhow::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut monitor = SystemMonitor::new();
    // Refresh once to init
    monitor.refresh();

    let res = run_monitor_loop(&mut terminal, &mut monitor);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    
    res
}

fn run_monitor_loop<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    monitor: &mut SystemMonitor,
) -> anyhow::Result<()> {
    let tick_rate = Duration::from_secs(1);
    let mut last_tick = Instant::now();

    loop {
        let stats = monitor.refresh();
        
        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .margin(1)
                .constraints([
                    Constraint::Length(3), // Header
                    Constraint::Percentage(40), // Gauges & Info
                    Constraint::Min(30), // Processes
                ])
                .split(f.area());

            // Header
            let header = Paragraph::new(format!(
                "🐹 System Monitor | Uptime: {}s | Load: {:.2} {:.2} {:.2}",
                stats.uptime, stats.load_avg.0, stats.load_avg.1, stats.load_avg.2
            ))
            .block(Block::default().borders(Borders::ALL).style(Style::default().fg(Color::Cyan)));
            f.render_widget(header, chunks[0]);

            // Stats Area
            let stats_chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(chunks[1]);

            // Column 1: CPU & Memory
            let col1_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3), // CPU Global
                    Constraint::Length(3), // Memory
                    Constraint::Length(3), // Swap
                ])
                .split(stats_chunks[0]);

            let cpu_gauge = Gauge::default()
                .block(Block::default().borders(Borders::ALL).title("CPU Usage"))
                .gauge_style(Style::default().fg(Color::Red))
                .percent(stats.cpu_usage as u16);
            f.render_widget(cpu_gauge, col1_chunks[0]);

            let mem_ratio = stats.used_memory as f64 / stats.total_memory as f64;
            let mem_gauge = Gauge::default()
                .block(Block::default().borders(Borders::ALL).title("Memory Usage"))
                .gauge_style(Style::default().fg(Color::Magenta))
                .percent((mem_ratio * 100.0) as u16)
                .label(format!("{}/{}", 
                    mole_core::utils::format_size(stats.used_memory),
                    mole_core::utils::format_size(stats.total_memory)
                ));
            f.render_widget(mem_gauge, col1_chunks[1]);
            
            let swap_ratio = if stats.total_swap > 0 { stats.used_swap as f64 / stats.total_swap as f64 } else { 0.0 };
            let swap_gauge = Gauge::default()
                 .block(Block::default().borders(Borders::ALL).title("Swap Usage"))
                 .gauge_style(Style::default().fg(Color::Yellow))
                 .percent((swap_ratio * 100.0) as u16)
                 .label(format!("{}/{}", 
                    mole_core::utils::format_size(stats.used_swap),
                    mole_core::utils::format_size(stats.total_swap)
                ));
            f.render_widget(swap_gauge, col1_chunks[2]);

            // Column 2: Disks & Cores (or just Disks for now)
            let col2_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(0)])
                .split(stats_chunks[1]);
                
            let disk_items: Vec<ListItem> = stats.disks.iter().map(|(name, total, used)| {
                let p = if *total > 0 { (*used as f64 / *total as f64) * 100.0 } else { 0.0 };
                ListItem::new(format!("{}: {:.1}% used ({}/{})", 
                    name, p, 
                    mole_core::utils::format_size(*used),
                    mole_core::utils::format_size(*total)
                ))
            }).collect();
            
            let disk_list = List::new(disk_items)
                .block(Block::default().borders(Borders::ALL).title("Disk Usage"));
            f.render_widget(disk_list, col2_chunks[0]);

            // Processes Table
            let process_rows: Vec<Row> = stats.processes.iter().map(|p| {
                Row::new(vec![
                    p.pid.to_string(),
                    p.name.clone(),
                    format!("{:.1}%", p.cpu_usage),
                    mole_core::utils::format_size(p.memory),
                ])
            }).collect();

            let processes_table = Table::new(
                process_rows,
                [Constraint::Length(8), Constraint::Percentage(40), Constraint::Length(10), Constraint::Length(15)]
            )
            .header(Row::new(vec!["PID", "Name", "CPU%", "Mem"]).style(Style::default().add_modifier(Modifier::BOLD)))
            .block(Block::default().borders(Borders::ALL).title("Top Processes"));
            
            f.render_widget(processes_table, chunks[2]);

        })?;

        if event::poll(tick_rate.saturating_sub(last_tick.elapsed()))? {
            if let Event::Key(key) = event::read()? {
                if key.code == KeyCode::Char('q') {
                    return Ok(());
                }
            }
        }
        
        if last_tick.elapsed() >= tick_rate {
            last_tick = Instant::now();
        }
    }
}
