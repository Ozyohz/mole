use anyhow::Result;
use std::path::{Path, PathBuf};
use std::fs;

#[derive(Debug, Clone)]
pub struct AnalyzeOptions {
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub enum EntryType {
    File,
    Directory,
}

#[derive(Debug, Clone)]
pub struct DirEntry {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub entry_type: EntryType,
    pub children: Option<Vec<DirEntry>>, // Only for directories, scanning simplistic first-level or recursive?
    // For a full interactive tree, we might scan one level at a time or full recursive.
    // Full recursive can be slow for / . Let's stick to "scan on demand" or "scan depth X".
    // Actually for ncdu style, we usually need full size of current dir.
}

impl DirEntry {
    pub fn is_dir(&self) -> bool {
        matches!(self.entry_type, EntryType::Directory)
    }
}

pub fn scan_directory(path: &Path) -> Result<Vec<DirEntry>> {
    let mut entries = Vec::new();

    if !path.exists() {
        return Ok(entries);
    }

    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = entry.metadata()?;
        
        let (entry_type, size) = if metadata.is_dir() {
            (EntryType::Directory, get_dir_size(&path)?)
        } else {
            (EntryType::File, metadata.len())
        };

        entries.push(DirEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            path,
            size,
            entry_type,
            children: None, // We don't pre-populate children recursive here for performance, TUI will dive in.
        });
    }

    // Sort by size descending
    entries.sort_by(|a, b| b.size.cmp(&a.size));

    Ok(entries)
}

// Helper to get directory size (recursive, can be slow)
// Optim: Maybe parallelize or limit depth if too slow? 
// For "analyze", accuracy is key.
pub fn get_dir_size(path: &Path) -> Result<u64> {
    let mut size = 0;
    // WalkDir is efficient
    for entry in walkdir::WalkDir::new(path).min_depth(1).into_iter().filter_map(|e| e.ok()) {
        if let Ok(metadata) = entry.metadata() {
            if metadata.is_file() {
                size += metadata.len();
            }
        }
    }
    Ok(size)
}

pub fn run_analyze(_options: &AnalyzeOptions) -> Result<()> {
    // This function is mostly a placeholder for CLI non-interactive mode if any.
    // The main show is in TUI.
    println!("Analyze core logic ready. Use TUI for interaction.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_scan_directory() {
        let temp = TempDir::new().unwrap();
        let root = temp.path();
        
        let file1 = root.join("file1.txt");
        std::fs::write(&file1, "hello").unwrap(); // 5 bytes
        
        let sub = root.join("subdir");
        std::fs::create_dir(&sub).unwrap();
        let file2 = sub.join("file2.txt");
        std::fs::write(&file2, "world").unwrap(); // 5 bytes
        
        let entries = scan_directory(root).unwrap();
        
        // Scan depth 1 means we see file1 and subdir
        assert_eq!(entries.len(), 2); 
        
        // Find subdir
        let subdir_entry = entries.iter().find(|e| e.name == "subdir").unwrap();
        assert!(subdir_entry.is_dir());
        // Simple scan calculates recursive size for dir
        assert_eq!(subdir_entry.size, 5); 
        
        let file_entry = entries.iter().find(|e| e.name == "file1.txt").unwrap();
        assert!(!file_entry.is_dir());
        assert_eq!(file_entry.size, 5);
    }
}
