import { useEffect, useState } from "react";
import { api, formatBytes, formatDownloads } from "../api";
import type {
  InstalledMod,
  Instance,
  ModSearchResult,
  ModSource,
  ModVersionSummary,
  PublicSettings,
} from "../types";

interface Props {
  instance: Instance;
  isRunning: boolean;
  logs: string[];
  settings: PublicSettings | null;
  onBack: () => void;
  onPlay: () => void;
  onKill: () => void;
  onClearLogs: () => void;
  onUpdated: (inst: Instance) => void;
  onDeleted: () => void;
}

type Tab = "mods" | "logs" | "settings";

export function InstanceDetail({
  instance,
  isRunning,
  logs,
  settings,
  onBack,
  onPlay,
  onKill,
  onClearLogs,
  onUpdated,
  onDeleted,
}: Props) {
  const [tab, setTab] = useState<Tab>("mods");
  const [installedMods, setInstalledMods] = useState<InstalledMod[]>([]);
  const [modSource, setModSource] = useState<ModSource>("modrinth");
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<ModSearchResult[]>([]);
  const [searching, setSearching] = useState(false);
  const [expandedProjectId, setExpandedProjectId] = useState<string | null>(
    null
  );
  const [projectVersions, setProjectVersions] = useState<ModVersionSummary[]>(
    []
  );
  const [installingId, setInstallingId] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Settings tab state
  const [editName, setEditName] = useState(instance.name);
  const [editMemory, setEditMemory] = useState(instance.memoryMb);
  const [editJava, setEditJava] = useState(instance.javaPath ?? "");
  const [editJvmArgs, setEditJvmArgs] = useState(instance.jvmArgs.join(" "));

  useEffect(() => {
    setEditName(instance.name);
    setEditMemory(instance.memoryMb);
    setEditJava(instance.javaPath ?? "");
    setEditJvmArgs(instance.jvmArgs.join(" "));
    refreshInstalledMods();
  }, [instance.id]);

  async function refreshInstalledMods() {
    try {
      const list = await api.listInstalledMods(instance.id);
      setInstalledMods(list);
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleToggleMod(mod: InstalledMod) {
    setError(null);
    try {
      const updated = await api.toggleMod(
        instance.id,
        mod.fileName,
        !mod.enabled
      );
      setInstalledMods(updated);
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleRemoveMod(mod: InstalledMod) {
    setError(null);
    try {
      const updated = await api.removeMod(instance.id, mod.fileName);
      setInstalledMods(updated);
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleSearch(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setStatusMsg(null);
    setSearching(true);
    setExpandedProjectId(null);
    try {
      const results = await api.searchMods(
        modSource,
        searchQuery,
        instance.mcVersion,
        instance.loader === "vanilla" ? undefined : instance.loader
      );
      setSearchResults(results);
    } catch (err) {
      setError(String(err));
      setSearchResults([]);
    } finally {
      setSearching(false);
    }
  }

  async function handleLoadVersions(mod: ModSearchResult) {
    setError(null);
    if (expandedProjectId === mod.id) {
      setExpandedProjectId(null);
      return;
    }
    setExpandedProjectId(mod.id);
    setProjectVersions([]);
    try {
      const versions = await api.getModVersions(
        mod.source,
        mod.id,
        instance.mcVersion,
        instance.loader === "vanilla" ? undefined : instance.loader
      );
      setProjectVersions(versions);
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleInstallVersion(
    mod: ModSearchResult,
    ver: ModVersionSummary
  ) {
    setError(null);
    setStatusMsg(null);
    setInstallingId(ver.id);
    try {
      const files = await api.installMod(
        instance.id,
        mod.source,
        mod.id,
        ver.id,
        mod.title
      );
      setStatusMsg(`Installed ${files.join(", ")}`);
      await refreshInstalledMods();
    } catch (err) {
      setError(String(err));
    } finally {
      setInstallingId(null);
    }
  }

  async function handleSaveSettings(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setStatusMsg(null);
    try {
      const updated = await api.updateInstance({
        id: instance.id,
        name: editName.trim(),
        memoryMb: editMemory,
        javaPath: editJava.trim() || null,
        jvmArgs: editJvmArgs
          .split(/\s+/)
          .map((s) => s.trim())
          .filter(Boolean),
      });
      onUpdated(updated);
      setStatusMsg("Instance settings saved.");
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleDelete() {
    setError(null);
    try {
      await api.deleteInstance(instance.id);
      onDeleted();
    } catch (err) {
      setError(String(err));
    }
  }

  const cfDisabled =
    modSource === "curseforge" && !(settings?.hasCurseforgeKey ?? false);

  return (
    <div>
      <div className="header-row">
        <div className="row">
          <button className="btn" onClick={onBack}>
            ← Back
          </button>
          <div>
            <h1>{instance.name}</h1>
            <div className="row" style={{ marginTop: 4 }}>
              <span className="badge badge-accent">{instance.loader}</span>
              <span className="badge">{instance.mcVersion}</span>
              {instance.loaderVersion && (
                <span className="muted" style={{ fontSize: 12 }}>
                  loader {instance.loaderVersion}
                </span>
              )}
              <span className="muted" style={{ fontSize: 12 }}>
                {instance.memoryMb} MB RAM
              </span>
            </div>
          </div>
        </div>

        <div className="row">
          {isRunning ? (
            <button className="btn btn-danger" onClick={onKill}>
              Kill Process
            </button>
          ) : (
            <button className="btn btn-primary" onClick={onPlay}>
              ▶ Play
            </button>
          )}
        </div>
      </div>

      <div className="tabs">
        <button
          className={`tab ${tab === "mods" ? "active" : ""}`}
          onClick={() => setTab("mods")}
        >
          Mods ({installedMods.length})
        </button>
        <button
          className={`tab ${tab === "logs" ? "active" : ""}`}
          onClick={() => setTab("logs")}
        >
          Logs ({logs.length})
        </button>
        <button
          className={`tab ${tab === "settings" ? "active" : ""}`}
          onClick={() => setTab("settings")}
        >
          Settings
        </button>
      </div>

      {error && <div className="error-box">{error}</div>}
      {statusMsg && <div className="notice-box">{statusMsg}</div>}

      {tab === "mods" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 22 }}>
          <section>
            <h3 style={{ marginBottom: 10 }}>Installed Mods</h3>
            {installedMods.length === 0 ? (
              <div className="notice-box muted">
                No mods installed in this instance yet. Search Modrinth or
                CurseForge below to install mods.
              </div>
            ) : (
              <div className="list">
                {installedMods.map((mod) => (
                  <div className="list-item" key={mod.fileName}>
                    <div>
                      <div style={{ fontWeight: 600 }}>
                        {mod.name ?? mod.fileName}
                      </div>
                      <div className="muted" style={{ fontSize: 12 }}>
                        {mod.fileName} · {formatBytes(mod.sizeBytes)}
                        {mod.source ? ` · ${mod.source}` : ""}
                      </div>
                    </div>
                    <div className="row">
                      <button
                        className="btn"
                        onClick={() => handleToggleMod(mod)}
                      >
                        {mod.enabled ? "Disable" : "Enable"}
                      </button>
                      <button
                        className="btn btn-danger"
                        onClick={() => handleRemoveMod(mod)}
                      >
                        Remove
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>

          <section>
            <div className="row space-between" style={{ marginBottom: 10 }}>
              <h3>Browse Mods</h3>
              <div className="row">
                <button
                  className={`btn ${modSource === "modrinth" ? "btn-primary" : ""}`}
                  onClick={() => {
                    setModSource("modrinth");
                    setSearchResults([]);
                  }}
                >
                  Modrinth
                </button>
                <button
                  className={`btn ${modSource === "curseforge" ? "btn-primary" : ""}`}
                  onClick={() => {
                    setModSource("curseforge");
                    setSearchResults([]);
                  }}
                >
                  CurseForge
                </button>
              </div>
            </div>

            {cfDisabled && (
              <div className="notice-box">
                CurseForge browsing is disabled because no CurseForge API key is
                configured. Add your key on the <strong>Settings</strong> page
                (or set the <code>CURSEFORGE_API_KEY</code> environment
                variable).
              </div>
            )}

            <form className="row" onSubmit={handleSearch} style={{ marginBottom: 14 }}>
              <input
                type="text"
                style={{ flex: 1 }}
                placeholder={`Search ${modSource} mods for ${instance.mcVersion} (${instance.loader})...`}
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                disabled={cfDisabled}
              />
              <button
                type="submit"
                className="btn btn-primary"
                disabled={searching || cfDisabled}
              >
                {searching ? "Searching..." : "Search"}
              </button>
            </form>

            <div className="list">
              {searchResults.map((mod) => (
                <div
                  className="card"
                  key={`${mod.source}-${mod.id}`}
                  style={{ gap: 8 }}
                >
                  <div className="row space-between">
                    <div>
                      <div style={{ fontWeight: 600, fontSize: 15 }}>
                        {mod.title}
                      </div>
                      <div className="muted" style={{ fontSize: 12 }}>
                        by {mod.author || "unknown"} ·{" "}
                        {formatDownloads(mod.downloads)} downloads
                      </div>
                    </div>
                    <button
                      className="btn"
                      onClick={() => handleLoadVersions(mod)}
                    >
                      {expandedProjectId === mod.id ? "Hide Versions" : "Versions"}
                    </button>
                  </div>
                  <div className="muted" style={{ fontSize: 13 }}>
                    {mod.description}
                  </div>

                  {expandedProjectId === mod.id && (
                    <div className="list" style={{ marginTop: 6 }}>
                      {projectVersions.length === 0 ? (
                        <div className="muted" style={{ fontSize: 12 }}>
                          No compatible versions found for {instance.mcVersion} (
                          {instance.loader}).
                        </div>
                      ) : (
                        projectVersions.slice(0, 8).map((ver) => (
                          <div className="list-item" key={ver.id}>
                            <div>
                              <div style={{ fontWeight: 500 }}>{ver.name}</div>
                              <div className="muted" style={{ fontSize: 12 }}>
                                {ver.fileName}
                              </div>
                            </div>
                            {ver.downloadUrl ? (
                              <button
                                className="btn btn-primary"
                                disabled={installingId === ver.id}
                                onClick={() => handleInstallVersion(mod, ver)}
                              >
                                {installingId === ver.id
                                  ? "Installing..."
                                  : "Install"}
                              </button>
                            ) : (
                              <div className="muted" style={{ fontSize: 12 }}>
                                Author disallows third-party download{" "}
                                {ver.webUrl && (
                                  <a
                                    href={ver.webUrl}
                                    target="_blank"
                                    rel="noreferrer"
                                    style={{ color: "var(--accent)" }}
                                  >
                                    (Open on CurseForge)
                                  </a>
                                )}
                              </div>
                            )}
                          </div>
                        ))
                      )}
                    </div>
                  )}
                </div>
              ))}
            </div>
          </section>
        </div>
      )}

      {tab === "logs" && (
        <div>
          <div className="row space-between" style={{ marginBottom: 10 }}>
            <span className="muted">
              Live stdout / stderr from the Minecraft JVM process
            </span>
            <button className="btn" onClick={onClearLogs}>
              Clear Logs
            </button>
          </div>
          <div className="log-box">
            {logs.length === 0
              ? "No logs yet. Click Play to launch this instance."
              : logs.join("\n")}
          </div>
        </div>
      )}

      {tab === "settings" && (
        <form onSubmit={handleSaveSettings} style={{ maxWidth: 520 }}>
          <div className="field">
            <label>Instance Name</label>
            <input
              type="text"
              value={editName}
              onChange={(e) => setEditName(e.target.value)}
            />
          </div>
          <div className="field">
            <label>Memory (MB): {editMemory}</label>
            <input
              type="range"
              min={1024}
              max={16384}
              step={512}
              value={editMemory}
              onChange={(e) => setEditMemory(Number(e.target.value))}
            />
          </div>
          <div className="field">
            <label>Per-instance Java Path Override (optional)</label>
            <input
              type="text"
              placeholder="Leave blank to use global/automatic Java"
              value={editJava}
              onChange={(e) => setEditJava(e.target.value)}
            />
          </div>
          <div className="field">
            <label>Extra JVM Arguments (space-separated)</label>
            <input
              type="text"
              placeholder="-XX:+UseG1GC"
              value={editJvmArgs}
              onChange={(e) => setEditJvmArgs(e.target.value)}
            />
          </div>
          <div className="row space-between" style={{ marginTop: 18 }}>
            <button
              type="button"
              className="btn btn-danger"
              onClick={handleDelete}
            >
              Delete Instance
            </button>
            <button type="submit" className="btn btn-primary">
              Save Changes
            </button>
          </div>
        </form>
      )}
    </div>
  );
}
