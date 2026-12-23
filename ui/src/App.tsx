import {
  Suspense,
  lazy,
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { api } from "./api";
import {
  CompassIcon,
  HomeIcon,
  PlayIcon,
  PlusIcon,
  PortalLogoIcon,
  SearchIcon,
  SettingsIcon,
  StopIcon,
  UserIcon,
} from "./components/Icons";
import type {
  Instance,
  ModLoader,
  ProgressEvent,
  PublicAccount,
  PublicSettings,
} from "./types";
import {
  DEFAULT_LOG_CAPACITY,
  LogRingBuffer,
  createRafBatcher,
  createThrottledUpdater,
} from "./utils/perf";

const InstanceDetail = lazy(() => import("./components/InstanceDetail"));
const BrowseModsView = lazy(() => import("./components/BrowseModsView"));
const AccountsView = lazy(() => import("./components/AccountsView"));
const SettingsView = lazy(() => import("./components/SettingsView"));
const CreateInstanceModal = lazy(
  () => import("./components/CreateInstanceModal")
);

type Page = "instances" | "browse" | "accounts" | "settings";

const LOADER_FILTERS: Array<{ value: "all" | ModLoader; label: string }> = [
  { value: "all", label: "All" },
  { value: "fabric", label: "Fabric" },
  { value: "neoforge", label: "NeoForge" },
  { value: "quilt", label: "Quilt" },
  { value: "forge", label: "Forge" },
  { value: "vanilla", label: "Vanilla" },
];

const InstanceCard = memo(function InstanceCard({
  inst,
  isRunning,
  onSelect,
  onPlay,
  onKill,
}: {
  inst: Instance;
  isRunning: boolean;
  onSelect: (id: string) => void;
  onPlay: (id: string) => void;
  onKill: (id: string) => void;
}) {
  const initial = inst.loader.slice(0, 1).toUpperCase();
  return (
    <div
      className="instance-card"
      onClick={() => onSelect(inst.id)}
      role="button"
      tabIndex={0}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onSelect(inst.id);
        }
      }}
    >
      <div className="instance-card-top">
        <div className="loader-avatar">{initial}</div>
        <div className="instance-card-info">
          <div className="instance-card-title">{inst.name}</div>
          <div className="instance-card-badges">
            <span className="badge badge-accent">{inst.loader}</span>
            <span className="badge">MC {inst.mcVersion}</span>
            {isRunning && (
              <span className="badge badge-running">
                <span className="status-dot" />
                Running
              </span>
            )}
          </div>
        </div>
      </div>

      <div
        className="instance-card-footer"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="instance-meta-text">{inst.memoryMb} MB RAM</div>
        {isRunning ? (
          <button
            type="button"
            className="btn btn-danger btn-sm"
            onClick={() => onKill(inst.id)}
          >
            <StopIcon size={13} />
            Stop
          </button>
        ) : (
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={() => onPlay(inst.id)}
          >
            <PlayIcon size={13} />
            Play
          </button>
        )}
      </div>
    </div>
  );
});

export function App() {
  const [page, setPage] = useState<Page>("instances");
  const [instances, setInstances] = useState<Instance[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [runningIds, setRunningIds] = useState<Set<string>>(new Set());
  const [accounts, setAccounts] = useState<PublicAccount[]>([]);
  const [settings, setSettings] = useState<PublicSettings | null>(null);
  const [progress, setProgress] = useState<ProgressEvent | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [showCreate, setShowCreate] = useState(false);

  // Instances filter state
  const [instanceQuery, setInstanceQuery] = useState("");
  const [loaderFilter, setLoaderFilter] = useState<"all" | ModLoader>("all");

  // Bounded 5,000-line ring buffers per instance + version counter for cheap renders
  const logBuffersRef = useRef<Map<string, LogRingBuffer>>(new Map());
  const [logRevision, setLogRevision] = useState(0);

  const selectedInstance = useMemo(
    () => instances.find((i) => i.id === selectedId) ?? null,
    [instances, selectedId]
  );

  const activeAccount = useMemo(
    () => accounts.find((a) => a.active) ?? null,
    [accounts]
  );

  const filteredInstances = useMemo(() => {
    const q = instanceQuery.trim().toLowerCase();
    return instances.filter((inst) => {
      if (loaderFilter !== "all" && inst.loader !== loaderFilter) return false;
      if (!q) return true;
      return (
        inst.name.toLowerCase().includes(q) ||
        inst.mcVersion.toLowerCase().includes(q) ||
        inst.loader.toLowerCase().includes(q)
      );
    });
  }, [instances, instanceQuery, loaderFilter]);

  useEffect(() => {
    let alive = true;
    Promise.all([
      api.listInstances(),
      api.listAccounts(),
      api.getSettings(),
      api.listRunningInstances(),
    ])
      .then(([insts, accs, cfg, running]) => {
        if (!alive) return;
        setInstances(insts);
        setAccounts(accs);
        setSettings(cfg);
        setRunningIds(new Set(running));
      })
      .catch((e) => {
        if (alive) setError(String(e));
      });
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    let unlistenProgress: (() => void) | undefined;
    let unlistenLog: (() => void) | undefined;
    let unlistenExit: (() => void) | undefined;

    const progressThrottle = createThrottledUpdater<ProgressEvent | null>(
      (ev) => setProgress(ev),
      100
    );

    const logBatcher = createRafBatcher<{ instanceId: string; line: string }>(
      (batch) => {
        const map = logBuffersRef.current;
        for (let i = 0; i < batch.length; i++) {
          const { instanceId, line } = batch[i];
          let buf = map.get(instanceId);
          if (!buf) {
            buf = new LogRingBuffer(DEFAULT_LOG_CAPACITY);
            map.set(instanceId, buf);
          }
          buf.push(line);
        }
        setLogRevision((r) => r + 1);
      }
    );

    api
      .onProgress((ev) => {
        const finished = ev.total > 0 && ev.current >= ev.total;
        progressThrottle.push(ev, finished);
      })
      .then((u) => (unlistenProgress = u));

    api
      .onGameLog((ev) => {
        logBatcher.push(ev);
      })
      .then((u) => (unlistenLog = u));

    api
      .onGameExit((ev) => {
        setRunningIds((prev) => {
          const next = new Set(prev);
          next.delete(ev.instanceId);
          return next;
        });
        logBatcher.push({
          instanceId: ev.instanceId,
          line: `[Portal Launcher] Game exited with code ${ev.code ?? "signal"}`,
        });
      })
      .then((u) => (unlistenExit = u));

    return () => {
      progressThrottle.dispose();
      logBatcher.dispose();
      unlistenProgress?.();
      unlistenLog?.();
      unlistenExit?.();
    };
  }, []);

  const handlePlay = useCallback(async (instanceId: string) => {
    setError(null);
    try {
      setRunningIds((prev) => new Set(prev).add(instanceId));
      await api.launchInstance(instanceId);
      setProgress(null);
    } catch (e) {
      setRunningIds((prev) => {
        const next = new Set(prev);
        next.delete(instanceId);
        return next;
      });
      setError(String(e));
    }
  }, []);

  const handleKill = useCallback(async (instanceId: string) => {
    try {
      await api.killInstance(instanceId);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const selectedLogs = useMemo(() => {
    if (!selectedId) return [];
    const buf = logBuffersRef.current.get(selectedId);
    return buf ? buf.toArray() : [];
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedId, logRevision]);

  const handleClearLogs = useCallback(() => {
    if (!selectedId) return;
    logBuffersRef.current.get(selectedId)?.clear();
    setLogRevision((r) => r + 1);
  }, [selectedId]);

  const pct =
    progress && progress.total > 0
      ? Math.min(100, Math.round((progress.current / progress.total) * 100))
      : 0;

  return (
    <div className="app-shell">
      <aside className="icon-rail" aria-label="Primary navigation">
        <button
          type="button"
          className="rail-brand"
          title="Portal Launcher — Instances"
          aria-label="Portal Launcher Home"
          onClick={() => {
            setPage("instances");
            setSelectedId(null);
          }}
        >
          <PortalLogoIcon size={24} />
        </button>

        <nav className="rail-nav">
          <button
            type="button"
            className={`rail-btn ${page === "instances" ? "active" : ""}`}
            title="Instances"
            aria-label="Instances"
            onClick={() => {
              setPage("instances");
              setSelectedId(null);
            }}
          >
            <HomeIcon size={20} />
          </button>

          <button
            type="button"
            className={`rail-btn ${page === "browse" ? "active" : ""}`}
            title="Browse Mods"
            aria-label="Browse Mods"
            onClick={() => setPage("browse")}
          >
            <CompassIcon size={20} />
          </button>

          <button
            type="button"
            className={`rail-btn ${page === "accounts" ? "active" : ""}`}
            title="Accounts"
            aria-label="Accounts"
            onClick={() => setPage("accounts")}
          >
            <UserIcon size={20} />
          </button>

          <button
            type="button"
            className={`rail-btn ${page === "settings" ? "active" : ""}`}
            title="Settings"
            aria-label="Settings"
            onClick={() => setPage("settings")}
          >
            <SettingsIcon size={20} />
          </button>
        </nav>

        <div className="rail-spacer" />

        <button
          type="button"
          className="rail-create-btn"
          title="New Instance"
          aria-label="New Instance"
          onClick={() => setShowCreate(true)}
        >
          <PlusIcon size={20} />
        </button>
        <div className="rail-version">v0.1.2</div>
      </aside>

      <main className="main-area">
        <header className="topbar">
          <div className="topbar-left">
            {page === "instances" && selectedInstance ? (
              <h1 className="topbar-title">
                <button
                  type="button"
                  className="topbar-crumb-link"
                  onClick={() => setSelectedId(null)}
                >
                  Instances
                </button>
                <span className="topbar-crumb-sep"> / </span>
                <span>{selectedInstance.name}</span>
              </h1>
            ) : (
              <h1 className="topbar-title">
                {page === "instances" && "Instances"}
                {page === "browse" && "Browse Mods"}
                {page === "accounts" && "Accounts"}
                {page === "settings" && "Settings"}
              </h1>
            )}
          </div>

          <div className="topbar-right">
            <button
              type="button"
              className="account-pill"
              onClick={() => setPage("accounts")}
              title="Manage Accounts"
            >
              <span className="account-avatar">
                {activeAccount
                  ? activeAccount.username.slice(0, 1).toUpperCase()
                  : "?"}
              </span>
              <span>
                {activeAccount ? activeAccount.username : "No Account"}
              </span>
            </button>

            {page === "instances" && !selectedInstance && (
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => setShowCreate(true)}
              >
                <PlusIcon size={15} />
                New Instance
              </button>
            )}
          </div>
        </header>

        {progress && (
          <div className="progress-banner">
            <div className="progress-meta">
              <span>
                <strong>{progress.stage}</strong> · {progress.message}
              </span>
              <span>
                {progress.current}/{progress.total} ({pct}%)
              </span>
            </div>
            <div className="progress-bar">
              <div
                className="progress-bar-fill"
                style={{ width: `${pct}%` }}
              />
            </div>
          </div>
        )}

        <div className="content">
          <div className="content-inner">
            {error && <div className="error-banner">{error}</div>}

            {page === "instances" && !selectedInstance && (
              <div>
                <div className="toolbar-row">
                  <div className="search-box">
                    <span className="search-box-icon">
                      <SearchIcon size={15} />
                    </span>
                    <input
                      type="text"
                      placeholder="Filter instances by name, version, or loader..."
                      value={instanceQuery}
                      onChange={(e) => setInstanceQuery(e.target.value)}
                    />
                  </div>

                  <div className="pill-group" aria-label="Filter by loader">
                    {LOADER_FILTERS.map((f) => (
                      <button
                        key={f.value}
                        type="button"
                        className={`pill ${loaderFilter === f.value ? "active" : ""}`}
                        onClick={() => setLoaderFilter(f.value)}
                      >
                        {f.label}
                      </button>
                    ))}
                  </div>
                </div>

                {instances.length === 0 ? (
                  <div className="empty-state">
                    <h3>No instances yet</h3>
                    <p className="muted" style={{ margin: "0 0 16px" }}>
                      Create your first Minecraft instance with Fabric, Quilt,
                      NeoForge, Forge, or Vanilla.
                    </p>
                    <button
                      type="button"
                      className="btn btn-primary"
                      onClick={() => setShowCreate(true)}
                    >
                      <PlusIcon size={15} />
                      Create Instance
                    </button>
                  </div>
                ) : filteredInstances.length === 0 ? (
                  <div className="empty-state">
                    <h3>No matching instances</h3>
                    <p className="muted" style={{ margin: 0 }}>
                      Clear your search or loader filter to see all{" "}
                      {instances.length} instances.
                    </p>
                  </div>
                ) : (
                  <div className="instance-grid">
                    {filteredInstances.map((inst) => (
                      <InstanceCard
                        key={inst.id}
                        inst={inst}
                        isRunning={runningIds.has(inst.id)}
                        onSelect={setSelectedId}
                        onPlay={handlePlay}
                        onKill={handleKill}
                      />
                    ))}
                  </div>
                )}
              </div>
            )}

            <Suspense
              fallback={<div className="suspense-fallback">Loading view...</div>}
            >
              {page === "instances" && selectedInstance && (
                <InstanceDetail
                  instance={selectedInstance}
                  isRunning={runningIds.has(selectedInstance.id)}
                  logs={selectedLogs}
                  settings={settings}
                  onBack={() => setSelectedId(null)}
                  onPlay={() => handlePlay(selectedInstance.id)}
                  onKill={() => handleKill(selectedInstance.id)}
                  onClearLogs={handleClearLogs}
                  onUpdated={(updated) =>
                    setInstances((prev) =>
                      prev.map((i) => (i.id === updated.id ? updated : i))
                    )
                  }
                  onDeleted={() => {
                    setInstances((prev) =>
                      prev.filter((i) => i.id !== selectedInstance.id)
                    );
                    setSelectedId(null);
                  }}
                />
              )}

              {page === "browse" && (
                <BrowseModsView
                  instances={instances}
                  settings={settings}
                  initialInstanceId={selectedId}
                />
              )}

              {page === "accounts" && (
                <AccountsView
                  accounts={accounts}
                  settings={settings}
                  onChange={setAccounts}
                />
              )}

              {page === "settings" && (
                <SettingsView settings={settings} onUpdated={setSettings} />
              )}
            </Suspense>
          </div>
        </div>
      </main>

      {showCreate && (
        <Suspense fallback={null}>
          <CreateInstanceModal
            defaultMemoryMb={settings?.defaultMemoryMb ?? 2048}
            onClose={() => setShowCreate(false)}
            onCreated={(created) => {
              setInstances((prev) => [created, ...prev]);
              setShowCreate(false);
              setPage("instances");
              setSelectedId(created.id);
            }}
          />
        </Suspense>
      )}
    </div>
  );
}

export default App;
