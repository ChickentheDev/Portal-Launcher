use crate::progress::{emit_progress, ProgressCallback};
use crate::{download_file_verified, http_client, LauncherError, LauncherPaths, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::Semaphore;

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const RESOURCES_BASE_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Platform {
    pub os: &'static str,   // "linux" | "osx" | "windows"
    pub arch: &'static str, // "x86_64" | "aarch64" | "x86"
}

impl Platform {
    pub fn current() -> Self {
        let os = if cfg!(target_os = "macos") {
            "osx"
        } else if cfg!(target_os = "windows") {
            "windows"
        } else {
            "linux"
        };
        let arch = if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else if cfg!(target_arch = "x86") {
            "x86"
        } else {
            "x86_64"
        };
        Self { os, arch }
    }

    pub fn mojang_arch_token(&self) -> &'static str {
        match self.arch {
            "x86" => "x86",
            "aarch64" => "arm64",
            _ => "x64",
        }
    }

    pub fn classpath_separator(&self) -> &'static str {
        if self.os == "windows" {
            ";"
        } else {
            ":"
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub time: String,
    pub release_time: String,
    #[serde(default)]
    pub sha1: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionDetail {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    pub main_class: String,
    #[serde(default)]
    pub inherits_from: Option<String>,
    #[serde(default)]
    pub arguments: Option<VersionArguments>,
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub downloads: Option<VersionDownloads>,
    #[serde(default)]
    pub java_version: Option<JavaVersionRef>,
    #[serde(default)]
    pub libraries: Vec<Library>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionArguments {
    #[serde(default)]
    pub game: Vec<ArgumentItem>,
    #[serde(default)]
    pub jvm: Vec<ArgumentItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgumentItem {
    Simple(String),
    Conditional {
        #[serde(default)]
        rules: Vec<Rule>,
        value: StringOrVec,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StringOrVec {
    One(String),
    Many(Vec<String>),
}

impl StringOrVec {
    pub fn into_vec(self) -> Vec<String> {
        match self {
            StringOrVec::One(s) => vec![s],
            StringOrVec::Many(v) => v,
        }
    }

    pub fn as_vec(&self) -> Vec<String> {
        match self {
            StringOrVec::One(s) => vec![s.clone()],
            StringOrVec::Many(v) => v.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub action: String, // "allow" | "disallow"
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    #[serde(default)]
    pub total_size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDownloads {
    pub client: Option<DownloadArtifact>,
    pub server: Option<DownloadArtifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadArtifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersionRef {
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub extract: Option<ExtractRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<DownloadArtifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, DownloadArtifact>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractRule {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

/// Evaluates Mojang rule arrays against the target `Platform` and enabled `features`.
pub fn evaluate_rules(
    rules: &[Rule],
    platform: Platform,
    features: &HashMap<String, bool>,
) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule, platform, features) {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

fn rule_matches(rule: &Rule, platform: Platform, features: &HashMap<String, bool>) -> bool {
    if let Some(ref os_rule) = rule.os {
        if let Some(ref name) = os_rule.name {
            if name != platform.os {
                return false;
            }
        }
        if let Some(ref arch) = os_rule.arch {
            let matches_arch = match arch.as_str() {
                "x86" => platform.arch == "x86",
                "x86_64" | "x64" | "amd64" => platform.arch == "x86_64",
                "arm64" | "aarch64" => platform.arch == "aarch64",
                other => other == platform.arch,
            };
            if !matches_arch {
                return false;
            }
        }
    }
    if let Some(ref rule_features) = rule.features {
        for (k, expected) in rule_features {
            let actual = features.get(k).copied().unwrap_or(false);
            if actual != *expected {
                return false;
            }
        }
    }
    true
}

/// Converts a Maven coordinate `group:artifact:version[:classifier][@ext]` into a relative path.
pub fn maven_coord_to_path(coord: &str) -> Result<String> {
    let (base, ext) = match coord.split_once('@') {
        Some((b, e)) => (b, e),
        None => (coord, "jar"),
    };
    let parts: Vec<&str> = base.split(':').collect();
    if parts.len() < 3 || parts.len() > 4 {
        return Err(LauncherError::InvalidInput(format!(
            "Invalid Maven coordinate: {coord}"
        )));
    }
    let group_path = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let file_name = if parts.len() == 4 {
        format!("{artifact}-{version}-{}.{ext}", parts[3])
    } else {
        format!("{artifact}-{version}.{ext}")
    };
    Ok(format!("{group_path}/{artifact}/{version}/{file_name}"))
}

/// Returns `group:artifact[:classifier]` key for deduplicating libraries when merging profiles.
pub fn maven_group_artifact_key(coord: &str) -> String {
    let base = coord.split('@').next().unwrap_or(coord);
    let parts: Vec<&str> = base.split(':').collect();
    match parts.len() {
        4 => format!("{}:{}:{}", parts[0], parts[1], parts[3]),
        n if n >= 2 => format!("{}:{}", parts[0], parts[1]),
        _ => base.to_string(),
    }
}

/// Resolves a library's relative path and download URL + optional sha1.
pub fn resolve_library_artifact(lib: &Library) -> Result<Option<(String, String, Option<String>)>> {
    if let Some(ref downloads) = lib.downloads {
        if let Some(ref artifact) = downloads.artifact {
            let rel = match artifact.path {
                Some(ref p) => p.clone(),
                None => maven_coord_to_path(&lib.name)?,
            };
            if artifact.url.is_empty() {
                return Ok(None);
            }
            return Ok(Some((rel, artifact.url.clone(), artifact.sha1.clone())));
        }
    }
    // Fabric / Quilt / Forge libraries often specify only `name` + `url` (Maven repo base)
    let rel = maven_coord_to_path(&lib.name)?;
    let repo = lib
        .url
        .as_deref()
        .unwrap_or("https://libraries.minecraft.net/");
    let base = repo.trim_end_matches('/');
    let url = format!("{base}/{rel}");
    Ok(Some((rel, url, None)))
}

/// Resolves the legacy native classifier artifact for a library on `platform`, if any.
pub fn resolve_library_native(
    lib: &Library,
    platform: Platform,
) -> Option<(String, String, Option<String>)> {
    let natives = lib.natives.as_ref()?;
    let classifier_template = natives.get(platform.os)?;
    let arch_bits = if platform.arch == "x86" { "32" } else { "64" };
    let classifier = classifier_template.replace("${arch}", arch_bits);
    let downloads = lib.downloads.as_ref()?;
    let classifiers = downloads.classifiers.as_ref()?;
    let artifact = classifiers.get(&classifier)?;
    let rel = artifact
        .path
        .clone()
        .unwrap_or_else(|| format!("natives/{}-{}.jar", lib.name.replace(':', "_"), classifier));
    Some((rel, artifact.url.clone(), artifact.sha1.clone()))
}

pub fn filter_libraries_for_platform(libraries: &[Library], platform: Platform) -> Vec<&Library> {
    let features = HashMap::new();
    libraries
        .iter()
        .filter(|lib| evaluate_rules(&lib.rules, platform, &features))
        .collect()
}

/// Default TTL for the on-disk Mojang version manifest cache (30 minutes).
pub const MANIFEST_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(30 * 60);

pub async fn fetch_version_manifest() -> Result<VersionManifest> {
    let client = http_client()?;
    let resp = client
        .get(VERSION_MANIFEST_URL)
        .send()
        .await?
        .error_for_status()?;
    Ok(resp.json().await?)
}

/// Fetches Mojang's version manifest using an on-disk cache with TTL.
/// Falls back to a stale cache if the network request fails.
pub async fn fetch_version_manifest_cached(
    paths: &LauncherPaths,
    ttl: std::time::Duration,
) -> Result<VersionManifest> {
    let cache_path = paths.versions_dir().join("version_manifest_v2.json");
    let mut stale_cached: Option<VersionManifest> = None;

    if let Ok(meta) = tokio::fs::metadata(&cache_path).await {
        let is_fresh = meta
            .modified()
            .ok()
            .and_then(|m| m.elapsed().ok())
            .map(|age| age < ttl)
            .unwrap_or(false);
        if let Ok(raw) = tokio::fs::read_to_string(&cache_path).await {
            if let Ok(parsed) = serde_json::from_str::<VersionManifest>(&raw) {
                if is_fresh {
                    return Ok(parsed);
                }
                stale_cached = Some(parsed);
            }
        }
    }

    match fetch_version_manifest().await {
        Ok(manifest) => {
            if let Some(parent) = cache_path.parent() {
                let _ = tokio::fs::create_dir_all(parent).await;
            }
            if let Ok(serialized) = serde_json::to_string(&manifest) {
                let tmp = cache_path.with_extension("json.part");
                if tokio::fs::write(&tmp, serialized).await.is_ok() {
                    let _ = tokio::fs::rename(&tmp, &cache_path).await;
                }
            }
            Ok(manifest)
        }
        Err(err) => {
            if let Some(cached) = stale_cached {
                Ok(cached)
            } else {
                Err(err)
            }
        }
    }
}

pub async fn fetch_version_detail(
    paths: &LauncherPaths,
    version_id: &str,
) -> Result<VersionDetail> {
    let local_json = paths
        .versions_dir()
        .join(version_id)
        .join(format!("{version_id}.json"));
    if local_json.exists() {
        let raw = tokio::fs::read_to_string(&local_json).await?;
        if let Ok(detail) = serde_json::from_str::<VersionDetail>(&raw) {
            return Ok(detail);
        }
    }

    let manifest = fetch_version_manifest_cached(paths, MANIFEST_CACHE_TTL).await?;
    let entry = manifest
        .versions
        .into_iter()
        .find(|v| v.id == version_id)
        .ok_or_else(|| LauncherError::NotFound(format!("Minecraft version {version_id}")))?;

    let client = http_client()?;
    let raw = client
        .get(&entry.url)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;

    if let Some(parent) = local_json.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&local_json, &raw).await?;
    Ok(serde_json::from_str(&raw)?)
}

/// Ensures client JAR, all applicable libraries (including legacy natives extraction),
/// and asset index + objects are downloaded and verified for `detail`.
pub async fn ensure_version_installed(
    paths: &LauncherPaths,
    detail: &VersionDetail,
    natives_dir: &Path,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<PathBuf> {
    paths.ensure_dirs()?;
    let client = http_client()?;
    let platform = Platform::current();

    // 1. Client JAR (use inherits_from id if child profile doesn't have its own downloads.client)
    let client_id = if detail
        .downloads
        .as_ref()
        .and_then(|d| d.client.as_ref())
        .is_some()
    {
        detail.id.clone()
    } else {
        detail
            .inherits_from
            .clone()
            .unwrap_or_else(|| detail.id.clone())
    };
    let client_jar = paths
        .versions_dir()
        .join(&client_id)
        .join(format!("{client_id}.jar"));

    if let Some(client_dl) = detail.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        emit_progress(
            &progress,
            task_id,
            "client",
            format!("Downloading Minecraft {} client", detail.id),
            0,
            1,
        );
        download_file_verified(
            &client,
            &client_dl.url,
            &client_jar,
            client_dl.sha1.as_deref(),
        )
        .await?;
        emit_progress(
            &progress,
            task_id,
            "client",
            format!("Minecraft {} client ready", detail.id),
            1,
            1,
        );
    }

    // 2. Libraries + natives
    let applicable = filter_libraries_for_platform(&detail.libraries, platform);
    let mut lib_jobs: Vec<(PathBuf, String, Option<String>)> = Vec::new();
    let mut native_jars: Vec<(PathBuf, Vec<String>)> = Vec::new();

    for lib in &applicable {
        if let Some((rel, url, sha1)) = resolve_library_artifact(lib)? {
            let dest = paths.libraries_dir().join(&rel);
            lib_jobs.push((dest, url, sha1));
        }
        if let Some((rel, url, sha1)) = resolve_library_native(lib, platform) {
            let dest = paths.libraries_dir().join(&rel);
            let excludes = lib
                .extract
                .as_ref()
                .map(|e| e.exclude.clone())
                .unwrap_or_default();
            lib_jobs.push((dest.clone(), url, sha1));
            native_jars.push((dest, excludes));
        }
    }

    download_batch(
        &client,
        lib_jobs,
        task_id,
        "libraries",
        "Downloading libraries",
        8,
        progress.clone(),
    )
    .await?;

    // Extract legacy natives on the blocking pool so async workers are not stalled
    if !native_jars.is_empty() {
        tokio::fs::create_dir_all(natives_dir).await?;
        let dest = natives_dir.to_path_buf();
        tokio::task::spawn_blocking(move || -> Result<()> {
            for (jar_path, excludes) in native_jars {
                if jar_path.exists() {
                    extract_native_jar(&jar_path, &dest, &excludes)?;
                }
            }
            Ok(())
        })
        .await
        .map_err(|e| LauncherError::Launch(format!("Native extraction task panicked: {e}")))??;
    }

    // 3. Asset index + objects
    if let Some(ref asset_index_ref) = detail.asset_index {
        let index_path = paths
            .assets_dir()
            .join("indexes")
            .join(format!("{}.json", asset_index_ref.id));
        download_file_verified(
            &client,
            &asset_index_ref.url,
            &index_path,
            Some(&asset_index_ref.sha1),
        )
        .await?;

        let raw_index = tokio::fs::read_to_string(&index_path).await?;
        let index: AssetIndex = serde_json::from_str(&raw_index)?;
        let objects_dir = paths.assets_dir().join("objects");

        let mut asset_jobs: Vec<(PathBuf, String, Option<String>)> =
            Vec::with_capacity(index.objects.len());
        let mut seen = std::collections::HashSet::new();
        for obj in index.objects.values() {
            if !seen.insert(obj.hash.clone()) {
                continue;
            }
            if obj.hash.len() < 2 {
                continue;
            }
            let prefix = &obj.hash[..2];
            let dest = objects_dir.join(prefix).join(&obj.hash);
            let url = format!("{RESOURCES_BASE_URL}/{prefix}/{}", obj.hash);
            asset_jobs.push((dest, url, Some(obj.hash.clone())));
        }

        download_batch(
            &client,
            asset_jobs,
            task_id,
            "assets",
            "Downloading game assets",
            16,
            progress.clone(),
        )
        .await?;
    }

    Ok(client_jar)
}

async fn download_batch(
    client: &reqwest::Client,
    jobs: Vec<(PathBuf, String, Option<String>)>,
    task_id: &str,
    stage: &str,
    label: &str,
    concurrency: usize,
    progress: ProgressCallback,
) -> Result<()> {
    let total = jobs.len() as u64;
    if total == 0 {
        return Ok(());
    }
    emit_progress(&progress, task_id, stage, label, 0, total);
    let sem = Arc::new(Semaphore::new(concurrency));
    let done = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::with_capacity(jobs.len());

    for (dest, url, sha1) in jobs {
        let sem = sem.clone();
        let client = client.clone();
        let done = done.clone();
        let progress = progress.clone();
        let task_id = task_id.to_string();
        let stage = stage.to_string();
        let label = label.to_string();
        handles.push(tokio::spawn(async move {
            let _permit = sem
                .acquire_owned()
                .await
                .map_err(|_| LauncherError::Launch("Download semaphore closed".into()))?;
            download_file_verified(&client, &url, &dest, sha1.as_deref()).await?;
            let count = done.fetch_add(1, Ordering::Relaxed) + 1;
            if count == total || count % 10 == 0 || total < 30 {
                emit_progress(&progress, task_id, stage, label, count, total);
            }
            Ok::<(), LauncherError>(())
        }));
    }

    for handle in handles {
        handle
            .await
            .map_err(|e| LauncherError::Launch(format!("Download task panicked: {e}")))??;
    }
    emit_progress(&progress, task_id, stage, format!("{label} complete"), total, total);
    Ok(())
}

fn extract_native_jar(jar_path: &Path, dest_dir: &Path, excludes: &[String]) -> Result<()> {
    let file = std::fs::File::open(jar_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();
        if entry.is_dir() {
            continue;
        }
        if name.starts_with("META-INF/")
            || excludes.iter().any(|ex| name.starts_with(ex.as_str()))
        {
            continue;
        }
        let Some(out_rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dest_dir.join(out_rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out_file = std::fs::File::create(&out_path)?;
        std::io::copy(&mut entry, &mut out_file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_coordinate_conversion() {
        assert_eq!(
            maven_coord_to_path("org.lwjgl:lwjgl:3.3.3").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"
        );
        assert_eq!(
            maven_coord_to_path("org.lwjgl:lwjgl:3.3.3:natives-linux").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar"
        );
        assert_eq!(
            maven_coord_to_path("net.neoforged:neoforge:21.4.0:universal@zip").unwrap(),
            "net/neoforged/neoforge/21.4.0/neoforge-21.4.0-universal.zip"
        );
    }

    #[test]
    fn evaluate_os_and_feature_rules() {
        let linux_x64 = Platform {
            os: "linux",
            arch: "x86_64",
        };
        let mac_arm = Platform {
            os: "osx",
            arch: "aarch64",
        };
        let features = HashMap::new();

        // Allow all except osx
        let rules = vec![
            Rule {
                action: "allow".into(),
                os: None,
                features: None,
            },
            Rule {
                action: "disallow".into(),
                os: Some(OsRule {
                    name: Some("osx".into()),
                    arch: None,
                    version: None,
                }),
                features: None,
            },
        ];
        assert!(evaluate_rules(&rules, linux_x64, &features));
        assert!(!evaluate_rules(&rules, mac_arm, &features));

        // Allow only osx arm64
        let mac_only = vec![Rule {
            action: "allow".into(),
            os: Some(OsRule {
                name: Some("osx".into()),
                arch: Some("arm64".into()),
                version: None,
            }),
            features: None,
        }];
        assert!(!evaluate_rules(&mac_only, linux_x64, &features));
        assert!(evaluate_rules(&mac_only, mac_arm, &features));

        // Feature rule
        let mut feat_map = HashMap::new();
        feat_map.insert("is_demo_user".into(), true);
        let demo_rule = vec![Rule {
            action: "allow".into(),
            os: None,
            features: Some(feat_map),
        }];
        assert!(!evaluate_rules(&demo_rule, linux_x64, &features));
        let mut enabled = HashMap::new();
        enabled.insert("is_demo_user".into(), true);
        assert!(evaluate_rules(&demo_rule, linux_x64, &enabled));
    }

    #[test]
    fn filter_libraries_respects_os_rules() {
        let libs: Vec<Library> = serde_json::from_str(
            r#"[
              { "name": "com.example:common:1.0" },
              {
                "name": "com.example:mac-only:1.0",
                "rules": [{ "action": "allow", "os": { "name": "osx" } }]
              },
              {
                "name": "com.example:linux-only:1.0",
                "rules": [{ "action": "allow", "os": { "name": "linux" } }]
              }
            ]"#,
        )
        .unwrap();

        let linux = Platform {
            os: "linux",
            arch: "x86_64",
        };
        let filtered = filter_libraries_for_platform(&libs, linux);
        let names: Vec<&str> = filtered.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["com.example:common:1.0", "com.example:linux-only:1.0"]
        );

        let osx = Platform {
            os: "osx",
            arch: "aarch64",
        };
        let filtered_mac = filter_libraries_for_platform(&libs, osx);
        let mac_names: Vec<&str> = filtered_mac.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            mac_names,
            vec!["com.example:common:1.0", "com.example:mac-only:1.0"]
        );
    }

    #[tokio::test]
    async fn cached_manifest_returns_fresh_disk_entry() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::from_root(dir.path());
        paths.ensure_dirs().unwrap();
        let cache_path = paths.versions_dir().join("version_manifest_v2.json");
        let fixture = r#"{
            "latest": { "release": "1.21.4", "snapshot": "24w51a" },
            "versions": [
                {
                    "id": "1.21.4",
                    "type": "release",
                    "url": "https://example.invalid/1.21.4.json",
                    "time": "2026-01-01T00:00:00+00:00",
                    "releaseTime": "2026-01-01T00:00:00+00:00"
                }
            ]
        }"#;
        std::fs::write(&cache_path, fixture).unwrap();

        let manifest = fetch_version_manifest_cached(&paths, std::time::Duration::from_secs(300))
            .await
            .unwrap();
        assert_eq!(manifest.latest.release, "1.21.4");
        assert_eq!(manifest.versions.len(), 1);
    }
}
