import { useEffect, useState } from "react";
import { api, progressPercent } from "./api";
import { AccountsView } from "./components/AccountsView";
import { CreateInstanceModal } from "./components/CreateInstanceModal";
import { InstanceDetail } from "./components/InstanceDetail";
import { SettingsView } from "./components/SettingsView";
import type {
  Instance,
  ProgressEvent,
  PublicAccount,
  PublicSettings,
} from "./types";

type Page = "instances" | "accounts" | "settings";

export default function App() {
  const [page, setPage] = useState<Page>("instances");
  const [instances, setInstances] = useState<Instance[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [runningIds, setRunningIds] = useState<Set<string>>(new Set());
  const [logsByInstance, setLogsByInstance] = useState<
    Record<string, string[]>
  >({});
  const [accounts, setAccounts] = useState<PublicAccount[]>([]);
  const [settings, setSettings] = useState<PublicSettings | null>(null);
  const [progress, setProgress] = useState<ProgressEvent | null>(null);
  const [showCreate, setShowCreate] = useState(false);
  const [globalError, setGlobalError] = useState<string | null>(null);

  useEffect(() => {
    Promise.all([
      api.listInstances(),
      api.listAccounts(),
      api.getSettings(),
      api.listRunningInstances(),
    ])
      .then(([insts, accs, cfg, running]) => {
        setInstances(insts);
        setAccounts(accs);
        setSettings(cfg);
        setRunningIds(new Set(running));
      })
      .catch((e) => setGlobalError(String(e)));

    const unlisteners: Array<() => void> = [];
    api
      .onProgress((ev) => {
        setProgress(ev);
        if (ev.total > 0 && ev.current >= ev.total) {
          setTimeout(() => {
            setProgress((cur) => (cur?.taskId === ev.taskId ? null : cur));
          }, 1800);
        }
      })
      .then((u) => unlisteners.push(u));

    api
      .onGameLog((ev) => {
        setLogsByInstance((prev) => {
          const existing = prev[ev.instanceId] ?? [];
          const next =
            existing.length > 2000
              ? [...existing.slice(-1500), ev.line]
              : [...existing, ev.line];
          return { ...prev, [ev.instanceId]: next };
        });
      })
      .then((u) => unlisteners.push(u));

    api
      .onGameExit((ev) => {
        setRunningIds((prev) => {
          const next = new Set(prev);
          next.delete(ev.instanceId);
          return next;
        });
        setLogsByInstance((prev) => ({
          ...prev,
          [ev.instanceId]: [
            ...(prev[ev.instanceId] ?? []),
            `[Portal Launcher] Game process exited (code: ${ev.code ?? "terminated"})`,
          ],
        }));
      })
      .then((u) => unlisteners.push(u));

    return () => {
      for (const u of unlisteners) u();
    };
  }, []);

  const selectedInstance =
    instances.find((i) => i.id === selectedId) ?? null;
  const activeAccount = accounts.find((a) => a.active) ?? accounts[0] ?? null;

  async function handlePlay(instanceId: string) {
    setGlobalError(null);
    setLogsByInstance((prev) => ({
      ...prev,
      [instanceId]: [
        ...(prev[instanceId] ?? []),
        "[Portal Launcher] Preparing launch...",
      ],
    }));
    try {
      await api.launchInstance(instanceId);
      setRunningIds((prev) => new Set(prev).add(instanceId));
    } catch (err) {
      setGlobalError(String(err));
    }
  }

  async function handleKill(instanceId: string) {
    setGlobalError(null);
    try {
      await api.killInstance(instanceId);
    } catch (err) {
      setGlobalError(String(err));
    }
  }

  return (
    <div className="layout">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-dot" />
          Portal Launcher
        </div>

        <button
          className={`nav-btn ${page === "instances" ? "active" : ""}`}
          onClick={() => {
            setPage("instances");
            setSelectedId(null);
          }}
        >
          Instances
        </button>
        <button
          className={`nav-btn ${page === "accounts" ? "active" : ""}`}
          onClick={() => setPage("accounts")}
        >
          Accounts
        </button>
        <button
          className={`nav-btn ${page === "settings" ? "active" : ""}`}
          onClick={() => setPage("settings")}
        >
          Settings
        </button>

        <div className="sidebar-footer">
          <div>
            Account:{" "}
            <strong style={{ color: "var(--text)" }}>
              {activeAccount ? activeAccount.username : "None"}
            </strong>
          </div>
          <div style={{ marginTop: 4 }}>v0.1.0 ALPHA</div>
        </div>
      </aside>

      <main className="main">
        {progress && (
          <div className="progress-banner">
            <div className="progress-meta">
              <span>
                [{progress.stage}] {progress.message}
              </span>
              <span>
                {progress.current}/{progress.total} (
                {progressPercent(progress.current, progress.total)}%)
              </span>
            </div>
            <div className="progress-track">
              <div
                className="progress-fill"
                style={{
                  width: `${progressPercent(progress.current, progress.total)}%`,
                }}
              />
            </div>
          </div>
        )}

        <div className="content">
          {globalError && (
            <div className="error-box">
              {globalError}
              <button
                className="btn"
                style={{ marginLeft: 12, padding: "2px 8px" }}
                onClick={() => setGlobalError(null)}
              >
                Dismiss
              </button>
            </div>
          )}

          {page === "instances" && !selectedInstance && (
            <div>
              <div className="header-row">
                <h1>Instances</h1>
                <button
                  className="btn btn-primary"
                  onClick={() => setShowCreate(true)}
                >
                  + New Instance
                </button>
              </div>

              {instances.length === 0 ? (
                <div className="notice-box muted">
                  No instances yet. Click <strong>+ New Instance</strong> to
                  create a Vanilla, Fabric, Quilt, NeoForge, or Forge profile.
                </div>
              ) : (
                <div className="card-grid">
                  {instances.map((inst) => {
                    const running = runningIds.has(inst.id);
                    return (
                      <div
                        className="card card-clickable"
                        key={inst.id}
                        onClick={() => setSelectedId(inst.id)}
                      >
                        <div className="row space-between">
                          <strong>{inst.name}</strong>
                          <span className="badge badge-accent">
                            {inst.loader}
                          </span>
                        </div>
                        <div className="muted" style={{ fontSize: 12 }}>
                          Minecraft {inst.mcVersion} · {inst.memoryMb} MB
                        </div>
                        <div
                          className="row"
                          style={{ marginTop: 6 }}
                          onClick={(e) => e.stopPropagation()}
                        >
                          {running ? (
                            <button
                              className="btn btn-danger"
                              onClick={() => handleKill(inst.id)}
                            >
                              Kill
                            </button>
                          ) : (
                            <button
                              className="btn btn-primary"
                              onClick={() => handlePlay(inst.id)}
                            >
                              ▶ Play
                            </button>
                          )}
                          <button
                            className="btn"
                            onClick={() => setSelectedId(inst.id)}
                          >
                            Manage
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}

          {page === "instances" && selectedInstance && (
            <InstanceDetail
              instance={selectedInstance}
              isRunning={runningIds.has(selectedInstance.id)}
              logs={logsByInstance[selectedInstance.id] ?? []}
              settings={settings}
              onBack={() => setSelectedId(null)}
              onPlay={() => handlePlay(selectedInstance.id)}
              onKill={() => handleKill(selectedInstance.id)}
              onClearLogs={() =>
                setLogsByInstance((prev) => ({
                  ...prev,
                  [selectedInstance.id]: [],
                }))
              }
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
        </div>
      </main>

      {showCreate && (
        <CreateInstanceModal
          defaultMemoryMb={settings?.defaultMemoryMb ?? 2048}
          onClose={() => setShowCreate(false)}
          onCreated={(created) => {
            setInstances((prev) => [created, ...prev]);
            setShowCreate(false);
            setSelectedId(created.id);
          }}
        />
      )}
    </div>
  );
}
