use std::path::{Path, PathBuf};

/// Check if a path is protected (system critical paths)
pub fn is_protected(path: &Path) -> bool {
    let protected_paths = [
        "/bin",
        "/boot",
        "/dev",
        "/etc",
        "/lib",
        "/lib64",
        "/proc",
        "/root",
        "/sbin",
        "/sys",
        "/usr",
    ];

    let path_str = path.to_string_lossy();
    
    // Check if path is exactly "/" or starts with a protected path followed by "/"
    if path_str == "/" {
        return true;
    }
    
    protected_paths.iter().any(|&p| {
        path_str == p || path_str.starts_with(&format!("{}/", p))
    })
}

/// Check if a path is whitelisted
pub fn is_whitelisted(path: &Path, whitelist: &[PathBuf]) -> bool {
    whitelist.iter().any(|w| path.starts_with(w))
}

/// Format bytes to human-readable size
pub fn format_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_index = 0;

    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }

    format!("{:.1} {}", size, UNITS[unit_index])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_protected() {
        assert!(is_protected(Path::new("/etc/passwd")));
        assert!(is_protected(Path::new("/usr/bin/ls")));
        assert!(!is_protected(Path::new("/home/user/.cache")));
    }

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1024 * 1024), "1.0 MB");
        assert_eq!(format_size(1024 * 1024 * 1024), "1.0 GB");
    }
}
