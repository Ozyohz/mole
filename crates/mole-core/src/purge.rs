use anyhow::Result;
use std::path::PathBuf;
use std::time::{SystemTime, Duration};
use walkdir::WalkDir;
use serde::{Serialize, Deserialize};
use std::fmt;

#[derive(Debug, Clone)]
pub struct PurgeOptions {
    pub paths: Vec<PathBuf>,
    pub dry_run: bool,
}

impl Default for PurgeOptions {
    fn default() -> Self {
        Self {
            paths: vec![
                PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Projects"),
                PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("dev"),
                PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("GitHub"),
            ],
            dry_run: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ArtifactType {
    NodeModules,
    RustTarget,
    PythonCache,
    PythonVenv,
    BuildDir,
    DistDir,
    Unknown,
}

impl fmt::Display for ArtifactType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArtifactType::NodeModules => write!(f, "node_modules"),
            ArtifactType::RustTarget => write!(f, "target"),
            ArtifactType::PythonCache => write!(f, "__pycache__"),
            ArtifactType::PythonVenv => write!(f, "venv"),
            ArtifactType::BuildDir => write!(f, "build"),
            ArtifactType::DistDir => write!(f, "dist"),
            ArtifactType::Unknown => write!(f, "unknown"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProjectArtifact {
    pub path: PathBuf,
    pub artifact_type: ArtifactType,
    pub size: u64,
    pub modified_days_ago: u64,
}

pub fn scan_projects(paths: &[PathBuf]) -> Result<Vec<ProjectArtifact>> {
    let mut artifacts = Vec::new();
    let now = SystemTime::now();

    for root in paths {
        if !root.exists() {
            continue;
        }

        println!("🔍 Scanning {:?} for artifacts...", root);
        
        let mut it = WalkDir::new(root)
            .min_depth(1)
            .max_depth(5)
            .into_iter();

        loop {
            let entry = match it.next() {
                None => break,
                Some(Err(_)) => continue,
                Some(Ok(entry)) => entry,
            };

            if !entry.file_type().is_dir() {
                continue;
            }

            let file_name = entry.file_name().to_string_lossy();
            let artifact_type = match file_name.as_ref() {
                "node_modules" => Some(ArtifactType::NodeModules),
                "target" => {
                    // Start of simplistic check: is this a rust target?
                    // Check if Cargo.toml exists in parent
                    if entry.path().parent().map(|p| p.join("Cargo.toml").exists()).unwrap_or(false) {
                        Some(ArtifactType::RustTarget)
                    } else {
                        None
                    }
                },
                "__pycache__" => Some(ArtifactType::PythonCache),
                ".venv" | "venv" => Some(ArtifactType::PythonVenv),
                "build" => Some(ArtifactType::BuildDir), // Too generic? maybe check context
                "dist" => Some(ArtifactType::DistDir),   // Too generic?
                _ => None,
            };

            if let Some(atype) = artifact_type {
                let path = entry.path().to_path_buf();
                
                // Calculate size (expensive but necessary)
                let size = calculate_dir_size(&path).unwrap_or(0);
                
                // Calculate age
                let modified_days_ago = if let Ok(metadata) = entry.metadata() {
                     if let Ok(modified) = metadata.modified() {
                        now.duration_since(modified).unwrap_or(Duration::from_secs(0)).as_secs() / 86400
                     } else { 0 }
                } else { 0 };

                artifacts.push(ProjectArtifact {
                    path,
                    artifact_type: atype,
                    size,
                    modified_days_ago,
                });

                // Skip recursing into this artifact directory
                it.skip_current_dir();
            } else if file_name.starts_with('.') {
                // Skip hidden directories (like .git)
                it.skip_current_dir();
            }
        }
    }

    Ok(artifacts)
}

fn calculate_dir_size(path: &std::path::Path) -> Result<u64> {
    let mut total_size = 0;
    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        if let Ok(metadata) = entry.metadata() {
            if metadata.is_file() {
                total_size += metadata.len();
            }
        }
    }
    Ok(total_size)
}

pub fn run_purge(options: &PurgeOptions) -> Result<()> {
    if options.dry_run {
        println!("🔍 Dry-run mode: Scanning for project artifacts...\n");
    } else {
        println!("🗑️  Purging project artifacts...\n");
    }

    let artifacts = scan_projects(&options.paths)?;
    
    if artifacts.is_empty() {
        println!("No artifacts found in configured paths.");
        return Ok(());
    }

    // This is primarily for CLI non-interactive or just info listing when not plugged into TUI
    println!("Found {} artifacts:", artifacts.len());
    for art in &artifacts {
        println!("- {} ({}) [{} days old] - {:?}", 
            art.path.display(), 
            crate::utils::format_size(art.size),
            art.modified_days_ago,
            art.artifact_type
        );
    }

    if options.dry_run {
         println!("\nDry run completed.");
    } else {
         println!("\nTo delete, interactive mode (TUI) is used.");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_artifact_detection() {
        // Create a temp project structure
        // /tmp/test_project
        //   /node_modules
        //   /src
        //   /target (with Cargo.toml in parent)
        //   /__pycache__
        
        let temp = TempDir::new().unwrap();
        let root = temp.path();
        
        let node_modules = root.join("node_modules");
        fs::create_dir(&node_modules).unwrap();
        
        let rust_proj = root.join("rust_proj");
        fs::create_dir(&rust_proj).unwrap();
        fs::write(rust_proj.join("Cargo.toml"), "[package]").unwrap();
        let target = rust_proj.join("target");
        fs::create_dir(&target).unwrap();
        
        let py_proj = root.join("py_proj");
        fs::create_dir(&py_proj).unwrap();
        let pycache = py_proj.join("__pycache__");
        fs::create_dir(&pycache).unwrap();
        
        // Scan
        let artifacts = scan_projects(&[root.to_path_buf()]).unwrap();
        
        // Assertions
        assert!(artifacts.iter().any(|a| a.artifact_type == ArtifactType::NodeModules));
        assert!(artifacts.iter().any(|a| a.artifact_type == ArtifactType::RustTarget));
        assert!(artifacts.iter().any(|a| a.artifact_type == ArtifactType::PythonCache));
        
        // Ensure paths are correct
        let target_artifact = artifacts.iter().find(|a| a.artifact_type == ArtifactType::RustTarget).unwrap();
        assert_eq!(target_artifact.path, target);
    }
}
