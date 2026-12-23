use crate::loaders::ModLoader;
use crate::{LauncherError, LauncherPaths, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: ModLoader,
    #[serde(default)]
    pub loader_version: Option<String>,
    pub memory_mb: u32,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub jvm_args: Vec<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub last_played: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInstanceRequest {
    pub name: String,
    pub mc_version: String,
    pub loader: ModLoader,
    #[serde(default)]
    pub loader_version: Option<String>,
    #[serde(default = "default_mem")]
    pub memory_mb: u32,
}

fn default_mem() -> u32 {
    2048
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInstanceRequest {
    pub id: String,
    pub name: Option<String>,
    pub memory_mb: Option<u32>,
    pub java_path: Option<Option<String>>,
    pub jvm_args: Option<Vec<String>>,
}

impl Instance {
    pub fn dir(&self, paths: &LauncherPaths) -> PathBuf {
        paths.instances_dir().join(&self.id)
    }

    pub fn game_dir(&self, paths: &LauncherPaths) -> PathBuf {
        self.dir(paths).join("minecraft")
    }

    pub fn mods_dir(&self, paths: &LauncherPaths) -> PathBuf {
        self.game_dir(paths).join("mods")
    }

    pub fn natives_dir(&self, paths: &LauncherPaths) -> PathBuf {
        self.dir(paths).join("natives")
    }

    pub fn metadata_path(&self, paths: &LauncherPaths) -> PathBuf {
        self.dir(paths).join("instance.json")
    }

    pub fn ensure_layout(&self, paths: &LauncherPaths) -> Result<()> {
        let game = self.game_dir(paths);
        for sub in ["mods", "config", "saves", "resourcepacks", "logs"] {
            std::fs::create_dir_all(game.join(sub))?;
        }
        std::fs::create_dir_all(self.natives_dir(paths))?;
        Ok(())
    }

    pub fn save(&self, paths: &LauncherPaths) -> Result<()> {
        self.ensure_layout(paths)?;
        let raw = serde_json::to_string_pretty(self)?;
        std::fs::write(self.metadata_path(paths), raw)?;
        Ok(())
    }
}

pub fn create_instance(paths: &LauncherPaths, req: CreateInstanceRequest) -> Result<Instance> {
    let name = req.name.trim();
    if name.is_empty() {
        return Err(LauncherError::InvalidInput(
            "Instance name cannot be empty".into(),
        ));
    }
    if req.mc_version.trim().is_empty() {
        return Err(LauncherError::InvalidInput(
            "Minecraft version cannot be empty".into(),
        ));
    }
    paths.ensure_dirs()?;

    let id = uuid::Uuid::new_v4().to_string();
    let instance = Instance {
        id,
        name: name.to_string(),
        mc_version: req.mc_version.trim().to_string(),
        loader: req.loader,
        loader_version: req
            .loader_version
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        memory_mb: req.memory_mb.clamp(512, 65536),
        java_path: None,
        jvm_args: Vec::new(),
        created_at: Utc::now(),
        last_played: None,
    };
    instance.save(paths)?;
    Ok(instance)
}

pub fn list_instances(paths: &LauncherPaths) -> Result<Vec<Instance>> {
    let dir = paths.instances_dir();
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut instances = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let meta = entry.path().join("instance.json");
        if meta.is_file() {
            if let Ok(raw) = std::fs::read_to_string(&meta) {
                if let Ok(inst) = serde_json::from_str::<Instance>(&raw) {
                    instances.push(inst);
                }
            }
        }
    }
    instances.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(instances)
}

pub fn get_instance(paths: &LauncherPaths, id: &str) -> Result<Instance> {
    let meta = paths.instances_dir().join(id).join("instance.json");
    if !meta.is_file() {
        return Err(LauncherError::NotFound(format!("Instance {id}")));
    }
    let raw = std::fs::read_to_string(&meta)?;
    Ok(serde_json::from_str(&raw)?)
}

pub fn update_instance(paths: &LauncherPaths, req: UpdateInstanceRequest) -> Result<Instance> {
    let mut inst = get_instance(paths, &req.id)?;
    if let Some(name) = req.name {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(LauncherError::InvalidInput(
                "Instance name cannot be empty".into(),
            ));
        }
        inst.name = trimmed.to_string();
    }
    if let Some(mem) = req.memory_mb {
        inst.memory_mb = mem.clamp(512, 65536);
    }
    if let Some(java_opt) = req.java_path {
        inst.java_path = java_opt
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
    }
    if let Some(args) = req.jvm_args {
        inst.jvm_args = args;
    }
    inst.save(paths)?;
    Ok(inst)
}

pub fn delete_instance(paths: &LauncherPaths, id: &str) -> Result<()> {
    let dir = paths.instances_dir().join(id);
    if !dir.exists() {
        return Err(LauncherError::NotFound(format!("Instance {id}")));
    }
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_crud_creates_game_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::from_root(dir.path());

        let inst = create_instance(
            &paths,
            CreateInstanceRequest {
                name: "Survival Fabric".into(),
                mc_version: "1.21.4".into(),
                loader: ModLoader::Fabric,
                loader_version: Some("0.16.10".into()),
                memory_mb: 4096,
            },
        )
        .unwrap();

        assert!(inst.mods_dir(&paths).is_dir());
        assert!(inst.game_dir(&paths).join("config").is_dir());
        assert!(inst.game_dir(&paths).join("saves").is_dir());

        let listed = list_instances(&paths).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Survival Fabric");

        let updated = update_instance(
            &paths,
            UpdateInstanceRequest {
                id: inst.id.clone(),
                name: Some("Renamed".into()),
                memory_mb: Some(6144),
                java_path: None,
                jvm_args: None,
            },
        )
        .unwrap();
        assert_eq!(updated.name, "Renamed");
        assert_eq!(updated.memory_mb, 6144);

        delete_instance(&paths, &inst.id).unwrap();
        assert!(list_instances(&paths).unwrap().is_empty());
    }
}
