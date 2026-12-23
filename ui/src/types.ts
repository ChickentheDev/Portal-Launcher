export type ModLoader = "vanilla" | "fabric" | "quilt" | "neoforge" | "forge";
export type ModSource = "modrinth" | "curseforge" | "local";

export interface VersionEntry {
  id: string;
  type: string;
  url: string;
  time: string;
  releaseTime: string;
}

export interface VersionManifest {
  latest: { release: string; snapshot: string };
  versions: VersionEntry[];
}

export interface LoaderVersionInfo {
  version: string;
  stable: boolean;
}

export interface Instance {
  id: string;
  name: string;
  mcVersion: string;
  loader: ModLoader;
  loaderVersion?: string | null;
  memoryMb: number;
  javaPath?: string | null;
  jvmArgs: string[];
  createdAt: string;
  lastPlayed?: string | null;
}

export interface PublicAccount {
  id: string;
  username: string;
  uuid: string;
  kind: "offline" | "microsoft";
  active: boolean;
}

export interface PublicSettings {
  hasCurseforgeKey: boolean;
  curseforgeKeyFromEnv: boolean;
  javaPathOverride?: string | null;
  defaultMemoryMb: number;
  msClientId?: string | null;
}

export interface JavaRuntimeInfo {
  path: string;
  version: string;
  majorVersion: number;
  source: string;
}

export interface InstalledMod {
  fileName: string;
  enabled: boolean;
  sizeBytes: number;
  name?: string | null;
  source?: ModSource | null;
  projectId?: string | null;
  versionId?: string | null;
}

export interface ModSearchResult {
  source: ModSource;
  id: string;
  slug: string;
  title: string;
  description: string;
  author: string;
  downloads: number;
  iconUrl?: string | null;
  webUrl: string;
}

export interface ModVersionSummary {
  source: ModSource;
  id: string;
  projectId: string;
  name: string;
  versionNumber: string;
  gameVersions: string[];
  loaders: string[];
  fileName: string;
  downloadUrl?: string | null;
  sha1?: string | null;
  webUrl?: string | null;
}

export interface ProgressEvent {
  taskId: string;
  stage: string;
  message: string;
  current: number;
  total: number;
}

export interface GameLogEvent {
  instanceId: string;
  line: string;
}

export interface GameExitEvent {
  instanceId: string;
  code: number | null;
}
