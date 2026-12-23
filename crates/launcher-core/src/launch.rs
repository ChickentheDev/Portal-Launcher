use crate::auth::Account;
use crate::instances::Instance;
use crate::manifest::{
    evaluate_rules, filter_libraries_for_platform, resolve_library_artifact, ArgumentItem, Platform,
    VersionDetail,
};
use crate::{LauncherPaths, Result, LAUNCHER_NAME, LAUNCHER_VERSION};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

#[derive(Debug, Clone)]
pub struct LaunchCommandSpec {
    pub java_bin: PathBuf,
    pub working_dir: PathBuf,
    pub jvm_args: Vec<String>,
    pub main_class: String,
    pub game_args: Vec<String>,
    pub classpath: Vec<PathBuf>,
}

impl LaunchCommandSpec {
    pub fn full_args(&self) -> Vec<String> {
        let mut all = Vec::with_capacity(self.jvm_args.len() + 1 + self.game_args.len());
        all.extend(self.jvm_args.iter().cloned());
        all.push(self.main_class.clone());
        all.extend(self.game_args.iter().cloned());
        all
    }
}

/// Assembles the deduplicated classpath (applicable libraries + client JAR).
pub fn assemble_classpath(
    paths: &LauncherPaths,
    detail: &VersionDetail,
    client_jar: &Path,
    platform: Platform,
) -> Result<Vec<PathBuf>> {
    let mut cp = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for lib in filter_libraries_for_platform(&detail.libraries, platform) {
        if let Some((rel, _, _)) = resolve_library_artifact(lib)? {
            let full = paths.libraries_dir().join(rel);
            if seen.insert(full.clone()) {
                cp.push(full);
            }
        }
    }

    if seen.insert(client_jar.to_path_buf()) {
        cp.push(client_jar.to_path_buf());
    }

    Ok(cp)
}

/// Builds the full JVM + game argument list for launching an instance.
/// Handles both modern arguments (with rules) and legacy minecraftArguments.
pub fn build_launch_spec(
    paths: &LauncherPaths,
    instance: &Instance,
    detail: &VersionDetail,
    account: &Account,
    java_bin: PathBuf,
    client_jar: &Path,
    platform: Platform,
) -> Result<LaunchCommandSpec> {
    let classpath = assemble_classpath(paths, detail, client_jar, platform)?;
    let cp_joined = classpath
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(platform.classpath_separator());

    let game_dir = instance.game_dir(paths);
    let natives_dir = instance.natives_dir(paths);
    let assets_dir = paths.assets_dir();
    let asset_index_name = detail
        .asset_index
        .as_ref()
        .map(|a| a.id.clone())
        .or_else(|| detail.assets.clone())
        .unwrap_or_else(|| "legacy".to_string());

    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", account.username.clone());
    vars.insert("version_name", detail.id.clone());
    vars.insert("game_directory", game_dir.display().to_string());
    vars.insert("assets_root", assets_dir.display().to_string());
    vars.insert(
        "game_assets",
        assets_dir.join("virtual/legacy").display().to_string(),
    );
    vars.insert("assets_index_name", asset_index_name);
    vars.insert("auth_uuid", account.uuid.clone());
    vars.insert(
        "auth_access_token",
        account
            .access_token
            .clone()
            .unwrap_or_else(|| "0".to_string()),
    );
    vars.insert("auth_session", "token:0:0".to_string());
    vars.insert("clientid", "0".to_string());
    vars.insert("auth_xuid", "0".to_string());
    vars.insert(
        "user_type",
        match account.kind {
            crate::auth::AccountKind::Microsoft => "msa".to_string(),
            crate::auth::AccountKind::Offline => "legacy".to_string(),
        },
    );
    vars.insert("user_properties", "{}".to_string());
    vars.insert(
        "version_type",
        detail.kind.clone().unwrap_or_else(|| "release".to_string()),
    );
    vars.insert("natives_directory", natives_dir.display().to_string());
    vars.insert("launcher_name", LAUNCHER_NAME.to_string());
    vars.insert("launcher_version", LAUNCHER_VERSION.to_string());
    vars.insert("classpath", cp_joined);
    vars.insert(
        "classpath_separator",
        platform.classpath_separator().to_string(),
    );
    vars.insert(
        "library_directory",
        paths.libraries_dir().display().to_string(),
    );

    let features: HashMap<String, bool> = HashMap::new();

    let mut jvm_args = vec![
        format!("-Xmx{}M", instance.memory_mb),
        format!(
            "-Xms{}M",
            (instance.memory_mb / 2).max(512).min(instance.memory_mb)
        ),
    ];
    jvm_args.extend(instance.jvm_args.iter().cloned());

    let mut has_cp_flag = false;
    if let Some(ref arguments) = detail.arguments {
        if !arguments.jvm.is_empty() {
            let expanded = expand_argument_items(&arguments.jvm, platform, &features, &vars);
            for arg in expanded {
                if arg == "-cp" || arg == "-classpath" {
                    has_cp_flag = true;
                }
                jvm_args.push(arg);
            }
        }
    }

    if !has_cp_flag {
        if platform.os == "osx" {
            jvm_args.push("-XstartOnFirstThread".to_string());
        }
        jvm_args.push(format!("-Djava.library.path={}", natives_dir.display()));
        jvm_args.push("-cp".to_string());
        jvm_args.push(vars.get("classpath").cloned().unwrap_or_default());
    }

    let game_args = if let Some(ref arguments) = detail.arguments {
        expand_argument_items(&arguments.game, platform, &features, &vars)
    } else if let Some(ref legacy) = detail.minecraft_arguments {
        legacy
            .split_whitespace()
            .map(|tok| substitute_vars(tok, &vars))
            .collect()
    } else {
        Vec::new()
    };

    Ok(LaunchCommandSpec {
        java_bin,
        working_dir: game_dir,
        jvm_args,
        main_class: detail.main_class.clone(),
        game_args,
        classpath,
    })
}

fn expand_argument_items(
    items: &[ArgumentItem],
    platform: Platform,
    features: &HashMap<String, bool>,
    vars: &HashMap<&str, String>,
) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        match item {
            ArgumentItem::Simple(s) => out.push(substitute_vars(s, vars)),
            ArgumentItem::Conditional { rules, value } => {
                if evaluate_rules(rules, platform, features) {
                    for s in value.as_vec() {
                        out.push(substitute_vars(&s, vars));
                    }
                }
            }
        }
    }
    out
}

pub fn substitute_vars(input: &str, vars: &HashMap<&str, String>) -> String {
    let mut result = input.to_string();
    for (k, v) in vars {
        let placeholder = format!("${{{k}}}");
        if result.contains(&placeholder) {
            result = result.replace(&placeholder, v);
        }
    }
    result
}

/// Spawns the Minecraft JVM process and streams stdout/stderr lines to on_log.
pub fn spawn_game_process<F>(spec: &LaunchCommandSpec, on_log: F) -> Result<Child>
where
    F: Fn(String) + Send + Sync + 'static,
{
    std::fs::create_dir_all(&spec.working_dir)?;

    let mut cmd = Command::new(&spec.java_bin);
    cmd.current_dir(&spec.working_dir)
        .args(spec.full_args())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(false);

    let mut child = cmd.spawn()?;
    let on_log = std::sync::Arc::new(on_log);

    if let Some(stdout) = child.stdout.take() {
        let cb = on_log.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                cb(line);
            }
        });
    }

    if let Some(stderr) = child.stderr.take() {
        let cb = on_log.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                cb(format!("[stderr] {line}"));
            }
        });
    }

    Ok(child)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{offline_uuid, AccountKind};
    use crate::instances::{create_instance, CreateInstanceRequest};
    use crate::loaders::ModLoader;

    #[test]
    fn build_modern_arguments_with_rules_and_substitution() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::from_root(dir.path());
        let inst = create_instance(
            &paths,
            CreateInstanceRequest {
                name: "Modern".into(),
                mc_version: "1.21.4".into(),
                loader: ModLoader::Vanilla,
                loader_version: None,
                memory_mb: 3072,
            },
        )
        .unwrap();

        let detail: VersionDetail = serde_json::from_str(
            r#"{
              "id": "1.21.4",
              "type": "release",
              "mainClass": "net.minecraft.client.main.Main",
              "assets": "19",
              "arguments": {
                "game": [
                  "--username", "${auth_player_name}",
                  "--version", "${version_name}",
                  "--uuid", "${auth_uuid}",
                  {
                    "rules": [{ "action": "allow", "features": { "is_demo_user": true } }],
                    "value": "--demo"
                  }
                ],
                "jvm": [
                  {
                    "rules": [{ "action": "allow", "os": { "name": "osx" } }],
                    "value": "-XstartOnFirstThread"
                  },
                  "-Djava.library.path=${natives_directory}",
                  "-cp",
                  "${classpath}"
                ]
              },
              "libraries": [
                { "name": "com.mojang:brigadier:1.3.10" }
              ]
            }"#,
        )
        .unwrap();

        let account = Account {
            id: "a1".into(),
            username: "Notch".into(),
            uuid: offline_uuid("Notch"),
            kind: AccountKind::Offline,
            access_token: None,
            refresh_token: None,
            expires_at: None,
        };

        let linux = Platform {
            os: "linux",
            arch: "x86_64",
        };
        let spec = build_launch_spec(
            &paths,
            &inst,
            &detail,
            &account,
            PathBuf::from("/usr/bin/java"),
            Path::new("/tmp/client.jar"),
            linux,
        )
        .unwrap();

        assert!(spec.jvm_args.contains(&"-Xmx3072M".to_string()));
        assert!(!spec.jvm_args.contains(&"-XstartOnFirstThread".to_string()));
        assert!(!spec.game_args.contains(&"--demo".to_string()));
        assert!(spec.game_args.contains(&"Notch".to_string()));
        assert!(spec
            .game_args
            .contains(&"b50ad385-829d-3141-a216-7e7d7539ba7f".to_string()));

        let mac = Platform {
            os: "osx",
            arch: "aarch64",
        };
        let mac_spec = build_launch_spec(
            &paths,
            &inst,
            &detail,
            &account,
            PathBuf::from("/usr/bin/java"),
            Path::new("/tmp/client.jar"),
            mac,
        )
        .unwrap();
        assert!(mac_spec
            .jvm_args
            .contains(&"-XstartOnFirstThread".to_string()));
    }

    #[test]
    fn build_legacy_minecraft_arguments() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::from_root(dir.path());
        let inst = create_instance(
            &paths,
            CreateInstanceRequest {
                name: "Legacy".into(),
                mc_version: "1.12.2".into(),
                loader: ModLoader::Vanilla,
                loader_version: None,
                memory_mb: 2048,
            },
        )
        .unwrap();

        let detail: VersionDetail = serde_json::from_str(
            r#"{
              "id": "1.12.2",
              "mainClass": "net.minecraft.client.main.Main",
              "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory}",
              "libraries": []
            }"#,
        )
        .unwrap();

        let account = Account {
            id: "a1".into(),
            username: "Steve".into(),
            uuid: offline_uuid("Steve"),
            kind: AccountKind::Offline,
            access_token: None,
            refresh_token: None,
            expires_at: None,
        };

        let linux = Platform {
            os: "linux",
            arch: "x86_64",
        };
        let spec = build_launch_spec(
            &paths,
            &inst,
            &detail,
            &account,
            PathBuf::from("/usr/bin/java"),
            Path::new("/tmp/client.jar"),
            linux,
        )
        .unwrap();

        assert_eq!(spec.game_args[0], "--username");
        assert_eq!(spec.game_args[1], "Steve");
        assert_eq!(spec.game_args[2], "--version");
        assert_eq!(spec.game_args[3], "1.12.2");
        assert!(spec.jvm_args.contains(&"-cp".to_string()));
    }
}
