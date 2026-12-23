use crate::manifest::{
    maven_group_artifact_key, ArgumentItem, Library, VersionArguments, VersionDetail,
};
use crate::progress::{emit_progress, ProgressCallback};
use crate::{download_file_verified, http_client, LauncherError, LauncherPaths, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModLoader {
    Vanilla,
    Fabric,
    Quilt,
    NeoForge,
    Forge,
}

impl ModLoader {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModLoader::Vanilla => "vanilla",
            ModLoader::Fabric => "fabric",
            ModLoader::Quilt => "quilt",
            ModLoader::NeoForge => "neoforge",
            ModLoader::Forge => "forge",
        }
    }

    pub fn modrinth_category(&self) -> Option<&'static str> {
        match self {
            ModLoader::Vanilla => None,
            ModLoader::Fabric => Some("fabric"),
            ModLoader::Quilt => Some("quilt"),
            ModLoader::NeoForge => Some("neoforge"),
            ModLoader::Forge => Some("forge"),
        }
    }

    /// CurseForge modLoaderType integer: 1=Forge, 4=Fabric, 5=Quilt, 6=NeoForge
    pub fn curseforge_loader_type(&self) -> Option<u32> {
        match self {
            ModLoader::Vanilla => None,
            ModLoader::Forge => Some(1),
            ModLoader::Fabric => Some(4),
            ModLoader::Quilt => Some(5),
            ModLoader::NeoForge => Some(6),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersionInfo {
    pub version: String,
    pub stable: bool,
}

/// Lists available loader versions for a given Minecraft version.
pub async fn list_loader_versions(
    loader: ModLoader,
    mc_version: &str,
) -> Result<Vec<LoaderVersionInfo>> {
    match loader {
        ModLoader::Vanilla => Ok(Vec::new()),
        ModLoader::Fabric => list_fabric_versions(mc_version).await,
        ModLoader::Quilt => list_quilt_versions(mc_version).await,
        ModLoader::NeoForge => list_neoforge_versions(mc_version).await,
        ModLoader::Forge => list_forge_versions(mc_version).await,
    }
}

#[derive(Deserialize)]
struct FabricLoaderEntry {
    loader: FabricLoaderMeta,
}

#[derive(Deserialize)]
struct FabricLoaderMeta {
    version: String,
    #[serde(default)]
    stable: bool,
}

async fn list_fabric_versions(mc_version: &str) -> Result<Vec<LoaderVersionInfo>> {
    let client = http_client()?;
    let url = format!(
        "https://meta.fabricmc.net/v2/versions/loader/{}",
        urlencoding::encode(mc_version)
    );
    let resp = client.get(&url).send().await?.error_for_status()?;
    let entries: Vec<FabricLoaderEntry> = resp.json().await?;
    Ok(entries
        .into_iter()
        .map(|e| LoaderVersionInfo {
            version: e.loader.version,
            stable: e.loader.stable,
        })
        .collect())
}

#[derive(Deserialize)]
struct QuiltLoaderEntry {
    loader: QuiltLoaderMeta,
}

#[derive(Deserialize)]
struct QuiltLoaderMeta {
    version: String,
}

async fn list_quilt_versions(mc_version: &str) -> Result<Vec<LoaderVersionInfo>> {
    let client = http_client()?;
    let url = format!(
        "https://meta.quiltmc.org/v3/versions/loader/{}",
        urlencoding::encode(mc_version)
    );
    let resp = client.get(&url).send().await?.error_for_status()?;
    let entries: Vec<QuiltLoaderEntry> = resp.json().await?;
    Ok(entries
        .into_iter()
        .map(|e| LoaderVersionInfo {
            stable: !e.loader.version.contains("beta") && !e.loader.version.contains("alpha"),
            version: e.loader.version,
        })
        .collect())
}

#[derive(Deserialize)]
struct NeoForgeVersionsResp {
    versions: Vec<String>,
}

/// Filters NeoForge versions matching an MC version (e.g. 1.21.4 -> prefix 21.4.).
pub fn neoforge_prefix_for_mc(mc_version: &str) -> Option<String> {
    let trimmed = mc_version.strip_prefix("1.")?;
    let mut parts = trimmed.split('.');
    let minor = parts.next()?;
    let patch = parts.next().unwrap_or("0");
    Some(format!("{minor}.{patch}."))
}

async fn list_neoforge_versions(mc_version: &str) -> Result<Vec<LoaderVersionInfo>> {
    let Some(prefix) = neoforge_prefix_for_mc(mc_version) else {
        return Ok(Vec::new());
    };
    let client = http_client()?;
    let resp: NeoForgeVersionsResp = client
        .get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let mut matched: Vec<LoaderVersionInfo> = resp
        .versions
        .into_iter()
        .filter(|v| v.starts_with(&prefix))
        .map(|v| LoaderVersionInfo {
            stable: !v.contains("beta") && !v.contains("alpha"),
            version: v,
        })
        .collect();
    matched.reverse();
    Ok(matched)
}

#[derive(Deserialize)]
struct ForgePromotions {
    promos: HashMap<String, String>,
}

async fn list_forge_versions(mc_version: &str) -> Result<Vec<LoaderVersionInfo>> {
    let client = http_client()?;
    let mut results = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Ok(resp) = client
        .get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
        .send()
        .await
    {
        if let Ok(promos) = resp.json::<ForgePromotions>().await {
            if let Some(rec) = promos.promos.get(&format!("{mc_version}-recommended")) {
                if seen.insert(rec.clone()) {
                    results.push(LoaderVersionInfo {
                        version: rec.clone(),
                        stable: true,
                    });
                }
            }
            if let Some(latest) = promos.promos.get(&format!("{mc_version}-latest")) {
                if seen.insert(latest.clone()) {
                    results.push(LoaderVersionInfo {
                        version: latest.clone(),
                        stable: false,
                    });
                }
            }
        }
    }

    if let Ok(resp) = client
        .get("https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml")
        .send()
        .await
    {
        if let Ok(xml) = resp.text().await {
            let prefix = format!("{mc_version}-");
            let mut extra = Vec::new();
            for chunk in xml.split("<version>").skip(1) {
                if let Some((ver, _)) = chunk.split_once("</version>") {
                    if let Some(forge_ver) = ver.strip_prefix(&prefix) {
                        if seen.insert(forge_ver.to_string()) {
                            extra.push(LoaderVersionInfo {
                                version: forge_ver.to_string(),
                                stable: false,
                            });
                        }
                    }
                }
            }
            extra.reverse();
            results.extend(extra.into_iter().take(25));
        }
    }

    Ok(results)
}

/// Resolves and installs a loader profile, returning the merged VersionDetail
/// ready for library download and launching.
pub async fn resolve_and_merge_loader(
    paths: &LauncherPaths,
    vanilla: &VersionDetail,
    loader: ModLoader,
    loader_version: Option<&str>,
    java_bin: Option<&Path>,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<VersionDetail> {
    match loader {
        ModLoader::Vanilla => Ok(vanilla.clone()),
        ModLoader::Fabric => {
            let lv = resolve_loader_version_or_latest(loader, &vanilla.id, loader_version).await?;
            emit_progress(
                &progress,
                task_id,
                "loader",
                format!("Fetching Fabric {lv} profile"),
                0,
                1,
            );
            let child = fetch_fabric_profile(paths, &vanilla.id, &lv).await?;
            emit_progress(
                &progress,
                task_id,
                "loader",
                format!("Fabric {lv} profile ready"),
                1,
                1,
            );
            Ok(merge_profiles(vanilla, &child))
        }
        ModLoader::Quilt => {
            let lv = resolve_loader_version_or_latest(loader, &vanilla.id, loader_version).await?;
            emit_progress(
                &progress,
                task_id,
                "loader",
                format!("Fetching Quilt {lv} profile"),
                0,
                1,
            );
            let child = fetch_quilt_profile(paths, &vanilla.id, &lv).await?;
            emit_progress(
                &progress,
                task_id,
                "loader",
                format!("Quilt {lv} profile ready"),
                1,
                1,
            );
            Ok(merge_profiles(vanilla, &child))
        }
        ModLoader::NeoForge => {
            let lv = resolve_loader_version_or_latest(loader, &vanilla.id, loader_version).await?;
            let java = java_bin.ok_or_else(|| {
                LauncherError::Loader(
                    "Java runtime is required to run the NeoForge installer".into(),
                )
            })?;
            let child =
                install_neoforge_headless(paths, &vanilla.id, &lv, java, task_id, progress).await?;
            Ok(merge_profiles(vanilla, &child))
        }
        ModLoader::Forge => {
            let lv = resolve_loader_version_or_latest(loader, &vanilla.id, loader_version).await?;
            let java = java_bin.ok_or_else(|| {
                LauncherError::Loader("Java runtime is required to run the Forge installer".into())
            })?;
            let child =
                install_forge_headless(paths, &vanilla.id, &lv, java, task_id, progress).await?;
            Ok(merge_profiles(vanilla, &child))
        }
    }
}

async fn resolve_loader_version_or_latest(
    loader: ModLoader,
    mc_version: &str,
    requested: Option<&str>,
) -> Result<String> {
    if let Some(v) = requested.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(v.to_string());
    }
    let versions = list_loader_versions(loader, mc_version).await?;
    versions
        .iter()
        .find(|v| v.stable)
        .or_else(|| versions.first())
        .map(|v| v.version.clone())
        .ok_or_else(|| {
            LauncherError::Loader(format!(
                "No {} loader versions available for Minecraft {mc_version}",
                loader.as_str()
            ))
        })
}

async fn fetch_fabric_profile(
    paths: &LauncherPaths,
    mc_version: &str,
    loader_version: &str,
) -> Result<VersionDetail> {
    let profile_id = format!("fabric-loader-{loader_version}-{mc_version}");
    let local_json = paths
        .versions_dir()
        .join(&profile_id)
        .join(format!("{profile_id}.json"));
    if local_json.exists() {
        let raw = tokio::fs::read_to_string(&local_json).await?;
        if let Ok(detail) = serde_json::from_str::<VersionDetail>(&raw) {
            return Ok(detail);
        }
    }

    let client = http_client()?;
    let url = format!(
        "https://meta.fabricmc.net/v2/versions/loader/{}/{}/profile/json",
        urlencoding::encode(mc_version),
        urlencoding::encode(loader_version)
    );
    let raw = client
        .get(&url)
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

async fn fetch_quilt_profile(
    paths: &LauncherPaths,
    mc_version: &str,
    loader_version: &str,
) -> Result<VersionDetail> {
    let profile_id = format!("quilt-loader-{loader_version}-{mc_version}");
    let local_json = paths
        .versions_dir()
        .join(&profile_id)
        .join(format!("{profile_id}.json"));
    if local_json.exists() {
        let raw = tokio::fs::read_to_string(&local_json).await?;
        if let Ok(detail) = serde_json::from_str::<VersionDetail>(&raw) {
            return Ok(detail);
        }
    }

    let client = http_client()?;
    let url = format!(
        "https://meta.quiltmc.org/v3/versions/loader/{}/{}/profile/json",
        urlencoding::encode(mc_version),
        urlencoding::encode(loader_version)
    );
    let raw = client
        .get(&url)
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

/// Installs NeoForge headlessly by downloading its official installer JAR and running
/// `java -Djava.awt.headless=true -jar installer.jar --installClient <data_dir>`.
async fn install_neoforge_headless(
    paths: &LauncherPaths,
    _mc_version: &str,
    neoforge_version: &str,
    java_bin: &Path,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<VersionDetail> {
    let profile_id = format!("neoforge-{neoforge_version}");
    let profile_json = paths
        .versions_dir()
        .join(&profile_id)
        .join(format!("{profile_id}.json"));
    if profile_json.exists() {
        let raw = tokio::fs::read_to_string(&profile_json).await?;
        if let Ok(detail) = serde_json::from_str::<VersionDetail>(&raw) {
            return Ok(detail);
        }
    }

    let installer_url = format!(
        "https://maven.neoforged.net/releases/net/neoforged/neoforge/{neoforge_version}/neoforge-{neoforge_version}-installer.jar"
    );
    let installer_path = paths
        .data_dir
        .join("installers")
        .join(format!("neoforge-{neoforge_version}-installer.jar"));

    run_forge_style_installer(
        paths,
        &installer_url,
        &installer_path,
        &profile_json,
        java_bin,
        "NeoForge",
        neoforge_version,
        task_id,
        progress,
    )
    .await
}

/// Installs Forge headlessly by downloading its official installer JAR and running
/// `java -Djava.awt.headless=true -jar installer.jar --installClient <data_dir>`.
async fn install_forge_headless(
    paths: &LauncherPaths,
    mc_version: &str,
    forge_version: &str,
    java_bin: &Path,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<VersionDetail> {
    let profile_id = format!("{mc_version}-forge-{forge_version}");
    let profile_json = paths
        .versions_dir()
        .join(&profile_id)
        .join(format!("{profile_id}.json"));
    if profile_json.exists() {
        let raw = tokio::fs::read_to_string(&profile_json).await?;
        if let Ok(detail) = serde_json::from_str::<VersionDetail>(&raw) {
            return Ok(detail);
        }
    }

    let full_ver = format!("{mc_version}-{forge_version}");
    let installer_url = format!(
        "https://maven.minecraftforge.net/net/minecraftforge/forge/{full_ver}/forge-{full_ver}-installer.jar"
    );
    let installer_path = paths
        .data_dir
        .join("installers")
        .join(format!("forge-{full_ver}-installer.jar"));

    run_forge_style_installer(
        paths,
        &installer_url,
        &installer_path,
        &profile_json,
        java_bin,
        "Forge",
        forge_version,
        task_id,
        progress,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn run_forge_style_installer(
    paths: &LauncherPaths,
    installer_url: &str,
    installer_path: &PathBuf,
    expected_profile_json: &Path,
    java_bin: &Path,
    label: &str,
    version: &str,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<VersionDetail> {
    emit_progress(
        &progress,
        task_id,
        "loader",
        format!("Downloading {label} {version} installer"),
        0,
        2,
    );
    let client = http_client()?;
    download_file_verified(&client, installer_url, installer_path, None).await?;

    let launcher_profiles = paths.data_dir.join("launcher_profiles.json");
    if !launcher_profiles.exists() {
        tokio::fs::write(&launcher_profiles, r#"{"profiles":{}}"#).await?;
    }

    emit_progress(
        &progress,
        task_id,
        "loader",
        format!("Running {label} {version} installer headlessly (this may take a minute)"),
        1,
        2,
    );

    let output = Command::new(java_bin)
        .arg("-Djava.awt.headless=true")
        .arg("-jar")
        .arg(installer_path)
        .arg("--installClient")
        .arg(&paths.data_dir)
        .output()
        .await?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(LauncherError::Loader(format!(
            "{label} installer exited with {}: {stderr}\n{stdout}",
            output.status
        )));
    }

    emit_progress(
        &progress,
        task_id,
        "loader",
        format!("{label} {version} installed"),
        2,
        2,
    );

    if expected_profile_json.exists() {
        let raw = tokio::fs::read_to_string(expected_profile_json).await?;
        return Ok(serde_json::from_str(&raw)?);
    }

    if let Ok(entries) = std::fs::read_dir(paths.versions_dir()) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.contains(version) {
                let candidate = entry.path().join(format!("{name}.json"));
                if candidate.is_file() {
                    let raw = tokio::fs::read_to_string(&candidate).await?;
                    return Ok(serde_json::from_str(&raw)?);
                }
            }
        }
    }

    Err(LauncherError::Loader(format!(
        "{label} installer finished but generated profile JSON was not found at {}",
        expected_profile_json.display()
    )))
}

/// Merges a child mod-loader profile (inheritsFrom) onto its parent vanilla VersionDetail.
pub fn merge_profiles(parent: &VersionDetail, child: &VersionDetail) -> VersionDetail {
    let mut merged = parent.clone();
    merged.id = child.id.clone();
    merged.inherits_from = child
        .inherits_from
        .clone()
        .or_else(|| Some(parent.id.clone()));
    if !child.main_class.is_empty() {
        merged.main_class = child.main_class.clone();
    }
    if child.kind.is_some() {
        merged.kind = child.kind.clone();
    }
    if child.java_version.is_some() {
        merged.java_version = child.java_version.clone();
    }
    if child.asset_index.is_some() {
        merged.asset_index = child.asset_index.clone();
    }
    if child.assets.is_some() {
        merged.assets = child.assets.clone();
    }
    if child.downloads.is_some() {
        merged.downloads = child.downloads.clone();
    }

    let child_keys: std::collections::HashSet<String> = child
        .libraries
        .iter()
        .map(|l| maven_group_artifact_key(&l.name))
        .collect();

    let mut libs: Vec<Library> = Vec::with_capacity(parent.libraries.len() + child.libraries.len());
    libs.extend(child.libraries.iter().cloned());
    for p_lib in &parent.libraries {
        let key = maven_group_artifact_key(&p_lib.name);
        if !child_keys.contains(&key) {
            libs.push(p_lib.clone());
        }
    }
    merged.libraries = libs;

    let mut game_args: Vec<ArgumentItem> = parent
        .arguments
        .as_ref()
        .map(|a| a.game.clone())
        .unwrap_or_default();
    let mut jvm_args: Vec<ArgumentItem> = parent
        .arguments
        .as_ref()
        .map(|a| a.jvm.clone())
        .unwrap_or_default();

    if let Some(ref child_args) = child.arguments {
        game_args.extend(child_args.game.iter().cloned());
        jvm_args.extend(child_args.jvm.iter().cloned());
    }

    if !game_args.is_empty() || !jvm_args.is_empty() {
        merged.arguments = Some(VersionArguments {
            game: game_args,
            jvm: jvm_args,
        });
    }

    if child.minecraft_arguments.is_some() {
        merged.minecraft_arguments = child.minecraft_arguments.clone();
    }

    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_fabric_child_onto_vanilla_parent() {
        let parent: VersionDetail = serde_json::from_str(
            r#"{
              "id": "1.21.4",
              "mainClass": "net.minecraft.client.main.Main",
              "arguments": {
                "game": ["--username", "${auth_player_name}"],
                "jvm": ["-Djava.library.path=${natives_directory}", "-cp", "${classpath}"]
              },
              "libraries": [
                { "name": "org.ow2.asm:asm:9.6" },
                { "name": "com.mojang:brigadier:1.3.10" }
              ]
            }"#,
        )
        .unwrap();

        let child: VersionDetail = serde_json::from_str(
            r#"{
              "id": "fabric-loader-0.16.10-1.21.4",
              "inheritsFrom": "1.21.4",
              "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
              "arguments": {
                "game": [],
                "jvm": ["-DFabricMcEmu=net.minecraft.client.main.Main"]
              },
              "libraries": [
                { "name": "org.ow2.asm:asm:9.7.1", "url": "https://maven.fabricmc.net/" },
                { "name": "net.fabricmc:fabric-loader:0.16.10", "url": "https://maven.fabricmc.net/" }
              ]
            }"#,
        )
        .unwrap();

        let merged = merge_profiles(&parent, &child);
        assert_eq!(merged.id, "fabric-loader-0.16.10-1.21.4");
        assert_eq!(
            merged.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        let asm_libs: Vec<&str> = merged
            .libraries
            .iter()
            .filter(|l| l.name.starts_with("org.ow2.asm:asm:"))
            .map(|l| l.name.as_str())
            .collect();
        assert_eq!(asm_libs, vec!["org.ow2.asm:asm:9.7.1"]);
        assert_eq!(merged.libraries.len(), 3);

        let args = merged.arguments.unwrap();
        assert_eq!(args.jvm.len(), 4);
        assert_eq!(args.game.len(), 2);
    }

    #[test]
    fn neoforge_mc_prefix_mapping() {
        assert_eq!(neoforge_prefix_for_mc("1.21.4").as_deref(), Some("21.4."));
        assert_eq!(neoforge_prefix_for_mc("1.21").as_deref(), Some("21.0."));
        assert_eq!(neoforge_prefix_for_mc("1.20.4").as_deref(), Some("20.4."));
    }
}
