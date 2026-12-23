import { useEffect, useState } from "react";
import { api } from "../api";
import type { JavaRuntimeInfo, PublicSettings } from "../types";
import {
  THEME_OPTIONS,
  loadThemePreference,
  setThemePreference,
  systemPrefersDark,
  type ThemePreference,
} from "../theme";

interface Props {
  settings: PublicSettings | null;
  onUpdated: (s: PublicSettings) => void;
}

export function SettingsView({ settings, onUpdated }: Props) {
  const [cfKeyInput, setCfKeyInput] = useState("");
  const [javaPath, setJavaPath] = useState(settings?.javaPathOverride ?? "");
  const [defaultMem, setDefaultMem] = useState(
    settings?.defaultMemoryMb ?? 2048
  );
  const [msClientId, setMsClientId] = useState(settings?.msClientId ?? "");
  const [javas, setJavas] = useState<JavaRuntimeInfo[]>([]);
  const [detecting, setDetecting] = useState(false);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [theme, setTheme] = useState<ThemePreference>(() => loadThemePreference());
  const [systemDark, setSystemDark] = useState(() => systemPrefersDark());

  useEffect(() => {
    if (typeof window.matchMedia !== "function") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => setSystemDark(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  function handleTheme(next: ThemePreference) {
    setThemePreference(next);
    setTheme(next);
  }

  const themeHint =
    theme === "system"
      ? `Following your system appearance (currently ${systemDark ? "Dark" : "White"}).`
      : theme === "light"
        ? "Always use the White theme."
        : "Always use the Dark theme.";

  useEffect(() => {
    if (settings) {
      setJavaPath(settings.javaPathOverride ?? "");
      setDefaultMem(settings.defaultMemoryMb);
      setMsClientId(settings.msClientId ?? "");
    }
  }, [settings]);

  async function handleSave(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setSavedMsg(null);
    try {
      const updated = await api.saveSettings({
        curseforgeApiKey: cfKeyInput.trim() || undefined,
        javaPathOverride: javaPath,
        defaultMemoryMb: defaultMem,
        msClientId,
      });
      onUpdated(updated);
      setCfKeyInput("");
      setSavedMsg("Settings saved (config file written with 0600 permissions).");
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleClearCfKey() {
    setError(null);
    setSavedMsg(null);
    try {
      const updated = await api.saveSettings({ clearCurseforgeKey: true });
      onUpdated(updated);
      setSavedMsg("Saved CurseForge API key cleared.");
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleDetectJava() {
    setDetecting(true);
    setError(null);
    try {
      setJavas(await api.detectJavas());
    } catch (err) {
      setError(String(err));
    } finally {
      setDetecting(false);
    }
  }

  return (
    <div style={{ maxWidth: 640 }}>
      <div className="header-row">
        <h1>Settings</h1>
      </div>

      {error && <div className="error-box">{error}</div>}
      {savedMsg && <div className="notice-box">{savedMsg}</div>}

      <div className="card" style={{ marginBottom: 16 }}>
        <div className="row space-between">
          <h3 id="appearance-heading">Appearance</h3>
          <div
            className="segmented"
            role="radiogroup"
            aria-labelledby="appearance-heading"
          >
            {THEME_OPTIONS.map((opt) => (
              <button
                key={opt.value}
                type="button"
                role="radio"
                aria-checked={theme === opt.value}
                className={`segmented-btn ${theme === opt.value ? "active" : ""}`}
                onClick={() => handleTheme(opt.value)}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>
        <p className="muted" style={{ margin: 0, fontSize: 13 }}>
          Choose Dark, White, or System. Changes apply immediately and are
          remembered between launches. {themeHint}
        </p>
      </div>

      <form onSubmit={handleSave}>
        <div className="card" style={{ marginBottom: 16 }}>
          <div className="row space-between">
            <h3>CurseForge API Key</h3>
            {settings?.hasCurseforgeKey ? (
              <span className="badge badge-accent">
                {settings.curseforgeKeyFromEnv
                  ? "Configured (ENV)"
                  : "Configured"}
              </span>
            ) : (
              <span className="badge badge-warn">Not Set</span>
            )}
          </div>
          <p className="muted" style={{ margin: 0, fontSize: 13 }}>
            CurseForge requires a free API key from{" "}
            <code>console.curseforge.com</code>. Keys are stored locally with{" "}
            <code>0600</code> permissions and never logged.
          </p>
          <div className="row">
            <input
              type="password"
              style={{ flex: 1 }}
              placeholder={
                settings?.hasCurseforgeKey
                  ? "Enter a new key to replace the saved one"
                  : "Paste your CurseForge API key"
              }
              value={cfKeyInput}
              onChange={(e) => setCfKeyInput(e.target.value)}
            />
            {settings?.hasCurseforgeKey && !settings.curseforgeKeyFromEnv && (
              <button
                type="button"
                className="btn btn-danger"
                onClick={handleClearCfKey}
              >
                Clear Key
              </button>
            )}
          </div>
        </div>

        <div className="card" style={{ marginBottom: 16 }}>
          <div className="row space-between">
            <h3>Java Runtime</h3>
            <button
              type="button"
              className="btn"
              onClick={handleDetectJava}
              disabled={detecting}
            >
              {detecting ? "Detecting..." : "Detect System Java"}
            </button>
          </div>
          <div className="field" style={{ marginBottom: 0 }}>
            <label>
              Global Java Path Override (leave blank to auto-download Mojang
              Java runtimes)
            </label>
            <input
              type="text"
              placeholder="/usr/lib/jvm/java-21-openjdk/bin/java"
              value={javaPath}
              onChange={(e) => setJavaPath(e.target.value)}
            />
          </div>

          {javas.length > 0 && (
            <div className="list" style={{ marginTop: 8 }}>
              {javas.map((j) => (
                <div className="list-item" key={j.path}>
                  <div>
                    <div style={{ fontWeight: 500 }}>
                      Java {j.majorVersion} ({j.version})
                    </div>
                    <div className="muted" style={{ fontSize: 12 }}>
                      {j.path} ({j.source})
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => setJavaPath(j.path)}
                  >
                    Use
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="card" style={{ marginBottom: 16 }}>
          <h3>Defaults &amp; Advanced</h3>
          <div className="field">
            <label>Default Instance Memory: {defaultMem} MB</label>
            <input
              type="range"
              min={1024}
              max={16384}
              step={512}
              value={defaultMem}
              onChange={(e) => setDefaultMem(Number(e.target.value))}
            />
          </div>
          <div className="field" style={{ marginBottom: 0 }}>
            <label>
              Microsoft Azure Client ID (optional; requires Mojang approval)
            </label>
            <input
              type="text"
              placeholder="Leave blank until Azure app is approved"
              value={msClientId}
              onChange={(e) => setMsClientId(e.target.value)}
            />
          </div>
        </div>

        <button type="submit" className="btn btn-primary">
          Save Settings
        </button>
      </form>
    </div>
  );
}
