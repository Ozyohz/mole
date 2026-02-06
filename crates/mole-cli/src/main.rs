use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::Level;
use tracing_subscriber;
use tracing_appender;

use mole_core::*;
use mole_tui::*;

#[derive(Parser)]
#[command(name = "mole")]
#[command(author = "Mole Contributors")]
#[command(version = "0.1.0")]
#[command(about = "🐹 Deep clean and optimize your Arch Linux", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Enable debug mode
    #[arg(long, global = true)]
    debug: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Deep system cleanup
    Clean {
        /// Preview changes without applying
        #[arg(long)]
        dry_run: bool,

        /// Manage whitelist
        #[arg(long)]
        whitelist: bool,
    },

    /// Remove apps completely
    Uninstall {
        /// Preview changes without applying
        #[arg(long)]
        dry_run: bool,
    },

    /// System optimization
    Optimize {
        /// Preview changes without applying
        #[arg(long)]
        dry_run: bool,

        /// Manage whitelist
        #[arg(long)]
        whitelist: bool,
    },

    /// Disk usage analyzer
    Analyze {
        /// Path to analyze
        #[arg(default_value = "/")]
        path: PathBuf,
    },

    /// System health monitor
    Status,

    /// Clean project artifacts
    Purge {
        /// Configure scan directories
        #[arg(long)]
        paths: bool,

        /// Preview changes without applying
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    // Setup logging
    let log_dir = config::get_log_dir();
    std::fs::create_dir_all(&log_dir)?;
    
    let file_appender = tracing_appender::rolling::daily(&log_dir, "mole.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    let level_filter = if cli.debug {
        Level::DEBUG
    } else {
        Level::INFO
    };

    // Combine stdout and file logging
    use tracing_subscriber::prelude::*;
    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .with_writer(std::io::stdout);
        
    let file_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(non_blocking);

    tracing_subscriber::registry()
        .with(tracing_subscriber::filter::LevelFilter::from_level(level_filter))
        .with(fmt_layer)
        .with(file_layer)
        .init();

    match cli.command {
        Some(Commands::Clean { dry_run, whitelist }) => {
            if whitelist {
                println!("Whitelist management (coming soon)");
                return Ok(());
            }
            let options = CleanOptions {
                dry_run,
                debug: cli.debug,
                whitelist: Vec::new(),
            };
            clean::run_clean(&options)?;
        }
        Some(Commands::Uninstall { dry_run }) => {
            println!("📦 Scanning packages...");
            let packages = uninstall::list_packages()?;
            if packages.is_empty() {
                println!("No packages found.");
                return Ok(());
            }

            let items: Vec<mole_tui::selector::SelectableItem> = packages.into_iter()
                .map(mole_tui::selector::SelectableItem::Package)
                .collect();

            let selection = show_selector("Select Packages to Uninstall", &items)?;
            
            if !selection.confirmed || selection.selected_indices.is_empty() {
                println!("Uninstall cancelled.");
                return Ok(());
            }

            for idx in selection.selected_indices {
                if let mole_tui::selector::SelectableItem::Package(pkg) = &items[idx] {
                    uninstall::uninstall_package(&pkg.name, dry_run)?;
                    
                    let leftovers = uninstall::find_leftover_configs(&pkg.name);
                    if !leftovers.is_empty() {
                        uninstall::clean_leftovers(&leftovers, dry_run)?;
                    }
                }
            }
        }
        Some(Commands::Optimize { dry_run, whitelist }) => {
            if whitelist {
                println!("Whitelist management (coming soon)");
                return Ok(());
            }
            let options = OptimizeOptions {
                dry_run,
                debug: cli.debug,
                whitelist: Vec::new(),
            };
            optimize::run_optimize(&options)?;
        }
        Some(Commands::Analyze { path }) => {
            show_disk_analyzer(path)?;
        }
        Some(Commands::Status) => {
            show_system_monitor()?;
        }
        Some(Commands::Purge { paths, dry_run }) => {
            if paths {
                println!("Path configuration (coming soon)");
                return Ok(());
            }
            let options = PurgeOptions {
                paths: vec![
                    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Projects"),
                    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("dev"),
                    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("GitHub"),
                ],
                dry_run,
            };
            
            // Interactive purge flow
            let artifacts = purge::scan_projects(&options.paths)?;
            
            if artifacts.is_empty() {
                println!("No artifacts found to purge.");
                return Ok(());
            }

            let items: Vec<mole_tui::selector::SelectableItem> = artifacts.into_iter()
                .map(mole_tui::selector::SelectableItem::Artifact)
                .collect();
            
            let selection = show_selector("Select Artifacts to Purge", &items)?;
            
            if !selection.confirmed || selection.selected_indices.is_empty() {
                println!("Purge cancelled.");
                return Ok(());
            }
            
            // Perform delete logic
            println!("Purging {} artifacts...", selection.selected_indices.len());
            for idx in selection.selected_indices {
                 if let mole_tui::selector::SelectableItem::Artifact(art) = &items[idx] {
                    println!("Deleting {:?} ({})", art.path, art.artifact_type);
                    if !dry_run {
                        std::fs::remove_dir_all(&art.path)?;
                    }
                 }
            }
            println!("Done.");
        }
        None => {
            // Show interactive menu
            match show_main_menu()? {
                menu::MenuAction::Clean => {
                    let options = CleanOptions::default();
                    clean::run_clean(&options)?;
                }
                menu::MenuAction::Uninstall => {
                     println!("📦 Scanning packages...");
                    let packages = uninstall::list_packages()?;
                    if packages.is_empty() {
                        println!("No packages found.");
                    } else {
                        let items: Vec<mole_tui::selector::SelectableItem> = packages.into_iter()
                            .map(mole_tui::selector::SelectableItem::Package)
                            .collect();

                        let selection = show_selector("Select Packages to Uninstall", &items)?;
                        
                        if selection.confirmed && !selection.selected_indices.is_empty() {
                            for idx in selection.selected_indices {
                                if let mole_tui::selector::SelectableItem::Package(pkg) = &items[idx] {
                                    uninstall::uninstall_package(&pkg.name, false)?; // Todo: Option for dry run in menu?
                                    let leftovers = uninstall::find_leftover_configs(&pkg.name);
                                    if !leftovers.is_empty() {
                                        uninstall::clean_leftovers(&leftovers, false)?;
                                    }
                                }
                            }
                        }
                    }
                }
                menu::MenuAction::Optimize => {
                    let options = OptimizeOptions::default();
                    optimize::run_optimize(&options)?;
                }
                menu::MenuAction::Analyze => {
                    show_disk_analyzer(PathBuf::from("/"))?;
                }
                menu::MenuAction::Status => {
                    show_system_monitor()?;
                }
                menu::MenuAction::Purge => {
                   let options = PurgeOptions::default(); // Uses defaults
                   let artifacts = purge::scan_projects(&options.paths)?;
                    if artifacts.is_empty() {
                        println!("No artifacts found to purge.");
                    } else {
                        let items: Vec<mole_tui::selector::SelectableItem> = artifacts.into_iter()
                            .map(mole_tui::selector::SelectableItem::Artifact)
                            .collect();

                        let selection = show_selector("Select Artifacts to Purge", &items)?;
                        if selection.confirmed && !selection.selected_indices.is_empty() {
                             println!("Purging {} artifacts...", selection.selected_indices.len());
                             // TODO: Move delete logic to core potentially?
                             for idx in selection.selected_indices {
                                 if let mole_tui::selector::SelectableItem::Artifact(art) = &items[idx] {
                                    println!("Deleting {:?}...", art.path);
                                    std::fs::remove_dir_all(&art.path)?;
                                 }
                             }
                             println!("Done.");
                        } else {
                             println!("Cancelled.");
                        }
                    }
                }
                menu::MenuAction::Quit => {
                    println!("Goodbye! 👋");
                }
            }
        }
    }

    Ok(())
}
