pub mod auth;
pub mod config;
pub mod instances;
pub mod java;
pub mod launch;
pub mod loaders;
pub mod manifest;
pub mod mods;
pub mod progress;

use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const USER_AGENT: &str =
    "ChickentheDev/Portal-Launcher/0.1.0 (https://github.com/ChickentheDev/Portal-Launcher)";

pub const LAUNCHER_NAME: &str = "Portal Launcher";
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Error)]
pub enum LauncherError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("Checksum mismatch for {path}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        path: String,
        expected: String,
        actual: String,
    },
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Authentication error: {0}")]
    Auth(String),
    #[error("Microsoft sign-in is not configured. An Azure AD app registration approved by Mojang is required; use an offline profile in the meantime.")]
    MicrosoftAuthNotConfigured,
    #[error("CurseForge API key is not configured. Add your API key in Settings or set CURSEFORGE_API_KEY.")]
    CurseForgeKeyMissing,
    #[error("Author disallows third-party download for {name}. Download manually from: {url}")]
    CurseForgeThirdPartyBlocked { name: String, url: String },
    #[error("Java runtime error: {0}")]
    Java(String),
    #[error("Mod loader error: {0}")]
    Loader(String),
    #[error("Launch error: {0}")]
    Launch(String),
}

pub type Result<T> = std::result::Result<T, LauncherError>;

/// Standard platform directories for Portal Launcher (Linux & macOS).
#[derive(Debug, Clone)]
pub struct LauncherPaths {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
}

impl LauncherPaths {
    pub fn default_paths() -> Result<Self> {
        let data_base = dirs::data_dir().ok_or_else(|| {
            LauncherError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Could not determine platform data directory",
            ))
        })?;
        let config_base = dirs::config_dir().unwrap_or_else(|| data_base.clone());
        Ok(Self {
            data_dir: data_base.join("portal-launcher"),
            config_dir: config_base.join("portal-launcher"),
        })
    }

    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            data_dir: root.join("data"),
            config_dir: root.join("config"),
        }
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.data_dir.join("versions")
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.data_dir.join("libraries")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.data_dir.join("assets")
    }

    pub fn runtimes_dir(&self) -> PathBuf {
        self.data_dir.join("runtimes")
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.data_dir.join("instances")
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        for dir in [
            &self.data_dir,
            &self.config_dir,
            &self.versions_dir(),
            &self.libraries_dir(),
            &self.assets_dir(),
            &self.runtimes_dir(),
            &self.instances_dir(),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

pub fn http_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(120))
        .build()?)
}

pub fn sha1_file(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    let mut hasher = Sha1::new();
    hasher.update(&bytes);
    Ok(hex::encode(hasher.finalize()))
}

pub fn sha1_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Downloads a file to `dest`, skipping if it already exists and matches `expected_sha1`.
pub async fn download_file_verified(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
) -> Result<()> {
    if dest.exists() {
        if let Some(expected) = expected_sha1 {
            if let Ok(actual) = sha1_file(dest) {
                if actual.eq_ignore_ascii_case(expected) {
                    return Ok(());
                }
            }
        } else {
            return Ok(());
        }
    }

    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let resp = client.get(url).send().await?.error_for_status()?;
    let bytes = resp.bytes().await?;

    if let Some(expected) = expected_sha1 {
        let actual = sha1_bytes(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(LauncherError::ChecksumMismatch {
                path: dest.display().to_string(),
                expected: expected.to_string(),
                actual,
            });
        }
    }

    let tmp_path = dest.with_extension("part");
    tokio::fs::write(&tmp_path, &bytes).await?;
    tokio::fs::rename(&tmp_path, dest).await?;
    Ok(())
}
