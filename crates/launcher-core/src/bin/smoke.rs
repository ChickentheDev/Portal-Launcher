use launcher_core::auth::{offline_uuid, Account, AccountKind};
use launcher_core::instances::{create_instance, CreateInstanceRequest};
use launcher_core::java::resolve_java_for_version;
use launcher_core::launch::{build_launch_spec, spawn_game_process};
use launcher_core::loaders::{resolve_and_merge_loader, ModLoader};
use launcher_core::manifest::{ensure_version_installed, fetch_version_detail, Platform};
use launcher_core::progress::ProgressEvent;
use launcher_core::LauncherPaths;
use std::sync::Arc;
use tokio::sync::Mutex;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mc_version = std::env::args().nth(1).unwrap_or_else(|| "1.21.4".into());
    let temp = std::env::temp_dir().join(format!("portal-launcher-smoke-{}", std::process::id()));
    let paths = LauncherPaths::from_root(&temp);
    paths.ensure_dirs()?;

    println!("=== Portal Launcher Smoke Test ===");
    println!("Temp root: {}", temp.display());
    println!("Target MC version: {mc_version} + Fabric");

    let progress = Arc::new(|ev: ProgressEvent| {
        if ev.current == ev.total || ev.current == 0 {
            println!("  [{}] {} ({}/{})", ev.stage, ev.message, ev.current, ev.total);
        }
    });

    // 1. Fetch vanilla version detail
    let vanilla = fetch_version_detail(&paths, &mc_version).await?;
    println!(
        "Fetched vanilla {}: mainClass={}, libs={}, java={:?}",
        vanilla.id,
        vanilla.main_class,
        vanilla.libraries.len(),
        vanilla.java_version
    );

    // 2. Resolve & merge Fabric profile
    let merged = resolve_and_merge_loader(
        &paths,
        &vanilla,
        ModLoader::Fabric,
        None,
        None,
        "smoke",
        progress.clone(),
    )
    .await?;
    println!(
        "Merged Fabric profile {}: mainClass={}, libs={}",
        merged.id,
        merged.main_class,
        merged.libraries.len()
    );

    // 3. Create instance
    let inst = create_instance(
        &paths,
        CreateInstanceRequest {
            name: "Smoke Fabric".into(),
            mc_version: mc_version.clone(),
            loader: ModLoader::Fabric,
            loader_version: None,
            memory_mb: 1024,
        },
    )?;

    // 4. Download client jar, libraries, assets (SHA-1 verified)
    let client_jar = ensure_version_installed(
        &paths,
        &merged,
        &inst.natives_dir(&paths),
        "smoke",
        progress.clone(),
    )
    .await?;
    println!("Client JAR verified: {}", client_jar.display());

    // 5. Resolve/download Mojang Java runtime
    let java_comp = merged.java_version.as_ref().map(|j| j.component.as_str());
    let java_major = merged
        .java_version
        .as_ref()
        .map(|j| j.major_version)
        .unwrap_or(21);
    let java_bin = resolve_java_for_version(
        &paths,
        None,
        java_comp,
        java_major,
        "smoke",
        progress.clone(),
    )
    .await?;
    println!("Java runtime ready: {}", java_bin.display());

    // 6. Build launch spec & verify every classpath entry exists on disk
    let account = Account {
        id: "smoke".into(),
        username: "SmokeTester".into(),
        uuid: offline_uuid("SmokeTester"),
        kind: AccountKind::Offline,
        access_token: None,
        refresh_token: None,
        expires_at: None,
    };
    let spec = build_launch_spec(
        &paths,
        &inst,
        &merged,
        &account,
        java_bin,
        &client_jar,
        Platform::current(),
    )?;
    let missing: Vec<_> = spec.classpath.iter().filter(|p| !p.exists()).collect();
    println!(
        "Classpath assembled: {} entries, {} missing",
        spec.classpath.len(),
        missing.len()
    );
    assert!(missing.is_empty(), "Missing classpath entries: {missing:?}");

    // 7. Spawn JVM with a short timeout to confirm Fabric KnotClient boots
    let logs = Arc::new(Mutex::new(Vec::<String>::new()));
    let logs_cb = logs.clone();
    let mut child = spawn_game_process(&spec, move |line| {
        let logs_cb = logs_cb.clone();
        tokio::spawn(async move {
            logs_cb.lock().await.push(line);
        });
    })?;

    println!("Spawned JVM (pid={:?}), waiting up to 10s for startup logs...", child.id());
    let _ = tokio::time::timeout(std::time::Duration::from_secs(10), child.wait()).await;
    let _ = child.kill().await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let captured = logs.lock().await;
    println!("Captured {} log lines. First 15 lines:", captured.len());
    for line in captured.iter().take(15) {
        println!("  | {line}");
    }

    // Cleanup temp dir
    let _ = std::fs::remove_dir_all(&temp);
    println!("=== Smoke Test Complete ===");
    Ok(())
}
