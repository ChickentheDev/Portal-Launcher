use crate::instances::{create_instance, CreateInstanceRequest, Instance};
use crate::loaders::ModLoader;
use crate::progress::{emit_progress, ProgressCallback};
use crate::{download_file_verified, http_client, LauncherError, LauncherPaths, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const MODRINTH_API_BASE: &str = "https://api.modrinth.com/v2";
pub const CURSEFORGE_API_BASE: &str = "https://api.curseforge.com/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModSource {
    Modrinth,
    CurseForge,
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub file_name: String,
    pub enabled: bool,
    pub size_bytes: u64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub source: Option<ModSource>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ModsManifest {
    entries: HashMap<String, ModManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ModManifestEntry {
    name: String,
    source: ModSource,
    project_id: String,
    version_id: String,
}

impl ModsManifest {
    fn path(instance: &Instance, paths: &LauncherPaths) -> PathBuf {
        instance.dir(paths).join("mods_manifest.json")
    }

    fn load(instance: &Instance, paths: &LauncherPaths) -> Self {
        let p = Self::path(instance, paths);
        std::fs::read_to_string(p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self, instance: &Instance, paths: &LauncherPaths) -> Result<()> {
        let p = Self::path(instance, paths);
        std::fs::write(p, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}

/// Lists installed mods in `<instance>/minecraft/mods`, including `.jar.disabled`.
pub fn list_installed_mods(paths: &LauncherPaths, instance: &Instance) -> Result<Vec<InstalledMod>> {
    let mods_dir = instance.mods_dir(paths);
    if !mods_dir.exists() {
        return Ok(Vec::new());
    }
    let manifest = ModsManifest::load(instance, paths);
    let mut mods = Vec::new();
    for entry in std::fs::read_dir(&mods_dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        let (enabled, base_name) = if let Some(stripped) = file_name.strip_suffix(".disabled") {
            if !stripped.ends_with(".jar") {
                continue;
            }
            (false, stripped.to_string())
        } else if file_name.ends_with(".jar") {
            (true, file_name.clone())
        } else {
            continue;
        };

        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let meta = manifest.entries.get(&base_name);
        mods.push(InstalledMod {
            file_name,
            enabled,
            size_bytes,
            name: meta.map(|m| m.name.clone()),
            source: meta.map(|m| m.source),
            project_id: meta.map(|m| m.project_id.clone()),
            version_id: meta.map(|m| m.version_id.clone()),
        });
    }
    mods.sort_by(|a, b| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()));
    Ok(mods)
}

/// Enables or disables an installed mod by toggling the `.disabled` suffix.
pub fn toggle_mod(
    paths: &LauncherPaths,
    instance: &Instance,
    file_name: &str,
    enable: bool,
) -> Result<String> {
    validate_mod_filename(file_name)?;
    let mods_dir = instance.mods_dir(paths);
    let current = mods_dir.join(file_name);
    if !current.is_file() {
        return Err(LauncherError::NotFound(format!("Mod file {file_name}")));
    }

    let target_name = if enable {
        file_name
            .strip_suffix(".disabled")
            .unwrap_or(file_name)
            .to_string()
    } else if file_name.ends_with(".disabled") {
        file_name.to_string()
    } else {
        format!("{file_name}.disabled")
    };

    if target_name != file_name {
        std::fs::rename(&current, mods_dir.join(&target_name))?;
    }
    Ok(target_name)
}

/// Deletes an installed mod file from the instance's mods directory.
pub fn remove_mod(paths: &LauncherPaths, instance: &Instance, file_name: &str) -> Result<()> {
    validate_mod_filename(file_name)?;
    let mods_dir = instance.mods_dir(paths);
    let target = mods_dir.join(file_name);
    if !target.is_file() {
        return Err(LauncherError::NotFound(format!("Mod file {file_name}")));
    }
    std::fs::remove_file(&target)?;
    let base_name = file_name.strip_suffix(".disabled").unwrap_or(file_name);
    let mut manifest = ModsManifest::load(instance, paths);
    manifest.entries.remove(base_name);
    let _ = manifest.save(instance, paths);
    Ok(())
}

fn validate_mod_filename(file_name: &str) -> Result<()> {
    if file_name.is_empty()
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name.contains("..")
    {
        return Err(LauncherError::InvalidInput(format!(
            "Invalid mod filename: {file_name}"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Unified search & version DTOs returned to the UI
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModSearchResult {
    pub source: ModSource,
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub web_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModVersionSummary {
    pub source: ModSource,
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub file_name: String,
    pub download_url: Option<String>,
    pub sha1: Option<String>,
    pub web_url: Option<String>,
}

// ---------------------------------------------------------------------------
// Modrinth API v2
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct ModrinthSearchResponse {
    hits: Vec<ModrinthHit>,
}

#[derive(Debug, Deserialize)]
struct ModrinthHit {
    project_id: String,
    slug: String,
    title: String,
    description: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    icon_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ModrinthVersion {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub files: Vec<ModrinthFile>,
    #[serde(default)]
    pub dependencies: Vec<ModrinthDependency>,
}

#[derive(Debug, Deserialize)]
pub struct ModrinthFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub hashes: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct ModrinthDependency {
    pub version_id: Option<String>,
    pub project_id: Option<String>,
    pub dependency_type: String,
}

pub fn parse_modrinth_search_json(raw: &str) -> Result<Vec<ModSearchResult>> {
    let parsed: ModrinthSearchResponse = serde_json::from_str(raw)?;
    Ok(parsed
        .hits
        .into_iter()
        .map(|h| ModSearchResult {
            source: ModSource::Modrinth,
            id: h.project_id,
            web_url: format!("https://modrinth.com/mod/{}", h.slug),
            slug: h.slug,
            title: h.title,
            description: h.description,
            author: h.author,
            downloads: h.downloads,
            icon_url: h.icon_url,
        })
        .collect())
}

pub async fn search_modrinth(
    query: &str,
    mc_version: Option<&str>,
    loader: Option<ModLoader>,
    limit: u32,
) -> Result<Vec<ModSearchResult>> {
    let client = http_client()?;
    let mut facets: Vec<Vec<String>> = vec![vec!["project_type:mod".into()]];
    if let Some(mc) = mc_version.filter(|s| !s.is_empty()) {
        facets.push(vec![format!("versions:{mc}")]);
    }
    if let Some(cat) = loader.and_then(|l| l.modrinth_category()) {
        facets.push(vec![format!("categories:{cat}")]);
    }
    let facets_json = serde_json::to_string(&facets)?;
    let url = format!(
        "{MODRINTH_API_BASE}/search?query={}&facets={}&limit={}",
        urlencoding::encode(query),
        urlencoding::encode(&facets_json),
        limit.clamp(1, 50)
    );
    let raw = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    parse_modrinth_search_json(&raw)
}

pub async fn get_modrinth_versions(
    project_id: &str,
    mc_version: Option<&str>,
    loader: Option<ModLoader>,
) -> Result<Vec<ModVersionSummary>> {
    let client = http_client()?;
    let mut url = format!(
        "{MODRINTH_API_BASE}/project/{}/version",
        urlencoding::encode(project_id)
    );
    let mut params = Vec::new();
    if let Some(mc) = mc_version.filter(|s| !s.is_empty()) {
        let arr = serde_json::to_string(&[mc])?;
        params.push(format!("game_versions={}", urlencoding::encode(&arr)));
    }
    if let Some(cat) = loader.and_then(|l| l.modrinth_category()) {
        let arr = serde_json::to_string(&[cat])?;
        params.push(format!("loaders={}", urlencoding::encode(&arr)));
    }
    if !params.is_empty() {
        url.push('?');
        url.push_str(&params.join("&"));
    }

    let versions: Vec<ModrinthVersion> = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    Ok(versions
        .into_iter()
        .filter_map(|v| {
            let file = v
                .files
                .iter()
                .find(|f| f.primary)
                .or_else(|| v.files.first())?;
            Some(ModVersionSummary {
                source: ModSource::Modrinth,
                id: v.id,
                project_id: v.project_id,
                name: v.name,
                version_number: v.version_number,
                game_versions: v.game_versions,
                loaders: v.loaders,
                file_name: file.filename.clone(),
                download_url: Some(file.url.clone()),
                sha1: file.hashes.get("sha1").cloned(),
                web_url: None,
            })
        })
        .collect())
}

/// Installs a Modrinth version and recursively resolves `required` dependencies.
pub async fn install_modrinth_version(
    paths: &LauncherPaths,
    instance: &Instance,
    version_id: &str,
    mod_title: Option<&str>,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<Vec<String>> {
    instance.ensure_layout(paths)?;
    let client = http_client()?;
    let mut visited_projects: HashSet<String> = HashSet::new();
    let mut visited_versions: HashSet<String> = HashSet::new();
    let mut installed_files: Vec<String> = Vec::new();
    let mut manifest = ModsManifest::load(instance, paths);

    let mut queue: Vec<(Option<String>, Option<String>, Option<String>)> = vec![(
        Some(version_id.to_string()),
        None,
        mod_title.map(|s| s.to_string()),
    )];

    while let Some((ver_id_opt, proj_id_opt, label_opt)) = queue.pop() {
        let ver: ModrinthVersion = if let Some(vid) = ver_id_opt {
            if !visited_versions.insert(vid.clone()) {
                continue;
            }
            let url = format!("{MODRINTH_API_BASE}/version/{}", urlencoding::encode(&vid));
            client
                .get(&url)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?
        } else if let Some(pid) = proj_id_opt {
            if visited_projects.contains(&pid) {
                continue;
            }
            let mut url = format!(
                "{MODRINTH_API_BASE}/project/{}/version",
                urlencoding::encode(&pid)
            );
            let mut params = vec![format!(
                "game_versions={}",
                urlencoding::encode(&serde_json::to_string(&[&instance.mc_version])?)
            )];
            if let Some(cat) = instance.loader.modrinth_category() {
                params.push(format!(
                    "loaders={}",
                    urlencoding::encode(&serde_json::to_string(&[cat])?)
                ));
            }
            url.push('?');
            url.push_str(&params.join("&"));
            let versions: Vec<ModrinthVersion> = client
                .get(&url)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            let Some(first) = versions.into_iter().next() else {
                continue;
            };
            if !visited_versions.insert(first.id.clone()) {
                continue;
            }
            first
        } else {
            continue;
        };

        visited_projects.insert(ver.project_id.clone());

        let file = ver
            .files
            .iter()
            .find(|f| f.primary)
            .or_else(|| ver.files.first())
            .ok_or_else(|| {
                LauncherError::NotFound(format!("No downloadable file for version {}", ver.id))
            })?;

        let dest = instance.mods_dir(paths).join(&file.filename);
        emit_progress(
            &progress,
            task_id,
            "mods",
            format!("Downloading {}", file.filename),
            installed_files.len() as u64,
            (installed_files.len() + queue.len() + 1) as u64,
        );
        download_file_verified(
            &client,
            &file.url,
            &dest,
            file.hashes.get("sha1").map(String::as_str),
        )
        .await?;

        manifest.entries.insert(
            file.filename.clone(),
            ModManifestEntry {
                name: label_opt.unwrap_or_else(|| ver.name.clone()),
                source: ModSource::Modrinth,
                project_id: ver.project_id.clone(),
                version_id: ver.id.clone(),
            },
        );
        installed_files.push(file.filename.clone());

        for dep in ver.dependencies {
            if dep.dependency_type == "required" {
                if let Some(ref pid) = dep.project_id {
                    if visited_projects.contains(pid) {
                        continue;
                    }
                }
                queue.push((dep.version_id, dep.project_id, None));
            }
        }
    }

    manifest.save(instance, paths)?;
    emit_progress(
        &progress,
        task_id,
        "mods",
        format!("Installed {} mod file(s)", installed_files.len()),
        installed_files.len() as u64,
        installed_files.len() as u64,
    );
    Ok(installed_files)
}

// ---------------------------------------------------------------------------
// CurseForge API v1 (requires user-supplied x-api-key)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct CurseForgeSearchResp {
    data: Vec<CurseForgeMod>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgeMod {
    id: u64,
    slug: String,
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    download_count: u64,
    #[serde(default)]
    authors: Vec<CurseForgeAuthor>,
    #[serde(default)]
    logo: Option<CurseForgeLogo>,
    #[serde(default)]
    links: Option<CurseForgeLinks>,
}

#[derive(Debug, Deserialize)]
struct CurseForgeAuthor {
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgeLogo {
    thumbnail_url: Option<String>,
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgeLinks {
    website_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CurseForgeFilesResp {
    data: Vec<CurseForgeFile>,
}

#[derive(Debug, Deserialize)]
struct CurseForgeSingleFileResp {
    data: CurseForgeFile,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeFile {
    pub id: u64,
    pub mod_id: u64,
    pub display_name: String,
    pub file_name: String,
    pub download_url: Option<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub hashes: Vec<CurseForgeHash>,
    #[serde(default)]
    pub dependencies: Vec<CurseForgeDependency>,
}

#[derive(Debug, Deserialize)]
pub struct CurseForgeHash {
    pub value: String,
    pub algo: u32, // 1 = SHA1, 2 = MD5
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurseForgeDependency {
    pub mod_id: u64,
    pub relation_type: u32, // 3 = RequiredDependency
}

pub fn parse_curseforge_search_json(raw: &str) -> Result<Vec<ModSearchResult>> {
    let parsed: CurseForgeSearchResp = serde_json::from_str(raw)?;
    Ok(parsed
        .data
        .into_iter()
        .map(|m| {
            let web_url = m
                .links
                .and_then(|l| l.website_url)
                .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/mc-mods/{}", m.slug));
            let icon_url = m
                .logo
                .and_then(|l| l.thumbnail_url.or(l.url));
            let author = m
                .authors
                .first()
                .map(|a| a.name.clone())
                .unwrap_or_default();
            ModSearchResult {
                source: ModSource::CurseForge,
                id: m.id.to_string(),
                slug: m.slug,
                title: m.name,
                description: m.summary,
                author,
                downloads: m.download_count,
                icon_url,
                web_url,
            }
        })
        .collect())
}

pub fn parse_curseforge_files_json(raw: &str) -> Result<Vec<ModVersionSummary>> {
    let parsed: CurseForgeFilesResp = serde_json::from_str(raw)?;
    Ok(parsed
        .data
        .into_iter()
        .map(|f| {
            let sha1 = f
                .hashes
                .iter()
                .find(|h| h.algo == 1)
                .map(|h| h.value.clone());
            let web_url = Some(format!(
                "https://www.curseforge.com/minecraft/mc-mods/{}/files/{}",
                f.mod_id, f.id
            ));
            ModVersionSummary {
                source: ModSource::CurseForge,
                id: f.id.to_string(),
                project_id: f.mod_id.to_string(),
                name: f.display_name,
                version_number: f.file_name.clone(),
                game_versions: f.game_versions,
                loaders: Vec::new(),
                file_name: f.file_name,
                download_url: f.download_url,
                sha1,
                web_url,
            }
        })
        .collect())
}

pub async fn search_curseforge(
    api_key: Option<&str>,
    query: &str,
    mc_version: Option<&str>,
    loader: Option<ModLoader>,
    limit: u32,
) -> Result<Vec<ModSearchResult>> {
    let key = api_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(LauncherError::CurseForgeKeyMissing)?;

    let client = http_client()?;
    let mut url = format!(
        "{CURSEFORGE_API_BASE}/mods/search?gameId=432&classId=6&searchFilter={}&pageSize={}",
        urlencoding::encode(query),
        limit.clamp(1, 50)
    );
    if let Some(mc) = mc_version.filter(|s| !s.is_empty()) {
        url.push_str(&format!("&gameVersion={}", urlencoding::encode(mc)));
    }
    if let Some(lt) = loader.and_then(|l| l.curseforge_loader_type()) {
        url.push_str(&format!("&modLoaderType={lt}"));
    }

    let raw = client
        .get(&url)
        .header("x-api-key", key)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    parse_curseforge_search_json(&raw)
}

pub async fn get_curseforge_files(
    api_key: Option<&str>,
    mod_id: &str,
    mc_version: Option<&str>,
    loader: Option<ModLoader>,
) -> Result<Vec<ModVersionSummary>> {
    let key = api_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(LauncherError::CurseForgeKeyMissing)?;

    let client = http_client()?;
    let mut url = format!(
        "{CURSEFORGE_API_BASE}/mods/{}/files?pageSize=25",
        urlencoding::encode(mod_id)
    );
    if let Some(mc) = mc_version.filter(|s| !s.is_empty()) {
        url.push_str(&format!("&gameVersion={}", urlencoding::encode(mc)));
    }
    if let Some(lt) = loader.and_then(|l| l.curseforge_loader_type()) {
        url.push_str(&format!("&modLoaderType={lt}"));
    }

    let raw = client
        .get(&url)
        .header("x-api-key", key)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    parse_curseforge_files_json(&raw)
}

/// Installs a CurseForge mod file. Respects files where `downloadUrl` is null by returning
/// `LauncherError::CurseForgeThirdPartyBlocked` with the CurseForge file page link.
pub async fn install_curseforge_file(
    api_key: Option<&str>,
    paths: &LauncherPaths,
    instance: &Instance,
    mod_id: &str,
    file_id: &str,
    mod_title: Option<&str>,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<Vec<String>> {
    let key = api_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(LauncherError::CurseForgeKeyMissing)?;

    instance.ensure_layout(paths)?;
    let client = http_client()?;
    let url = format!(
        "{CURSEFORGE_API_BASE}/mods/{}/files/{}",
        urlencoding::encode(mod_id),
        urlencoding::encode(file_id)
    );
    let resp: CurseForgeSingleFileResp = client
        .get(&url)
        .header("x-api-key", key)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let file = resp.data;

    let download_url = file.download_url.ok_or_else(|| {
        LauncherError::CurseForgeThirdPartyBlocked {
            name: mod_title
                .map(String::from)
                .unwrap_or_else(|| file.display_name.clone()),
            url: format!(
                "https://www.curseforge.com/minecraft/mc-mods/{}/files/{}",
                file.mod_id, file.id
            ),
        }
    })?;

    let sha1 = file
        .hashes
        .iter()
        .find(|h| h.algo == 1)
        .map(|h| h.value.as_str());

    emit_progress(
        &progress,
        task_id,
        "mods",
        format!("Downloading {}", file.file_name),
        0,
        1,
    );
    let dest = instance.mods_dir(paths).join(&file.file_name);
    download_file_verified(&client, &download_url, &dest, sha1).await?;

    let mut manifest = ModsManifest::load(instance, paths);
    manifest.entries.insert(
        file.file_name.clone(),
        ModManifestEntry {
            name: mod_title
                .map(String::from)
                .unwrap_or_else(|| file.display_name.clone()),
            source: ModSource::CurseForge,
            project_id: file.mod_id.to_string(),
            version_id: file.id.to_string(),
        },
    );
    manifest.save(instance, paths)?;

    emit_progress(
        &progress,
        task_id,
        "mods",
        format!("Installed {}", file.file_name),
        1,
        1,
    );
    Ok(vec![file.file_name])
}

// ---------------------------------------------------------------------------
// Modrinth .mrpack modpack importer
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MrpackIndex {
    name: String,
    #[serde(default)]
    dependencies: HashMap<String, String>,
    #[serde(default)]
    files: Vec<MrpackFile>,
}

#[derive(Debug, Deserialize)]
struct MrpackFile {
    path: String,
    #[serde(default)]
    hashes: HashMap<String, String>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default)]
    env: Option<MrpackEnv>,
}

#[derive(Debug, Deserialize)]
struct MrpackEnv {
    #[serde(default)]
    client: Option<String>,
}

/// Imports a Modrinth `.mrpack` archive into a new Instance, downloading all client files
/// and extracting `overrides/` and `client-overrides/`.
pub async fn import_mrpack(
    paths: &LauncherPaths,
    mrpack_path: &Path,
    memory_mb: u32,
    task_id: &str,
    progress: ProgressCallback,
) -> Result<Instance> {
    let mrpack_buf = mrpack_path.to_path_buf();
    let index: MrpackIndex = tokio::task::spawn_blocking(move || -> Result<MrpackIndex> {
        let file = std::fs::File::open(&mrpack_buf)?;
        let mut archive = zip::ZipArchive::new(file)?;
        let mut idx_entry = archive.by_name("modrinth.index.json").map_err(|_| {
            LauncherError::InvalidInput("Archive is missing modrinth.index.json".into())
        })?;
        let mut raw = String::new();
        std::io::Read::read_to_string(&mut idx_entry, &mut raw)?;
        Ok(serde_json::from_str(&raw)?)
    })
    .await
    .map_err(|e| LauncherError::Launch(format!("mrpack index task panicked: {e}")))??;

    let mc_version = index
        .dependencies
        .get("minecraft")
        .cloned()
        .ok_or_else(|| {
            LauncherError::InvalidInput("modrinth.index.json missing minecraft dependency".into())
        })?;

    let (loader, loader_version) = if let Some(v) = index.dependencies.get("fabric-loader") {
        (ModLoader::Fabric, Some(v.clone()))
    } else if let Some(v) = index.dependencies.get("quilt-loader") {
        (ModLoader::Quilt, Some(v.clone()))
    } else if let Some(v) = index.dependencies.get("neoforge") {
        (ModLoader::NeoForge, Some(v.clone()))
    } else if let Some(v) = index.dependencies.get("forge") {
        (ModLoader::Forge, Some(v.clone()))
    } else {
        (ModLoader::Vanilla, None)
    };

    let instance = create_instance(
        paths,
        CreateInstanceRequest {
            name: index.name,
            mc_version,
            loader,
            loader_version,
            memory_mb,
        },
    )?;

    let game_dir = instance.game_dir(paths);
    let client = http_client()?;
    let client_files: Vec<&MrpackFile> = index
        .files
        .iter()
        .filter(|f| {
            f.env
                .as_ref()
                .and_then(|e| e.client.as_deref())
                .map(|c| c != "unsupported")
                .unwrap_or(true)
        })
        .collect();

    let total = client_files.len() as u64;
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(8));
    let done = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let mut handles = Vec::with_capacity(client_files.len());

    for mf in client_files {
        let Some(url) = mf.downloads.first().cloned() else {
            continue;
        };
        if mf.path.contains("..") || Path::new(&mf.path).is_absolute() {
            continue;
        }
        let dest = game_dir.join(&mf.path);
        let sha1 = mf.hashes.get("sha1").cloned();
        let rel_path = mf.path.clone();
        let client = client.clone();
        let sem = sem.clone();
        let done = done.clone();
        let progress = progress.clone();
        let task_id = task_id.to_string();
        handles.push(tokio::spawn(async move {
            let _permit = sem
                .acquire_owned()
                .await
                .map_err(|_| LauncherError::Launch("mrpack download semaphore closed".into()))?;
            download_file_verified(&client, &url, &dest, sha1.as_deref()).await?;
            let count = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            emit_progress(
                &progress,
                task_id,
                "mrpack",
                format!("Downloaded {rel_path}"),
                count,
                total,
            );
            Ok::<(), LauncherError>(())
        }));
    }

    for handle in handles {
        handle
            .await
            .map_err(|e| LauncherError::Launch(format!("mrpack download task panicked: {e}")))??;
    }

    // Extract overrides/ and client-overrides/ on the blocking pool
    let mrpack_extract = mrpack_path.to_path_buf();
    let game_dir_extract = game_dir.clone();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let file = std::fs::File::open(&mrpack_extract)?;
        let mut archive = zip::ZipArchive::new(file)?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().to_string();
            let rel = name
                .strip_prefix("overrides/")
                .or_else(|| name.strip_prefix("client-overrides/"));
            let Some(rel_str) = rel else { continue };
            if rel_str.is_empty() || rel_str.contains("..") || Path::new(rel_str).is_absolute() {
                continue;
            }
            let out_path = game_dir_extract.join(rel_str);
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out_file = std::fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out_file)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| LauncherError::Launch(format!("mrpack extract task panicked: {e}")))??;

    emit_progress(
        &progress,
        task_id,
        "mrpack",
        "Modpack import complete",
        total,
        total,
    );
    Ok(instance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instances::{create_instance, CreateInstanceRequest};

    #[test]
    fn parse_modrinth_search_fixture() {
        let fixture = r#"{
          "hits": [
            {
              "project_id": "AANobbMI",
              "slug": "sodium",
              "title": "Sodium",
              "description": "The fastest and most compatible rendering optimization mod.",
              "author": "jellysquid3",
              "downloads": 50000000,
              "icon_url": "https://cdn.modrinth.com/data/AANobbMI/icon.png"
            }
          ]
        }"#;
        let results = parse_modrinth_search_json(fixture).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "AANobbMI");
        assert_eq!(results[0].title, "Sodium");
        assert_eq!(results[0].web_url, "https://modrinth.com/mod/sodium");
    }

    #[test]
    fn parse_curseforge_search_and_null_download_url_fixture() {
        let search_fixture = r#"{
          "data": [
            {
              "id": 238222,
              "slug": "jei",
              "name": "Just Enough Items (JEI)",
              "summary": "View Items and Recipes",
              "downloadCount": 300000000,
              "authors": [{ "name": "mezz" }],
              "logo": { "thumbnailUrl": "https://media.forgecdn.net/jei.png" },
              "links": { "websiteUrl": "https://www.curseforge.com/minecraft/mc-mods/jei" }
            }
          ]
        }"#;
        let mods = parse_curseforge_search_json(search_fixture).unwrap();
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].id, "238222");
        assert_eq!(mods[0].author, "mezz");

        let files_fixture = r#"{
          "data": [
            {
              "id": 5551234,
              "modId": 238222,
              "displayName": "jei-1.21.4.jar",
              "fileName": "jei-1.21.4.jar",
              "downloadUrl": null,
              "gameVersions": ["1.21.4", "NeoForge"],
              "hashes": [{ "value": "deadbeef", "algo": 1 }],
              "dependencies": []
            }
          ]
        }"#;
        let files = parse_curseforge_files_json(files_fixture).unwrap();
        assert_eq!(files.len(), 1);
        assert!(files[0].download_url.is_none());
        assert_eq!(
            files[0].web_url.as_deref(),
            Some("https://www.curseforge.com/minecraft/mc-mods/238222/files/5551234")
        );
    }

    #[test]
    fn toggle_and_remove_installed_mods() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::from_root(dir.path());
        let inst = create_instance(
            &paths,
            CreateInstanceRequest {
                name: "Modded".into(),
                mc_version: "1.21.4".into(),
                loader: ModLoader::Fabric,
                loader_version: Some("0.16.10".into()),
                memory_mb: 2048,
            },
        )
        .unwrap();

        let mod_path = inst.mods_dir(&paths).join("sodium.jar");
        std::fs::write(&mod_path, b"fake jar").unwrap();

        let list = list_installed_mods(&paths, &inst).unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].enabled);

        let disabled_name = toggle_mod(&paths, &inst, "sodium.jar", false).unwrap();
        assert_eq!(disabled_name, "sodium.jar.disabled");

        let list2 = list_installed_mods(&paths, &inst).unwrap();
        assert_eq!(list2.len(), 1);
        assert!(!list2[0].enabled);

        let enabled_name = toggle_mod(&paths, &inst, "sodium.jar.disabled", true).unwrap();
        assert_eq!(enabled_name, "sodium.jar");

        remove_mod(&paths, &inst, "sodium.jar").unwrap();
        assert!(list_installed_mods(&paths, &inst).unwrap().is_empty());
    }
}
