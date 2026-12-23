use crate::progress::{emit_progress, ProgressCallback};
use crate::{download_file_verified, http_client, LauncherError, LauncherPaths, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::Semaphore;

pub const MOJANG_JAVA_RUNTIMES_URL: &str = "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaRuntimeInfo {
    pub path: String,
    pub version: String,
    pub major_version: u32,
    pub source: String,
}

/// Returns the Mojang runtime platform key for Linux and macOS.
pub fn mojang_runtime_platform() -> &'static str {
    if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "mac-os-arm64"
        } else {
            "mac-os"
        }
    } else if cfg!(target_arch = "x86") {
        "linux-i386"
    } else {
        "linux"
    }
}

/// Detects installed Java runtimes on Linux and macOS.
pub fn detect_system_javas() -> Vec<JavaRuntimeInfo> {
    let mut candidates: Vec<(PathBuf, &'static str)> = Vec::new();

    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        candidates.push((PathBuf::from(java_home).join("bin/java"), "JAVA_HOME"));
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            candidates.push((dir.join("java"), "PATH"));
        }
    }

    // Common Linux JVM locations
    if let Ok(entries) = std::fs::read_dir("/usr/lib/jvm") {
        for entry in entries.flatten() {
            candidates.push((entry.path().join("bin/java"), "system"));
        }
    }

    // Common macOS JVM locations
    if let Ok(entries) = std::fs::read_dir("/Library/Java/JavaVirtualMachines") {
        for entry in entries.flatten() {
            candidates.push((entry.path().join("Contents/Home/bin/java"), "system"));
        }
    }

    let mut seen = std::collections::HashSet::new();
    let mut found = Vec::new();

    for (path, source) in candidates {
        if !path.is_file() {
            continue;
        }
        let canonical = std::fs::canonicalize(&path).unwrap_or(path);
        if !seen.insert(canonical.clone()) {
            continue;
        }
        if let Some((ver, major)) = probe_java_version(&canonical) {
            found.push(JavaRuntimeInfo {
                path: canonical.display().to_string(),
                version: ver,
                major_version: major,
                source: source.to_string(),
            });
        }
    }

    found.sort_by(|a, b| b.major_version.cmp(&a.major_version));
    found
}

pub fn probe_java_version(java_bin: &Path) -> Option<(String, u32)> {
    let output = Command::new(java_bin).arg("-version").output().ok()?;
    let text = format!(
        "{}
{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    parse_java_version_output(&text)
}

pub fn parse_java_version_output(output: &str) -> Option<(String, u32)> {
    for line in output.lines() {
        if let Some(start) = line.find('"') {
            let rest = &line[start + 1..];
            if let Some(end) = rest.find('"') {
                let ver = &rest[..end];
                let major = parse_major_version(ver)?;
                return Some((ver.to_string(), major));
            }
        }
    }
    None
}

pub fn parse_major_version(ver: &str) -> Option<u32> {
    let mut parts = ver.split('.');
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

#[derive(Debug, Deserialize)]
struct RuntimeEntry {
    manifest: RuntimeManifestRef,
}

#[derive(Debug, Deserialize)]
struct RuntimeManifestRef {
    sha1: String,
    url: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeFilesManifest {
    files: HashMap<String, RuntimeFileEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum RuntimeFileEntry {
    Directory,
    File {
        #[serde(default)]
        executable: bool,
        downloads: RuntimeFileDownloads,
    },
    Link {
        target: String,
    },
}

#[derive(Debug, Deserialize)]
struct RuntimeFileDownloads {
    raw: RuntimeRawDownload,
}

#[derive(Debug, Deserialize)]
struct RuntimeRawDownload {
    sha1: String,
    url: String,
}

/// Ensures the requested Mojang Java runtime component (e.g. `java-runtime-delta`,
/// `java-runtime-gamma`) is downloaded under `<data_dir>/runtimes/<platform>/<component>`
/// and returns the path to its `java` binary.
pub async fn ensure_mojang_java_runtime(
    paths: &LauncherPaths,
    component: &str,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<PathBuf> {
    let platform = mojang_runtime_platform();
    let runtime_root = paths.runtimes_dir().join(platform).join(component);
    let java_bin = find_java_bin_in_runtime(&runtime_root);
    if let Some(bin) = java_bin {
        if bin.exists() {
            return Ok(bin);
        }
    }

    emit_progress(
        &progress,
        task_id,
        "java",
        format!("Fetching Mojang Java runtime ({component})"),
        0,
        1,
    );

    let client = http_client()?;
    let all: HashMap<String, HashMap<String, Vec<RuntimeEntry>>> = client
        .get(MOJANG_JAVA_RUNTIMES_URL)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let platform_map = all.get(platform).ok_or_else(|| {
        LauncherError::Java(format!(
            "No Mojang Java runtimes published for platform {platform}"
        ))
    })?;

    let entries = platform_map
        .get(component)
        .filter(|v| !v.is_empty())
        .or_else(|| platform_map.get("java-runtime-delta").filter(|v| !v.is_empty()))
        .or_else(|| platform_map.get("java-runtime-gamma").filter(|v| !v.is_empty()))
        .ok_or_else(|| {
            LauncherError::Java(format!(
                "Mojang Java component {component} not available for {platform}"
            ))
        })?;

    let manifest_ref = &entries[0].manifest;
    let manifest_bytes = client
        .get(&manifest_ref.url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let actual_sha1 = crate::sha1_bytes(&manifest_bytes);
    if !actual_sha1.eq_ignore_ascii_case(&manifest_ref.sha1) {
        return Err(LauncherError::ChecksumMismatch {
            path: manifest_ref.url.clone(),
            expected: manifest_ref.sha1.clone(),
            actual: actual_sha1,
        });
    }

    let manifest: RuntimeFilesManifest = serde_json::from_slice(&manifest_bytes)?;
    tokio::fs::create_dir_all(&runtime_root).await?;

    let mut file_jobs = Vec::new();
    let mut links = Vec::new();

    for (rel_path, entry) in manifest.files {
        let full_path = runtime_root.join(&rel_path);
        match entry {
            RuntimeFileEntry::Directory => {
                tokio::fs::create_dir_all(&full_path).await?;
            }
            RuntimeFileEntry::File {
                executable,
                downloads,
            } => {
                file_jobs.push((full_path, downloads.raw.url, downloads.raw.sha1, executable));
            }
            RuntimeFileEntry::Link { target } => {
                links.push((full_path, target));
            }
        }
    }

    let total = file_jobs.len() as u64;
    let sem = Arc::new(Semaphore::new(12));
    let done = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::with_capacity(file_jobs.len());

    for (dest, url, sha1, executable) in file_jobs {
        let sem = sem.clone();
        let client = client.clone();
        let done = done.clone();
        let progress = progress.clone();
        let task_id = task_id.to_string();
        let comp = component.to_string();
        handles.push(tokio::spawn(async move {
            let _permit = sem
                .acquire_owned()
                .await
                .map_err(|_| LauncherError::Java("Java download semaphore closed".into()))?;
            download_file_verified(&client, &url, &dest, Some(&sha1)).await?;
            if executable {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let perms = std::fs::Permissions::from_mode(0o755);
                    let _ = std::fs::set_permissions(&dest, perms);
                }
            }
            let c = done.fetch_add(1, Ordering::Relaxed) + 1;
            if c == total || c % 15 == 0 {
                emit_progress(
                    &progress,
                    task_id,
                    "java",
                    format!("Downloading Java ({comp})"),
                    c,
                    total,
                );
            }
            Ok::<(), LauncherError>(())
        }));
    }

    for h in handles {
        h.await
            .map_err(|e| LauncherError::Java(format!("Java download task failed: {e}")))??;
    }

    #[cfg(unix)]
    for (link_path, target) in links {
        if let Some(parent) = link_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if !link_path.exists() {
            let _ = std::os::unix::fs::symlink(target, &link_path);
        }
    }

    find_java_bin_in_runtime(&runtime_root).ok_or_else(|| {
        LauncherError::Java(format!(
            "Downloaded runtime {component} but could not locate bin/java"
        ))
    })
}

fn find_java_bin_in_runtime(root: &Path) -> Option<PathBuf> {
    let direct = root.join("bin/java");
    if direct.exists() {
        return Some(direct);
    }
    let mac_bundle = root.join("jre.bundle/Contents/Home/bin/java");
    if mac_bundle.exists() {
        return Some(mac_bundle);
    }
    None
}

/// Resolves the best Java binary for a version:
/// 1. Explicit instance/global override if set and exists
/// 2. Matching system Java (>= required_major)
/// 3. Download Mojang runtime component automatically
pub async fn resolve_java_for_version(
    paths: &LauncherPaths,
    override_path: Option<&str>,
    component: Option<&str>,
    required_major: u32,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<PathBuf> {
    if let Some(ovr) = override_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(ovr);
        if p.is_file() {
            return Ok(p);
        }
        return Err(LauncherError::Java(format!(
            "Configured Java override does not exist: {ovr}"
        )));
    }

    let comp = component.unwrap_or(if required_major >= 21 {
        "java-runtime-delta"
    } else if required_major >= 17 {
        "java-runtime-gamma"
    } else {
        "jre-legacy"
    });

    // Prefer already-downloaded Mojang runtime for exact compatibility
    let runtime_root = paths
        .runtimes_dir()
        .join(mojang_runtime_platform())
        .join(comp);
    if let Some(bin) = find_java_bin_in_runtime(&runtime_root) {
        return Ok(bin);
    }

    // Check system Java matching the required major version
    let system_javas = detect_system_javas();
    if let Some(exact) = system_javas
        .iter()
        .find(|j| j.major_version == required_major)
    {
        return Ok(PathBuf::from(&exact.path));
    }
    if required_major >= 17 {
        if let Some(newer) = system_javas
            .iter()
            .find(|j| j.major_version >= required_major)
        {
            return Ok(PathBuf::from(&newer.path));
        }
    }

    // Otherwise download Mojang's official runtime
    ensure_mojang_java_runtime(paths, comp, task_id, progress).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_modern_and_legacy_java_versions() {
        let modern = r#"openjdk version "21.0.5" 2024-10-15
OpenJDK Runtime Environment (build 21.0.5+11)"#;
        assert_eq!(
            parse_java_version_output(modern),
            Some(("21.0.5".into(), 21))
        );

        let legacy = r#"java version "1.8.0_421"
Java(TM) SE Runtime Environment (build 1.8.0_421-b09)"#;
        assert_eq!(
            parse_java_version_output(legacy),
            Some(("1.8.0_421".into(), 8))
        );
    }
}
