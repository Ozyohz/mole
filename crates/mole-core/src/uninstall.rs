use anyhow::Result;
use std::path::PathBuf;
use std::process::Command;
use crate::utils::format_size;

#[derive(Debug, Clone)]
pub struct UninstallOptions {
    pub dry_run: bool,
    pub debug: bool,
}

impl Default for UninstallOptions {
    fn default() -> Self {
        Self {
            dry_run: false,
            debug: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub size: u64,
    pub description: String,
}

impl Package {
    pub fn display_size(&self) -> String {
        format_size(self.size)
    }
}

pub fn run_uninstall(_options: &UninstallOptions) -> Result<()> {
    println!("📦 fetching installed packages...");
    
    let packages = list_packages()?;
    
    if packages.is_empty() {
        println!("No packages found (or failed to parse pacman output).");
        return Ok(());
    }

    // Interactive selection needed
    println!("Found {} packages. Interactive selection not fully linked yet.", packages.len());
    
    // In a full implementation, we'd call the TUI here. 
    // Since we can't easily cross-crate call TUI logic from Core (circular dep risk if TUI depends on Core),
    // Core should just provide logic, and CLI connects them.
    // This function might be too high level if it claims to "run" everything.
    // For now, let's just print a few as example
    for pkg in packages.iter().take(5) {
        println!("- {} v{} ({})", pkg.name, pkg.version, pkg.display_size());
    }
    
    println!("... and {} more.", packages.len() - 5);
    
    // The actual "run" logic should probably be exposing these functions for CLI to use
    // But keeping existing pattern:
    Ok(())
}

pub fn list_packages() -> Result<Vec<Package>> {
    // Try using expac for better formatting if available
    let has_expac = Command::new("which").arg("expac").output().is_ok();
    
    let output = if has_expac {
        Command::new("expac")
            .arg("-Q")
            .arg("%n|%v|%m|%d")
            .output()?
    } else {
        // Fallback to pacman -Q (no size/desc easily)
        Command::new("pacman")
            .arg("-Q")
            .output()?
    };

    if !output.status.success() {
        return Ok(Vec::new());
    }

    let content = String::from_utf8_lossy(&output.stdout);
    let mut packages = Vec::new();

    for line in content.lines() {
        if has_expac {
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() >= 4 {
                packages.push(Package {
                    name: parts[0].to_string(),
                    version: parts[1].to_string(),
                    size: parts[2].parse().unwrap_or(0),
                    description: parts[3].to_string(),
                });
            }
        } else {
             let parts: Vec<&str> = line.split_whitespace().collect();
             if !parts.is_empty() {
                 packages.push(Package {
                    name: parts[0].to_string(),
                    version: parts.get(1).unwrap_or(&"?").to_string(),
                    size: 0,
                    description: "".to_string(),
                });
             }
        }
    }

    Ok(packages)
}

pub fn find_leftover_configs(pkg_name: &str) -> Vec<PathBuf> {
    let mut leftovers = Vec::new();
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
    
    // Common locations
    let search_dirs = vec![
        PathBuf::from(&home).join(".config"),
        PathBuf::from(&home).join(".local/share"),
        PathBuf::from(&home).join(".cache"),
    ];

    for dir in search_dirs {
        if !dir.exists() { continue; }
        
        let target = dir.join(pkg_name);
        if target.exists() {
            leftovers.push(target);
        }
        
        // Also check for dotfiles directly in home? (Bad practice but exists)
        // Ignoring for safety
    }

    leftovers
}

pub fn uninstall_package(pkg: &str, dry_run: bool) -> Result<()> {
    println!("🗑️  Uninstalling {}...", pkg);
    
    if dry_run {
         println!("  Would run: sudo pacman -Rns {}", pkg);
         return Ok(());
    }
    
    let status = Command::new("sudo")
        .args(&["pacman", "-Rns", pkg, "--noconfirm"])
        .status()?;
        
    if !status.success() {
        return Err(anyhow::anyhow!("Pacman uninstall failed"));
    }
    
    println!("  ✓ Package removed");
    Ok(())
}

pub fn clean_leftovers(paths: &[PathBuf], dry_run: bool) -> Result<()> {
    if paths.is_empty() { return Ok(()); }
    
    println!("🧹 Cleaning leftover configs...");
    for path in paths {
        println!("  - {:?}", path);
        if !dry_run {
            if path.is_dir() {
                std::fs::remove_dir_all(path)?;
            } else {
                std::fs::remove_file(path)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_package_display_size() {
        let pkg = Package {
            name: "test".to_string(),
            version: "1.0".to_string(),
            size: 1024 * 1024 * 10, // 10 MiB
            description: "test package".to_string(),
        };
        assert_eq!(pkg.display_size(), "10.0 MB");
    }

    #[test]
    fn test_find_leftover_configs() {
        // Just verify it runs safely
        let leftovers = find_leftover_configs("nonexistent_package_12345");
        assert!(leftovers.is_empty());
    }
}
