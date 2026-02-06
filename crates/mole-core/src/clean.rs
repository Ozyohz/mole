use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use crate::utils::{format_size, is_protected, is_whitelisted};

#[derive(Debug, Clone)]
pub struct CleanOptions {
    pub dry_run: bool,
    pub debug: bool,
    pub whitelist: Vec<PathBuf>,
}

impl Default for CleanOptions {
    fn default() -> Self {
        Self {
            dry_run: false,
            debug: false,
            whitelist: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CleanResult {
    pub category: String,
    pub files_removed: usize,
    pub space_freed: u64,
    pub errors: Vec<String>,
}

impl CleanResult {
    fn new(category: impl Into<String>) -> Self {
        Self {
            category: category.into(),
            files_removed: 0,
            space_freed: 0,
            errors: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct CleanSummary {
    pub results: Vec<CleanResult>,
    pub total_space_freed: u64,
}

impl CleanSummary {
    fn new() -> Self {
        Self {
            results: Vec::new(),
            total_space_freed: 0,
        }
    }

    fn add_result(&mut self, result: CleanResult) {
        self.total_space_freed += result.space_freed;
        self.results.push(result);
    }

    fn print_summary(&self) {
        println!("\n{}", "=".repeat(70));
        println!("Cleanup Summary");
        println!("{}", "=".repeat(70));
        
        for result in &self.results {
            if result.files_removed > 0 || result.space_freed > 0 {
                println!(
                    "✓ {}: {} files, {} freed",
                    result.category,
                    result.files_removed,
                    format_size(result.space_freed)
                );
            }
            
            for error in &result.errors {
                println!("  ⚠ {}", error);
            }
        }
        
        println!("{}", "=".repeat(70));
        println!(
            "Total space freed: {}",
            format_size(self.total_space_freed)
        );
        println!("{}", "=".repeat(70));
    }
}

pub fn run_clean(options: &CleanOptions) -> Result<()> {
    if options.dry_run {
        println!("🔍 Dry-run mode: Scanning for cleanable items...\n");
    } else {
        println!("🧹 Starting deep system cleanup...\n");
    }

    let mut summary = CleanSummary::new();

    // Run all cleanup functions
    summary.add_result(clean_pacman_cache(options)?);
    summary.add_result(clean_aur_cache(options)?);
    summary.add_result(clean_browser_cache(options)?);
    summary.add_result(clean_thumbnails(options)?);
    summary.add_result(clean_trash(options)?);
    summary.add_result(clean_temp_files(options)?);
    
    // System logs require sudo, skip in dry-run or handle separately
    if !options.dry_run {
        summary.add_result(clean_system_logs(options)?);
    }

    summary.print_summary();
    Ok(())
}

fn clean_pacman_cache(options: &CleanOptions) -> Result<CleanResult> {
    let mut result = CleanResult::new("Pacman Cache");
    
    println!("📦 Cleaning pacman cache...");
    
    let cache_dir = Path::new("/var/cache/pacman/pkg");
    if !cache_dir.exists() {
        return Ok(result);
    }

    // Try using paccache if available
    if Command::new("which").arg("paccache").output().is_ok() {
        if options.dry_run {
            println!("  Would run: paccache -rk3 (keep 3 versions)");
        } else {
            let output = Command::new("sudo")
                .args(&["paccache", "-rk3"])
                .output()
                .context("Failed to run paccache")?;
            
            if output.status.success() {
                println!("  ✓ Ran paccache successfully");
            } else {
                result.errors.push("Failed to run paccache".to_string());
            }
        }
    } else {
        // Manual cleanup: count old packages
        if let Ok(entries) = fs::read_dir(cache_dir) {
            for entry in entries.flatten() {
                if let Ok(metadata) = entry.metadata() {
                    if metadata.is_file() {
                        result.files_removed += 1;
                        result.space_freed += metadata.len();
                    }
                }
            }
        }
        
        if options.dry_run {
            println!("  Found {} old packages ({} total)", 
                result.files_removed, 
                format_size(result.space_freed)
            );
        }
    }

    Ok(result)
}

fn clean_aur_cache(options: &CleanOptions) -> Result<CleanResult> {
    let mut result = CleanResult::new("AUR Cache");
    
    println!("📦 Cleaning AUR helper cache...");
    
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
    let aur_caches = vec![
        PathBuf::from(&home).join(".cache/yay"),
        PathBuf::from(&home).join(".cache/paru"),
    ];

    for cache_dir in aur_caches {
        if !cache_dir.exists() {
            continue;
        }

        if let Ok(size) = calculate_dir_size(&cache_dir) {
            result.space_freed += size;
            
            if options.dry_run {
                println!("  Would remove: {} ({})", 
                    cache_dir.display(), 
                    format_size(size)
                );
            } else {
                if let Err(e) = fs::remove_dir_all(&cache_dir) {
                    result.errors.push(format!("Failed to remove {}: {}", cache_dir.display(), e));
                } else {
                    result.files_removed += 1;
                    println!("  ✓ Removed {}", cache_dir.display());
                }
            }
        }
    }

    Ok(result)
}

fn clean_browser_cache(options: &CleanOptions) -> Result<CleanResult> {
    let mut result = CleanResult::new("Browser Cache");
    
    println!("🌐 Cleaning browser cache...");
    
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
    let browser_caches = vec![
        PathBuf::from(&home).join(".cache/mozilla/firefox"),
        PathBuf::from(&home).join(".cache/google-chrome"),
        PathBuf::from(&home).join(".cache/chromium"),
        PathBuf::from(&home).join(".cache/BraveSoftware"),
    ];

    for cache_dir in browser_caches {
        if !cache_dir.exists() {
            continue;
        }

        if is_whitelisted(&cache_dir, &options.whitelist) {
            println!("  ⊘ Skipped (whitelisted): {}", cache_dir.display());
            continue;
        }

        if let Ok(size) = calculate_dir_size(&cache_dir) {
            result.space_freed += size;
            
            if options.dry_run {
                println!("  Would remove: {} ({})", 
                    cache_dir.display(), 
                    format_size(size)
                );
            } else {
                if let Err(e) = fs::remove_dir_all(&cache_dir) {
                    result.errors.push(format!("Failed to remove {}: {}", cache_dir.display(), e));
                } else {
                    result.files_removed += 1;
                    println!("  ✓ Removed {}", cache_dir.display());
                }
            }
        }
    }

    Ok(result)
}

fn clean_thumbnails(options: &CleanOptions) -> Result<CleanResult> {
    let mut result = CleanResult::new("Thumbnail Cache");
    
    println!("🖼️  Cleaning thumbnail cache...");
    
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
    let thumb_dir = PathBuf::from(&home).join(".cache/thumbnails");

    if !thumb_dir.exists() {
        return Ok(result);
    }

    if let Ok(size) = calculate_dir_size(&thumb_dir) {
        result.space_freed = size;
        
        if options.dry_run {
            println!("  Would remove: {} ({})", 
                thumb_dir.display(), 
                format_size(size)
            );
        } else {
            if let Err(e) = fs::remove_dir_all(&thumb_dir) {
                result.errors.push(format!("Failed to remove thumbnails: {}", e));
            } else {
                result.files_removed = 1;
                println!("  ✓ Removed thumbnail cache");
            }
        }
    }

    Ok(result)
}

fn clean_trash(options: &CleanOptions) -> Result<CleanResult> {
    let mut result = CleanResult::new("Trash");
    
    println!("🗑️  Cleaning trash...");
    
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
    let trash_dir = PathBuf::from(&home).join(".local/share/Trash");

    if !trash_dir.exists() {
        return Ok(result);
    }

    if let Ok(size) = calculate_dir_size(&trash_dir) {
        result.space_freed = size;
        
        if options.dry_run {
            println!("  Would empty trash: {}", format_size(size));
        } else {
            // Remove contents but keep the directory structure
            for subdir in &["files", "info"] {
                let dir = trash_dir.join(subdir);
                if dir.exists() {
                    if let Err(e) = fs::remove_dir_all(&dir) {
                        result.errors.push(format!("Failed to empty trash: {}", e));
                    } else {
                        fs::create_dir(&dir).ok();
                        result.files_removed += 1;
                    }
                }
            }
            println!("  ✓ Emptied trash");
        }
    }

    Ok(result)
}

fn clean_temp_files(options: &CleanOptions) -> Result<CleanResult> {
    let mut result = CleanResult::new("Temporary Files");
    
    println!("🗂️  Cleaning temporary files...");
    
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
    let user_cache = PathBuf::from(&home).join(".cache");

    if !user_cache.exists() {
        return Ok(result);
    }

    // Clean old files in .cache (older than 30 days)
    let now = std::time::SystemTime::now();
    let thirty_days = std::time::Duration::from_secs(30 * 24 * 60 * 60);

    for entry in WalkDir::new(&user_cache)
        .max_depth(2)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            if let Ok(metadata) = entry.metadata() {
                if let Ok(modified) = metadata.modified() {
                    if let Ok(age) = now.duration_since(modified) {
                        if age > thirty_days {
                            let path = entry.path();
                            
                            if is_protected(path) || is_whitelisted(path, &options.whitelist) {
                                continue;
                            }

                            result.space_freed += metadata.len();
                            result.files_removed += 1;

                            if !options.dry_run {
                                fs::remove_file(path).ok();
                            }
                        }
                    }
                }
            }
        }
    }

    if options.dry_run {
        println!("  Would remove {} old files ({})", 
            result.files_removed, 
            format_size(result.space_freed)
        );
    } else {
        println!("  ✓ Removed {} old files", result.files_removed);
    }

    Ok(result)
}

fn clean_system_logs(options: &CleanOptions) -> Result<CleanResult> {
    let mut result = CleanResult::new("System Logs");
    
    println!("📋 Cleaning system logs...");
    
    // Clean journalctl logs (keep last 7 days)
    if options.dry_run {
        println!("  Would run: journalctl --vacuum-time=7d");
    } else {
        let output = Command::new("sudo")
            .args(&["journalctl", "--vacuum-time=7d"])
            .output();
        
        match output {
            Ok(out) if out.status.success() => {
                println!("  ✓ Cleaned journal logs");
                result.files_removed = 1;
            }
            _ => {
                result.errors.push("Failed to clean journal logs".to_string());
            }
        }
    }

    Ok(result)
}

// Helper function to calculate directory size
fn calculate_dir_size(path: &Path) -> Result<u64> {
    let mut total_size = 0u64;
    
    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            if let Ok(metadata) = entry.metadata() {
                total_size += metadata.len();
            }
        }
    }
    
    Ok(total_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_dry_run() {
        let options = CleanOptions {
            dry_run: true,
            ..Default::default()
        };
        assert!(run_clean(&options).is_ok());
    }

    #[test]
    fn test_clean_result_new() {
        let result = CleanResult::new("Test");
        assert_eq!(result.category, "Test");
        assert_eq!(result.files_removed, 0);
        assert_eq!(result.space_freed, 0);
    }

    #[test]
    fn test_clean_summary() {
        let mut summary = CleanSummary::new();
        let mut result = CleanResult::new("Test");
        result.space_freed = 1024;
        summary.add_result(result);
        assert_eq!(summary.total_space_freed, 1024);
    }
}
