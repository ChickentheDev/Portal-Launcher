import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  GameExitEvent,
  GameLogEvent,
  InstalledMod,
  Instance,
  JavaRuntimeInfo,
  LoaderVersionInfo,
  ModLoader,
  ModSearchResult,
  ModSource,
  ModVersionSummary,
  ProgressEvent,
  PublicAccount,
  PublicSettings,
  VersionManifest,
} from "./types";

export const api = {
  getVersionManifest: () => invoke<VersionManifest>("get_version_manifest"),
  getLoaderVersions: (loader: ModLoader, mcVersion: string) =>
    invoke<LoaderVersionInfo[]>("get_loader_versions", { loader, mcVersion }),

  listInstances: () => invoke<Instance[]>("cmd_list_instances"),
  createInstance: (req: {
    name: string;
    mcVersion: string;
    loader: ModLoader;
    loaderVersion?: string | null;
    memoryMb: number;
  }) => invoke<Instance>("cmd_create_instance", { req }),
  updateInstance: (req: {
    id: string;
    name?: string;
    memoryMb?: number;
    javaPath?: string | null;
    jvmArgs?: string[];
  }) => invoke<Instance>("cmd_update_instance", { req }),
  deleteInstance: (id: string) => invoke<void>("cmd_delete_instance", { id }),

  listRunningInstances: () => invoke<string[]>("cmd_list_running_instances"),
  launchInstance: (instanceId: string) =>
    invoke<void>("cmd_launch_instance", { instanceId }),
  killInstance: (instanceId: string) =>
    invoke<void>("cmd_kill_instance", { instanceId }),

  listAccounts: () => invoke<PublicAccount[]>("cmd_list_accounts"),
  addOfflineAccount: (username: string) =>
    invoke<PublicAccount[]>("cmd_add_offline_account", { username }),
  removeAccount: (id: string) =>
    invoke<PublicAccount[]>("cmd_remove_account", { id }),
  setActiveAccount: (id: string) =>
    invoke<PublicAccount[]>("cmd_set_active_account", { id }),

  getSettings: () => invoke<PublicSettings>("cmd_get_settings"),
  saveSettings: (payload: {
    curseforgeApiKey?: string;
    clearCurseforgeKey?: boolean;
    javaPathOverride?: string;
    defaultMemoryMb?: number;
    msClientId?: string;
  }) => invoke<PublicSettings>("cmd_save_settings", payload),
  detectJavas: () => invoke<JavaRuntimeInfo[]>("cmd_detect_javas"),

  listInstalledMods: (instanceId: string) =>
    invoke<InstalledMod[]>("cmd_list_installed_mods", { instanceId }),
  toggleMod: (instanceId: string, fileName: string, enable: boolean) =>
    invoke<InstalledMod[]>("cmd_toggle_mod", { instanceId, fileName, enable }),
  removeMod: (instanceId: string, fileName: string) =>
    invoke<InstalledMod[]>("cmd_remove_mod", { instanceId, fileName }),

  searchMods: (
    source: ModSource,
    query: string,
    mcVersion?: string,
    loader?: ModLoader
  ) =>
    invoke<ModSearchResult[]>("cmd_search_mods", {
      source,
      query,
      mcVersion,
      loader,
    }),
  getModVersions: (
    source: ModSource,
    projectId: string,
    mcVersion?: string,
    loader?: ModLoader
  ) =>
    invoke<ModVersionSummary[]>("cmd_get_mod_versions", {
      source,
      projectId,
      mcVersion,
      loader,
    }),
  installMod: (
    instanceId: string,
    source: ModSource,
    projectId: string,
    versionId: string,
    modTitle?: string
  ) =>
    invoke<string[]>("cmd_install_mod", {
      instanceId,
      source,
      projectId,
      versionId,
      modTitle,
    }),

  onProgress: (cb: (ev: ProgressEvent) => void): Promise<UnlistenFn> =>
    listen<ProgressEvent>("download-progress", (e) => cb(e.payload)),
  onGameLog: (cb: (ev: GameLogEvent) => void): Promise<UnlistenFn> =>
    listen<GameLogEvent>("game-log", (e) => cb(e.payload)),
  onGameExit: (cb: (ev: GameExitEvent) => void): Promise<UnlistenFn> =>
    listen<GameExitEvent>("game-exit", (e) => cb(e.payload)),
};

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function formatDownloads(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

export function progressPercent(current: number, total: number): number {
  if (total <= 0) return 0;
  return Math.min(100, Math.round((current / total) * 100));
}
