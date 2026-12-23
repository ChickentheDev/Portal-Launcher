use launcher_core::auth::{
    start_microsoft_device_code, AccountStore, DeviceCodeResponse, PublicAccount,
};
use launcher_core::config::LauncherConfig;
use launcher_core::instances::{
    create_instance, delete_instance, get_instance, list_instances, update_instance,
    CreateInstanceRequest, Instance, UpdateInstanceRequest,
};
use launcher_core::java::{detect_system_javas, resolve_java_for_version, JavaRuntimeInfo};
use launcher_core::launch::{build_launch_spec, spawn_game_process};
use launcher_core::loaders::{
    list_loader_versions, resolve_and_merge_loader, LoaderVersionInfo, ModLoader,
};
use launcher_core::manifest::{
    ensure_version_installed, fetch_version_detail, fetch_version_manifest_cached, Platform,
    VersionManifest, MANIFEST_CACHE_TTL,
};
use launcher_core::mods::{
    get_curseforge_files, get_modrinth_versions, import_mrpack, install_curseforge_file,
    install_modrinth_version, list_installed_mods, remove_mod, search_curseforge, search_modrinth,
    toggle_mod, InstalledMod, ModSearchResult, ModSource, ModVersionSummary,
};
use launcher_core::progress::{ProgressCallback, ProgressEvent};
use launcher_core::LauncherPaths;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;

pub struct AppState {
    pub paths: LauncherPaths,
    pub running: Arc<Mutex<HashMap<String, tokio::process::Child>>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameLogEvent {
    instance_id: String,
    line: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameExitEvent {
    instance_id: String,
    code: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicSettings {
    has_curseforge_key: bool,
    curseforge_key_from_env: bool,
    java_path_override: Option<String>,
    default_memory_mb: u32,
    ms_client_id: Option<String>,
}

fn progress_emitter(app: AppHandle) -> ProgressCallback {
    Arc::new(move |ev: ProgressEvent| {
        let _ = app.emit("download-progress", &ev);
    })
}

fn map_err(e: launcher_core::LauncherError) -> String {
    e.to_string()
}

#[tauri::command]
async fn get_version_manifest(state: State<'_, AppState>) -> Result<VersionManifest, String> {
    fetch_version_manifest_cached(&state.paths, MANIFEST_CACHE_TTL)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_set_window_background(window: tauri::Window, theme: String) -> Result<(), String> {
    let color = if theme == "light" {
        tauri::window::Color(245, 245, 245, 255)
    } else {
        tauri::window::Color(11, 11, 11, 255)
    };
    window.set_background_color(Some(color)).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_loader_versions(
    loader: ModLoader,
    mc_version: String,
) -> Result<Vec<LoaderVersionInfo>, String> {
    list_loader_versions(loader, &mc_version)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_list_instances(state: State<'_, AppState>) -> Result<Vec<Instance>, String> {
    list_instances(&state.paths).map_err(map_err)
}

#[tauri::command]
async fn cmd_create_instance(
    state: State<'_, AppState>,
    req: CreateInstanceRequest,
) -> Result<Instance, String> {
    create_instance(&state.paths, req).map_err(map_err)
}

#[tauri::command]
async fn cmd_update_instance(
    state: State<'_, AppState>,
    req: UpdateInstanceRequest,
) -> Result<Instance, String> {
    update_instance(&state.paths, req).map_err(map_err)
}

#[tauri::command]
async fn cmd_delete_instance(state: State<'_, AppState>, id: String) -> Result<(), String> {
    delete_instance(&state.paths, &id).map_err(map_err)
}

#[tauri::command]
async fn cmd_list_running_instances(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let guard = state.running.lock().await;
    Ok(guard.keys().cloned().collect())
}

#[tauri::command]
async fn cmd_launch_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<(), String> {
    {
        let running = state.running.lock().await;
        if running.contains_key(&instance_id) {
            return Err("Instance is already running".into());
        }
    }

    let mut inst = get_instance(&state.paths, &instance_id).map_err(map_err)?;
    let cfg = LauncherConfig::load(&state.paths.config_dir).map_err(map_err)?;
    let accounts = AccountStore::load(&state.paths.config_dir).map_err(map_err)?;
    let account = accounts
        .active_account()
        .cloned()
        .ok_or_else(|| "No active account. Create an offline profile on the Accounts page first.".to_string())?;

    let progress = progress_emitter(app.clone());
    let task_id = format!("launch-{instance_id}");

    // 1. Fetch vanilla version detail
    let vanilla = fetch_version_detail(&state.paths, &inst.mc_version)
        .await
        .map_err(map_err)?;

    // 2. Resolve Java runtime early (Forge/NeoForge installers need Java too)
    let java_override = inst
        .java_path
        .as_deref()
        .or(cfg.java_path_override.as_deref());
    let java_comp = vanilla.java_version.as_ref().map(|j| j.component.as_str());
    let java_major = vanilla
        .java_version
        .as_ref()
        .map(|j| j.major_version)
        .unwrap_or(21);
    let java_bin = resolve_java_for_version(
        &state.paths,
        java_override,
        java_comp,
        java_major,
        &task_id,
        progress.clone(),
    )
    .await
    .map_err(map_err)?;

    // 3. Resolve and merge mod loader profile
    let merged = resolve_and_merge_loader(
        &state.paths,
        &vanilla,
        inst.loader,
        inst.loader_version.as_deref(),
        Some(&java_bin),
        &task_id,
        progress.clone(),
    )
    .await
    .map_err(map_err)?;

    // 4. Download client JAR, libraries, natives, and assets
    let client_jar = ensure_version_installed(
        &state.paths,
        &merged,
        &inst.natives_dir(&state.paths),
        &task_id,
        progress.clone(),
    )
    .await
    .map_err(map_err)?;

    // 5. Build launch command
    let spec = build_launch_spec(
        &state.paths,
        &inst,
        &merged,
        &account,
        java_bin,
        &client_jar,
        Platform::current(),
    )
    .map_err(map_err)?;

    inst.last_played = Some(chrono::Utc::now());
    let _ = inst.save(&state.paths);

    // 6. Spawn JVM and stream logs to frontend
    let log_app = app.clone();
    let log_id = instance_id.clone();
    let child = spawn_game_process(&spec, move |line| {
        let _ = log_app.emit(
            "game-log",
            &GameLogEvent {
                instance_id: log_id.clone(),
                line,
            },
        );
    })
    .map_err(map_err)?;

    state
        .running
        .lock()
        .await
        .insert(instance_id.clone(), child);

    // Monitor exit in background
    let running_map = state.running.clone();
    let exit_app = app.clone();
    let exit_id = instance_id.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let mut guard = running_map.lock().await;
            let Some(child) = guard.get_mut(&exit_id) else {
                break;
            };
            match child.try_wait() {
                Ok(Some(status)) => {
                    guard.remove(&exit_id);
                    let _ = exit_app.emit(
                        "game-exit",
                        &GameExitEvent {
                            instance_id: exit_id.clone(),
                            code: status.code(),
                        },
                    );
                    break;
                }
                Ok(None) => {}
                Err(_) => {
                    guard.remove(&exit_id);
                    let _ = exit_app.emit(
                        "game-exit",
                        &GameExitEvent {
                            instance_id: exit_id.clone(),
                            code: None,
                        },
                    );
                    break;
                }
            }
        }
    });

    Ok(())
}

#[tauri::command]
async fn cmd_kill_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<(), String> {
    let mut guard = state.running.lock().await;
    if let Some(mut child) = guard.remove(&instance_id) {
        let _ = child.kill().await;
        let _ = app.emit(
            "game-exit",
            &GameExitEvent {
                instance_id,
                code: None,
            },
        );
        Ok(())
    } else {
        Err("Instance is not running".into())
    }
}

#[tauri::command]
async fn cmd_list_accounts(state: State<'_, AppState>) -> Result<Vec<PublicAccount>, String> {
    let store = AccountStore::load(&state.paths.config_dir).map_err(map_err)?;
    Ok(store.public_list())
}

#[tauri::command]
async fn cmd_add_offline_account(
    state: State<'_, AppState>,
    username: String,
) -> Result<Vec<PublicAccount>, String> {
    let mut store = AccountStore::load(&state.paths.config_dir).map_err(map_err)?;
    store.add_offline(&username).map_err(map_err)?;
    store.save(&state.paths.config_dir).map_err(map_err)?;
    Ok(store.public_list())
}

#[tauri::command]
async fn cmd_remove_account(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<PublicAccount>, String> {
    let mut store = AccountStore::load(&state.paths.config_dir).map_err(map_err)?;
    store.remove(&id);
    store.save(&state.paths.config_dir).map_err(map_err)?;
    Ok(store.public_list())
}

#[tauri::command]
async fn cmd_set_active_account(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<PublicAccount>, String> {
    let mut store = AccountStore::load(&state.paths.config_dir).map_err(map_err)?;
    store.set_active(&id).map_err(map_err)?;
    store.save(&state.paths.config_dir).map_err(map_err)?;
    Ok(store.public_list())
}

#[tauri::command]
async fn cmd_start_ms_login(state: State<'_, AppState>) -> Result<DeviceCodeResponse, String> {
    let cfg = LauncherConfig::load(&state.paths.config_dir).map_err(map_err)?;
    start_microsoft_device_code(cfg.ms_client_id.as_deref())
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_get_settings(state: State<'_, AppState>) -> Result<PublicSettings, String> {
    let cfg = LauncherConfig::load(&state.paths.config_dir).map_err(map_err)?;
    let env_present = std::env::var("CURSEFORGE_API_KEY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    Ok(PublicSettings {
        has_curseforge_key: cfg.effective_curseforge_key().is_some(),
        curseforge_key_from_env: env_present,
        java_path_override: cfg.java_path_override,
        default_memory_mb: cfg.default_memory_mb,
        ms_client_id: cfg.ms_client_id,
    })
}

#[tauri::command]
async fn cmd_save_settings(
    state: State<'_, AppState>,
    curseforge_api_key: Option<String>,
    clear_curseforge_key: Option<bool>,
    java_path_override: Option<String>,
    default_memory_mb: Option<u32>,
    ms_client_id: Option<String>,
) -> Result<PublicSettings, String> {
    let mut cfg = LauncherConfig::load(&state.paths.config_dir).map_err(map_err)?;
    if clear_curseforge_key == Some(true) {
        cfg.curseforge_api_key = None;
    } else if let Some(key) = curseforge_api_key {
        let trimmed = key.trim().to_string();
        if !trimmed.is_empty() {
            cfg.curseforge_api_key = Some(trimmed);
        }
    }
    if let Some(java) = java_path_override {
        let trimmed = java.trim().to_string();
        cfg.java_path_override = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
    }
    if let Some(mem) = default_memory_mb {
        cfg.default_memory_mb = mem.clamp(512, 65536);
    }
    if let Some(cid) = ms_client_id {
        let trimmed = cid.trim().to_string();
        cfg.ms_client_id = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
    }
    cfg.save(&state.paths.config_dir).map_err(map_err)?;
    cmd_get_settings(state).await
}

#[tauri::command]
async fn cmd_detect_javas() -> Result<Vec<JavaRuntimeInfo>, String> {
    Ok(detect_system_javas())
}

#[tauri::command]
async fn cmd_list_installed_mods(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<Vec<InstalledMod>, String> {
    let inst = get_instance(&state.paths, &instance_id).map_err(map_err)?;
    list_installed_mods(&state.paths, &inst).map_err(map_err)
}

#[tauri::command]
async fn cmd_toggle_mod(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
    enable: bool,
) -> Result<Vec<InstalledMod>, String> {
    let inst = get_instance(&state.paths, &instance_id).map_err(map_err)?;
    toggle_mod(&state.paths, &inst, &file_name, enable).map_err(map_err)?;
    list_installed_mods(&state.paths, &inst).map_err(map_err)
}

#[tauri::command]
async fn cmd_remove_mod(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
) -> Result<Vec<InstalledMod>, String> {
    let inst = get_instance(&state.paths, &instance_id).map_err(map_err)?;
    remove_mod(&state.paths, &inst, &file_name).map_err(map_err)?;
    list_installed_mods(&state.paths, &inst).map_err(map_err)
}

#[tauri::command]
async fn cmd_search_mods(
    state: State<'_, AppState>,
    source: ModSource,
    query: String,
    mc_version: Option<String>,
    loader: Option<ModLoader>,
) -> Result<Vec<ModSearchResult>, String> {
    match source {
        ModSource::Modrinth => search_modrinth(&query, mc_version.as_deref(), loader, 20)
            .await
            .map_err(map_err),
        ModSource::CurseForge => {
            let cfg = LauncherConfig::load(&state.paths.config_dir).map_err(map_err)?;
            let key = cfg.effective_curseforge_key();
            search_curseforge(key.as_deref(), &query, mc_version.as_deref(), loader, 20)
                .await
                .map_err(map_err)
        }
        ModSource::Local => Ok(Vec::new()),
    }
}

#[tauri::command]
async fn cmd_get_mod_versions(
    state: State<'_, AppState>,
    source: ModSource,
    project_id: String,
    mc_version: Option<String>,
    loader: Option<ModLoader>,
) -> Result<Vec<ModVersionSummary>, String> {
    match source {
        ModSource::Modrinth => {
            get_modrinth_versions(&project_id, mc_version.as_deref(), loader)
                .await
                .map_err(map_err)
        }
        ModSource::CurseForge => {
            let cfg = LauncherConfig::load(&state.paths.config_dir).map_err(map_err)?;
            let key = cfg.effective_curseforge_key();
            get_curseforge_files(key.as_deref(), &project_id, mc_version.as_deref(), loader)
                .await
                .map_err(map_err)
        }
        ModSource::Local => Ok(Vec::new()),
    }
}

#[tauri::command]
async fn cmd_install_mod(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    source: ModSource,
    project_id: String,
    version_id: String,
    mod_title: Option<String>,
) -> Result<Vec<String>, String> {
    let inst = get_instance(&state.paths, &instance_id).map_err(map_err)?;
    let progress = progress_emitter(app);
    let task_id = format!("mod-{instance_id}");
    match source {
        ModSource::Modrinth => install_modrinth_version(
            &state.paths,
            &inst,
            &version_id,
            mod_title.as_deref(),
            &task_id,
            progress,
        )
        .await
        .map_err(map_err),
        ModSource::CurseForge => {
            let cfg = LauncherConfig::load(&state.paths.config_dir).map_err(map_err)?;
            let key = cfg.effective_curseforge_key();
            install_curseforge_file(
                key.as_deref(),
                &state.paths,
                &inst,
                &project_id,
                &version_id,
                mod_title.as_deref(),
                &task_id,
                progress,
            )
            .await
            .map_err(map_err)
        }
        ModSource::Local => Err("Cannot download local mod".into()),
    }
}

#[tauri::command]
async fn cmd_import_mrpack(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<Instance, String> {
    let cfg = LauncherConfig::load(&state.paths.config_dir).map_err(map_err)?;
    let progress = progress_emitter(app);
    import_mrpack(
        &state.paths,
        &PathBuf::from(path),
        cfg.default_memory_mb,
        "mrpack-import",
        progress,
    )
    .await
    .map_err(map_err)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paths = LauncherPaths::default_paths().expect("Failed to determine launcher directories");
    let _ = paths.ensure_dirs();

    tauri::Builder::default()
        .manage(AppState {
            paths,
            running: Arc::new(Mutex::new(HashMap::new())),
        })
        .invoke_handler(tauri::generate_handler![
            get_version_manifest,
            get_loader_versions,
            cmd_list_instances,
            cmd_create_instance,
            cmd_update_instance,
            cmd_delete_instance,
            cmd_list_running_instances,
            cmd_launch_instance,
            cmd_kill_instance,
            cmd_list_accounts,
            cmd_add_offline_account,
            cmd_remove_account,
            cmd_set_active_account,
            cmd_start_ms_login,
            cmd_get_settings,
            cmd_save_settings,
            cmd_detect_javas,
            cmd_list_installed_mods,
            cmd_toggle_mod,
            cmd_remove_mod,
            cmd_search_mods,
            cmd_get_mod_versions,
            cmd_install_mod,
            cmd_import_mrpack,
            cmd_set_window_background,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Portal Launcher");
}
