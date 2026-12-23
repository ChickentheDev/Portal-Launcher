import React, { memo, useCallback, useEffect, useRef, useState } from "react";
import { api, formatBytes } from "../api";
import type {
  InstalledMod,
  Instance,
  ModSearchResult,
  ModSource,
  ModVersionSummary,
  PublicSettings,
} from "../types";
import { useDebouncedValue } from "../utils/perf";
import { ModResultRow } from "./BrowseModsView";
import {
  ArrowLeftIcon,
  PackageIcon,
  PlayIcon,
  SearchIcon,
  SlidersIcon,
  StopIcon,
  TerminalIcon,
  TrashIcon,
} from "./Icons";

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

type Tab = "content" | "logs" | "settings";

const InstalledModRow = memo(function InstalledModRow({
  mod,
  onToggle,
  onRemove,
}: {
  mod: InstalledMod;
  onToggle: (m: InstalledMod) => void;
  onRemove: (m: InstalledMod) => void;
}) {
  return (
    <div className={`installed-row ${mod.enabled ? "" : "disabled"}`}>
      <div style={{ minWidth: 0 }}>
        <div style={{ fontWeight: 600, fontSize: 14 }}>
          {mod.name ?? mod.fileName}
        </div>
        <div className="muted" style={{ fontSize: 12, marginTop: 2 }}>
          {mod.fileName} · {formatBytes(mod.sizeBytes)}
          {mod.source ? ` · ${mod.source}` : ""}
        </div>
      </div>

      <div className="row">
        <button
          type="button"
          role="switch"
          aria-checked={mod.enabled}
          aria-label={`${mod.enabled ? "Disable" : "Enable"} ${mod.name ?? mod.fileName}`}
          className={`switch ${mod.enabled ? "on" : ""}`}
          onClick={() => onToggle(mod)}
        >
          <span className="switch-knob" />
        </button>
        <button
          type="button"
          className="btn btn-danger-ghost btn-sm"
          aria-label={`Remove ${mod.name ?? mod.fileName}`}
          onClick={() => onRemove(mod)}
        >
          <TrashIcon size={14} />
        </button>
      </div>
    </div>
  );
});

export default function InstanceDetail({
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
  const [tab, setTab] = useState<Tab>("content");
  const [installedMods, setInstalledMods] = useState<InstalledMod[]>([]);
  const [showFindMods, setShowFindMods] = useState(false);
  const [modSource, setModSource] = useState<ModSource>("modrinth");
  const [searchQuery, setSearchQuery] = useState("");
  const debouncedQuery = useDebouncedValue(searchQuery, 300);
  const [searchResults, setSearchResults] = useState<ModSearchResult[]>([]);
  const [searching, setSearching] = useState(false);
  const [expandedProjectId, setExpandedProjectId] = useState<string | null>(null);
  const [projectVersions, setProjectVersions] = useState<ModVersionSummary[]>([]);
  const [loadingVersions, setLoadingVersions] = useState(false);
  const [installingId, setInstallingId] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Settings tab state
  const [editName, setEditName] = useState(instance.name);
  const [editMemory, setEditMemory] = useState(instance.memoryMb);
  const [editJava, setEditJava] = useState(instance.javaPath ?? "");
  const [editJvmArgs, setEditJvmArgs] = useState(instance.jvmArgs.join(" "));

  const logBoxRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setEditName(instance.name);
    setEditMemory(instance.memoryMb);
    setEditJava(instance.javaPath ?? "");
    setEditJvmArgs(instance.jvmArgs.join(" "));
    refreshInstalledMods();
  }, [instance.id]);

  useEffect(() => {
    if (tab === "logs" && logBoxRef.current) {
      logBoxRef.current.scrollTop = logBoxRef.current.scrollHeight;
    }
  }, [tab, logs.length]);

  useEffect(() => {
    if (!showFindMods) return;
    let cancelled = false;
    setError(null);
    setSearching(true);
    setExpandedProjectId(null);

    api
      .searchMods(
        modSource,
        debouncedQuery,
        instance.mcVersion,
        instance.loader === "vanilla" ? undefined : instance.loader
      )
      .then((res) => {
        if (!cancelled) setSearchResults(res);
      })
      .catch((err) => {
        if (!cancelled) {
          setError(String(err));
          setSearchResults([]);
        }
      })
      .finally(() => {
        if (!cancelled) setSearching(false);
      });

    return () => {
      cancelled = true;
    };
  }, [showFindMods, modSource, debouncedQuery, instance.mcVersion, instance.loader]);

  async function refreshInstalledMods() {
    try {
      const list = await api.listInstalledMods(instance.id);
      setInstalledMods(list);
    } catch (e) {
      setError(String(e));
    }
  }

  const handleToggleMod = useCallback(
    async (mod: InstalledMod) => {
      setError(null);
      try {
        const updated = await api.toggleMod(instance.id, mod.fileName, !mod.enabled);
        setInstalledMods(updated);
      } catch (e) {
        setError(String(e));
      }
    },
    [instance.id]
  );

  const handleRemoveMod = useCallback(
    async (mod: InstalledMod) => {
      setError(null);
      try {
        const updated = await api.removeMod(instance.id, mod.fileName);
        setInstalledMods(updated);
      } catch (e) {
        setError(String(e));
      }
    },
    [instance.id]
  );

  const handleLoadVersions = useCallback(
    async (mod: ModSearchResult) => {
      setError(null);
      if (expandedProjectId === mod.id) {
        setExpandedProjectId(null);
        return;
      }
      setExpandedProjectId(mod.id);
      setProjectVersions([]);
      setLoadingVersions(true);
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
      } finally {
        setLoadingVersions(false);
      }
    },
    [expandedProjectId, instance.mcVersion, instance.loader]
  );

  const handleInstallVersion = useCallback(
    async (mod: ModSearchResult, ver: ModVersionSummary) => {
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
        setStatusMsg(`Installed: ${files.join(", ")}`);
        await refreshInstalledMods();
      } catch (err) {
        setError(String(err));
      } finally {
        setInstallingId(null);
      }
    },
    [instance.id]
  );

  async function handleSaveSettings(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setStatusMsg(null);
    try {
      const updated = await api.updateInstance({
        id: instance.id,
        name: editName.trim() || instance.name,
        memoryMb: editMemory,
        javaPath: editJava.trim() ? editJava.trim() : null,
        jvmArgs: editJvmArgs.trim()
          ? editJvmArgs.trim().split(/\s+/)
          : [],
      });
      onUpdated(updated);
      setStatusMsg("Instance settings saved.");
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleDelete() {
    if (!window.confirm(`Delete instance "${instance.name}" and its files?`)) {
      return;
    }
    try {
      await api.deleteInstance(instance.id);
      onDeleted();
    } catch (err) {
      setError(String(err));
    }
  }

  const loaderInitial = instance.loader.slice(0, 1).toUpperCase();

  return (
    <div>
      {error && <div className="error-banner">{error}</div>}
      {statusMsg && <div className="notice">{statusMsg}</div>}

      <div className="detail-header-card">
        <div className="detail-header-left">
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={onBack}
            aria-label="Back to Instances"
          >
            <ArrowLeftIcon size={16} />
          </button>

          <div className="loader-avatar lg">{loaderInitial}</div>

          <div style={{ minWidth: 0 }}>
            <h2 className="detail-title">{instance.name}</h2>
            <div className="instance-card-badges" style={{ marginTop: 6 }}>
              <span className="badge badge-accent">{instance.loader}</span>
              <span className="badge">MC {instance.mcVersion}</span>
              {instance.loaderVersion && (
                <span className="badge">{instance.loaderVersion}</span>
              )}
              <span className="badge">{instance.memoryMb} MB RAM</span>
              {isRunning && (
                <span className="badge badge-running">
                  <span className="status-dot" />
                  Running
                </span>
              )}
            </div>
          </div>
        </div>

        <div className="row">
          {isRunning ? (
            <button
              type="button"
              className="btn btn-danger btn-lg"
              onClick={onKill}
            >
              <StopIcon size={15} />
              Stop
            </button>
          ) : (
            <button
              type="button"
              className="btn btn-primary btn-lg"
              onClick={onPlay}
            >
              <PlayIcon size={15} />
              Play
            </button>
          )}
        </div>
      </div>

      <div className="detail-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={tab === "content"}
          className={`tab-pill ${tab === "content" ? "active" : ""}`}
          onClick={() => setTab("content")}
        >
          <PackageIcon size={15} />
          Content ({installedMods.length})
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "logs"}
          className={`tab-pill ${tab === "logs" ? "active" : ""}`}
          onClick={() => setTab("logs")}
        >
          <TerminalIcon size={15} />
          Logs ({logs.length})
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "settings"}
          className={`tab-pill ${tab === "settings" ? "active" : ""}`}
          onClick={() => setTab("settings")}
        >
          <SlidersIcon size={15} />
          Settings
        </button>
      </div>

      {tab === "content" && (
        <div>
          <div className="row-between" style={{ marginBottom: 14 }}>
            <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>
              Installed Mods ({installedMods.length})
            </h3>
            <button
              type="button"
              className={showFindMods ? "btn btn-sm" : "btn btn-primary btn-sm"}
              onClick={() => setShowFindMods((v) => !v)}
            >
              {showFindMods ? "Close Mod Browser" : "+ Add Content"}
            </button>
          </div>

          {showFindMods && (
            <div className="card" style={{ marginBottom: 18 }}>
              <div className="toolbar-row" style={{ marginBottom: 12 }}>
                <div className="pill-group">
                  <button
                    type="button"
                    className={`pill ${modSource === "modrinth" ? "active" : ""}`}
                    onClick={() => setModSource("modrinth")}
                  >
                    Modrinth
                  </button>
                  <button
                    type="button"
                    className={`pill ${modSource === "curseforge" ? "active" : ""}`}
                    onClick={() => setModSource("curseforge")}
                  >
                    CurseForge
                  </button>
                </div>

                <div className="search-box">
                  <span className="search-box-icon">
                    <SearchIcon size={15} />
                  </span>
                  <input
                    type="text"
                    placeholder={`Search ${modSource} for MC ${instance.mcVersion}...`}
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                  />
                </div>
              </div>

              {modSource === "curseforge" && !settings?.hasCurseforgeKey && (
                <div className="notice">
                  Add a CurseForge API key in <strong>Settings</strong> or set{" "}
                  <code>CURSEFORGE_API_KEY</code>.
                </div>
              )}

              {searching ? (
                <div className="muted" style={{ fontSize: 13 }}>
                  Searching...
                </div>
              ) : searchResults.length === 0 ? (
                <div className="muted" style={{ fontSize: 13 }}>
                  No matching mods found.
                </div>
              ) : (
                <div className="mod-list">
                  {searchResults.map((mod) => (
                    <ModResultRow
                      key={`${mod.source}-${mod.id}`}
                      mod={mod}
                      expanded={expandedProjectId === mod.id}
                      versions={expandedProjectId === mod.id ? projectVersions : []}
                      loadingVersions={
                        expandedProjectId === mod.id && loadingVersions
                      }
                      installingId={installingId}
                      canInstall
                      onToggleVersions={handleLoadVersions}
                      onInstall={handleInstallVersion}
                    />
                  ))}
                </div>
              )}
            </div>
          )}

          {installedMods.length === 0 ? (
            <div className="empty-state">
              <h3>No mods installed yet</h3>
              <p className="muted" style={{ margin: "0 0 14px" }}>
                Click &ldquo;+ Add Content&rdquo; above or visit the Browse tab to install mods.
              </p>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => setShowFindMods(true)}
              >
                + Add Content
              </button>
            </div>
          ) : (
            <div className="mod-list">
              {installedMods.map((mod) => (
                <InstalledModRow
                  key={mod.fileName}
                  mod={mod}
                  onToggle={handleToggleMod}
                  onRemove={handleRemoveMod}
                />
              ))}
            </div>
          )}
        </div>
      )}

      {tab === "logs" && (
        <div className="card">
          <div className="row-between" style={{ marginBottom: 12 }}>
            <div>
              <h3 style={{ margin: 0 }}>Game Output</h3>
              <div className="muted" style={{ fontSize: 12, marginTop: 2 }}>
                Showing last {logs.length} lines (ring buffer capped at 5,000)
              </div>
            </div>
            <button type="button" className="btn btn-sm" onClick={onClearLogs}>
              Clear Logs
            </button>
          </div>
          <div className="log-box" ref={logBoxRef}>
            {logs.length === 0
              ? "No game output yet. Click Play to launch this instance."
              : logs.join("\n")}
          </div>
        </div>
      )}

      {tab === "settings" && (
        <form className="card" onSubmit={handleSaveSettings}>
          <h3>Instance Settings</h3>
          <div className="field">
            <label>Instance Name</label>
            <input
              type="text"
              value={editName}
              onChange={(e) => setEditName(e.target.value)}
            />
          </div>
          <div className="field">
            <label>Allocated Memory: {editMemory} MB</label>
            <input
              type="range"
              min={512}
              max={16384}
              step={256}
              value={editMemory}
              onChange={(e) => setEditMemory(Number(e.target.value))}
            />
          </div>
          <div className="field">
            <label>Java Path Override (leave blank to auto-detect)</label>
            <input
              type="text"
              placeholder="/usr/lib/jvm/java-21/bin/java"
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
          <div className="row-between" style={{ marginTop: 18 }}>
            <button type="submit" className="btn btn-primary">
              Save Changes
            </button>
            <button
              type="button"
              className="btn btn-danger-ghost"
              onClick={handleDelete}
            >
              <TrashIcon size={14} />
              Delete Instance
            </button>
          </div>
        </form>
      )}
    </div>
  );
}
