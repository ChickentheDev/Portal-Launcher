use crate::Result;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherConfig {
    #[serde(default)]
    pub curseforge_api_key: Option<String>,
    #[serde(default)]
    pub java_path_override: Option<String>,
    #[serde(default = "default_memory_mb")]
    pub default_memory_mb: u32,
    /// Optional Azure AD application client_id for Microsoft device-code sign-in.
    /// Empty by default because Microsoft requires app registration + Mojang approval.
    #[serde(default)]
    pub ms_client_id: Option<String>,
}

fn default_memory_mb() -> u32 {
    2048
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            curseforge_api_key: None,
            java_path_override: None,
            default_memory_mb: default_memory_mb(),
            ms_client_id: None,
        }
    }
}

impl fmt::Debug for LauncherConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LauncherConfig")
            .field(
                "curseforge_api_key",
                &self.curseforge_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("java_path_override", &self.java_path_override)
            .field("default_memory_mb", &self.default_memory_mb)
            .field("ms_client_id", &self.ms_client_id)
            .finish()
    }
}

impl LauncherConfig {
    /// Returns the effective CurseForge API key from config or `CURSEFORGE_API_KEY` env var.
    pub fn effective_curseforge_key(&self) -> Option<String> {
        if let Some(ref key) = self.curseforge_api_key {
            let trimmed = key.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        if let Ok(env_key) = std::env::var("CURSEFORGE_API_KEY") {
            let trimmed = env_key.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        None
    }

    pub fn load(config_dir: &Path) -> Result<Self> {
        let path = Self::file_path(config_dir);
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(&path)?;
        let cfg: Self = serde_json::from_str(&raw)?;
        Ok(cfg)
    }

    pub fn save(&self, config_dir: &Path) -> Result<()> {
        std::fs::create_dir_all(config_dir)?;
        let path = Self::file_path(config_dir);
        let serialized = serde_json::to_string_pretty(self)?;
        write_secret_file(&path, serialized.as_bytes())
    }

    pub fn file_path(config_dir: &Path) -> PathBuf {
        config_dir.join("settings.json")
    }
}

/// Writes sensitive data to disk with `0600` permissions on Unix systems.
pub fn write_secret_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_and_redaction() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = LauncherConfig {
            curseforge_api_key: Some("super-secret-cf-key".into()),
            java_path_override: Some("/usr/bin/java".into()),
            default_memory_mb: 4096,
            ms_client_id: None,
        };
        cfg.save(dir.path()).unwrap();

        let debug_str = format!("{:?}", cfg);
        assert!(!debug_str.contains("super-secret-cf-key"));
        assert!(debug_str.contains("[REDACTED]"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let meta = std::fs::metadata(LauncherConfig::file_path(dir.path())).unwrap();
            assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        }

        let loaded = LauncherConfig::load(dir.path()).unwrap();
        assert_eq!(
            loaded.curseforge_api_key.as_deref(),
            Some("super-secret-cf-key")
        );
        assert_eq!(loaded.default_memory_mb, 4096);
    }
}
