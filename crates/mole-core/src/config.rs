use std::path::{Path, PathBuf};
use std::fs;
use serde::{Deserialize, Serialize};
use anyhow::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub dry_run_default: bool,
    pub purge_paths: Vec<PathBuf>,
    pub whitelist: Vec<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dry_run_default: false,
            purge_paths: vec![
                PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Projects"),
                PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("dev"),
            ],
            whitelist: vec![
                // Default whitelist to avoid accidents?
                // For example: ~/Projects/important might be whitelisted from some ops if we implemented that logic deeply
                // Currently whitelist is mostly used for Clean module logic (if implemented)
            ],
        }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let path = Self::get_config_path();
        if !path.exists() {
            return Ok(Self::default());
        }

        let content = fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::get_config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }

    pub fn get_config_path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        Path::new(&home).join(".config").join("mole").join("config.toml")
    }

    pub fn add_whitelist(&mut self, path: PathBuf) -> Result<()> {
        if !self.whitelist.contains(&path) {
            self.whitelist.push(path);
            self.save()?;
        }
        Ok(())
    }

    pub fn remove_whitelist(&mut self, path: &Path) -> Result<()> {
        if let Some(pos) = self.whitelist.iter().position(|x| x == path) {
            self.whitelist.remove(pos);
            self.save()?;
        }
        Ok(())
    }
}

pub fn get_log_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    Path::new(&home).join(".local").join("share").join("mole").join("logs")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_config_load_save() {
        let temp = TempDir::new().unwrap();
        let config_path = temp.path().join("config.toml");
        
        let mut config = Config::default();
        config.dry_run_default = true;
        
        // Save
        let content = toml::to_string(&config).unwrap();
        fs::write(&config_path, content).unwrap();
        
        // Load (manually parsing in test since Config::load uses hardcoded path logic usually, 
        // but we can test serde)
        let loaded: Config = toml::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
        
        assert_eq!(loaded.dry_run_default, true);
    }
}
