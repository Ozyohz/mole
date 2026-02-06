use anyhow::Result;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct OptimizeOptions {
    pub dry_run: bool,
    pub debug: bool,
    pub whitelist: Vec<PathBuf>,
}

impl Default for OptimizeOptions {
    fn default() -> Self {
        Self {
            dry_run: false,
            debug: false,
            whitelist: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct OptimizeResult {
    pub name: String,
    pub status: String,
    pub details: Option<String>,
    pub success: bool,
}

impl OptimizeResult {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            status: "Pending".to_string(),
            details: None,
            success: false,
        }
    }

    fn success(mut self, msg: impl Into<String>) -> Self {
        self.status = "Success".to_string();
        self.details = Some(msg.into());
        self.success = true;
        self
    }

    fn skipped(mut self, msg: impl Into<String>) -> Self {
        self.status = "Skipped".to_string();
        self.details = Some(msg.into());
        self.success = true;
        self
    }

    fn error(mut self, msg: impl Into<String>) -> Self {
        self.status = "Failed".to_string();
        self.details = Some(msg.into());
        self.success = false;
        self
    }
}

pub fn run_optimize(options: &OptimizeOptions) -> Result<()> {
    if options.dry_run {
        println!("🔍 Dry-run mode: Checking optimization tasks...\n");
    } else {
        println!("🚀 Starting system optimization...\n");
    }

    let mut results = Vec::new();

    // 1. Rebuild Pacman DB
    results.push(rebuild_pacman_db(options));

    // 2. Clean Journal
    results.push(clean_journal(options));

    // 3. Optimize SSD (fstrim)
    results.push(optimize_ssd(options));

    // 4. Remove Orphans
    results.push(remove_orphans(options));

    // 5. Update File DB
    results.push(update_file_db(options));

    // Summary
    println!("\n{}", "=".repeat(70));
    println!("Optimization Summary");
    println!("{}", "=".repeat(70));

    for res in &results {
        let icon = if res.success { 
            if res.status == "Skipped" { "⊘" } else { "✓" } 
        } else { "⚠" };
        
        println!("{} {}: {}", icon, res.name, res.details.as_deref().unwrap_or(""));
    }
    println!("{}", "=".repeat(70));

    Ok(())
}

fn rebuild_pacman_db(options: &OptimizeOptions) -> OptimizeResult {
    let mut res = OptimizeResult::new("Pacman DB");
    println!("📦 Checking pacman database...");

    if options.dry_run {
        return res.skipped("Would run: sudo pacman-db-upgrade");
    }

    match Command::new("sudo")
        .arg("pacman-db-upgrade")
        .output() 
    {
        Ok(out) if out.status.success() => res.success("Database optimized"),
        Ok(out) => res.error(format!("Failed: {}", String::from_utf8_lossy(&out.stderr))),
        Err(e) => res.error(format!("Execution failed: {}", e)),
    }
}

fn clean_journal(options: &OptimizeOptions) -> OptimizeResult {
    let mut res = OptimizeResult::new("Systemd Journal");
    println!("📋 Checking systemd journal...");

    if options.dry_run {
        return res.skipped("Would run: sudo journalctl --vacuum-time=7d");
    }

    match Command::new("sudo")
        .args(&["journalctl", "--vacuum-time=7d"])
        .output() 
    {
        Ok(out) if out.status.success() => res.success("Journal vacuumed (7d confirmed)"),
        Ok(out) => res.error(format!("Failed: {}", String::from_utf8_lossy(&out.stderr))),
        Err(e) => res.error(format!("Execution failed: {}", e)),
    }
}

fn optimize_ssd(options: &OptimizeOptions) -> OptimizeResult {
    let mut res = OptimizeResult::new("SSD Trim");
    println!("💾 Checking filesystem trim...");

    // Basic check if fstrim is available
    if Command::new("which").arg("fstrim").output().is_err() {
        return res.skipped("fstrim tool not found");
    }

    if options.dry_run {
        return res.skipped("Would run: sudo fstrim -av");
    }

    match Command::new("sudo")
        .args(&["fstrim", "-av"])
        .output() 
    {
        Ok(out) if out.status.success() => {
            let output = String::from_utf8_lossy(&out.stdout);
            let trimmed_total: Vec<&str> = output.lines().collect();
            res.success(format!("Trimmed {} volumes", trimmed_total.len()))
        },
        Ok(out) => res.error(format!("Failed: {}", String::from_utf8_lossy(&out.stderr))),
        Err(e) => res.error(format!("Execution failed: {}", e)),
    }
}

fn remove_orphans(options: &OptimizeOptions) -> OptimizeResult {
    let mut res = OptimizeResult::new("Orphaned Packages");
    println!("👻 Checking orphaned packages...");

    // 1. Get orphans
    let orphans_out = match Command::new("pacman").args(&["-Qtdq"]).output() {
        Ok(o) => o,
        Err(_) => return res.error("Failed to query pacman"),
    };

    let orphans_list = String::from_utf8_lossy(&orphans_out.stdout);
    if orphans_list.trim().is_empty() {
        return res.success("No orphans found");
    }

    let count = orphans_list.lines().count();
    
    if options.dry_run {
        return res.skipped(format!("Would remove {} orphans: {}", count, orphans_list.replace('\n', ", ")));
    }

    // 2. Remove orphans
    println!("   Found {} orphans. Removing...", count);
    
    // Actually, passing args directly is safer than subshell magic in rust
    let args: Vec<&str> = orphans_list.lines().collect();
    
    match Command::new("sudo")
        .arg("pacman")
        .arg("-Rns")
        .arg("--noconfirm") // Use with caution, maybe make interactive or assume user reads output?
        .args(&args)
        .output()
    {
        Ok(out) if out.status.success() => res.success(format!("Removed {} orphans", count)),
        Ok(out) => res.error(format!("Failed: {}", String::from_utf8_lossy(&out.stderr))),
        Err(e) => res.error(format!("Execution failed: {}", e)),
    }
}

fn update_file_db(options: &OptimizeOptions) -> OptimizeResult {
    let mut res = OptimizeResult::new("File DB (mlocate)");
    println!("🔍 Updating file database...");

    if Command::new("which").arg("updatedb").output().is_err() {
         return res.skipped("updatedb command not found");
    }

    if options.dry_run {
        return res.skipped("Would run: sudo updatedb");
    }

    match Command::new("sudo")
        .arg("updatedb")
        .output() 
    {
        Ok(out) if out.status.success() => res.success("Locate DB updated"),
        Ok(out) => res.error(format!("Failed: {}", String::from_utf8_lossy(&out.stderr))),
        Err(e) => res.error(format!("Execution failed: {}", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_optimize_result() {
        let res = OptimizeResult::new("Test");
        assert!(!res.success);
        assert_eq!(res.status, "Pending");
    }

    #[test]
    fn test_optimize_dry_run() {
         let options = OptimizeOptions {
            dry_run: true,
            ..Default::default()
        };
        // We can't really run the full run_optimize in test env easily due to sudo calls
        // But we can check individual unit functions response
        let res = rebuild_pacman_db(&options);
        assert_eq!(res.status, "Skipped");
    }
}
