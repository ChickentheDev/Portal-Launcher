import React, { useEffect, useState } from "react";
import { api } from "../api";
import {
  THEME_OPTIONS,
  loadThemePreference,
  setThemePreference,
  type ThemePreference,
} from "../theme";
import type { JavaRuntimeInfo, PublicSettings } from "../types";

interface Props {
  settings: PublicSettings | null;
  onUpdated: (settings: PublicSettings) => void;
}

export default function SettingsView({ settings, onUpdated }: Props) {
  const [themePref, setThemePref] = useState<ThemePreference>(() =>
    loadThemePreference()
  );
  const [cfKey, setCfKey] = useState("");
  const [javaPath, setJavaPath] = useState(settings?.javaPathOverride ?? "");
  const [defaultMem, setDefaultMem] = useState(
    settings?.defaultMemoryMb ?? 2048
  );
  const [msClientId, setMsClientId] = useState(settings?.msClientId ?? "");
  const [javas, setJavas] = useState<JavaRuntimeInfo[]>([]);
  const [detecting, setDetecting] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (settings) {
      setJavaPath(settings.javaPathOverride ?? "");
      setDefaultMem(settings.defaultMemoryMb);
      setMsClientId(settings.msClientId ?? "");
    }
  }, [settings]);

  function handleSelectTheme(next: ThemePreference) {
    setThemePref(next);
    setThemePreference(next);
  }

  async function handleSave(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setStatus(null);
    try {
      const updated = await api.saveSettings({
        curseforgeApiKey: cfKey.trim() || undefined,
        javaPathOverride: javaPath,
        defaultMemoryMb: defaultMem,
        msClientId,
      });
      onUpdated(updated);
      setCfKey("");
      setStatus("Settings saved.");
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleClearCfKey() {
    setError(null);
    setStatus(null);
    try {
      const updated = await api.saveSettings({ clearCurseforgeKey: true });
      onUpdated(updated);
      setStatus("CurseForge API key cleared from config.");
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleDetectJava() {
    setDetecting(true);
    try {
      setJavas(await api.detectJavas());
    } catch (err) {
      setError(String(err));
    } finally {
      setDetecting(false);
    }
  }

  return (
    <div style={{ maxWidth: 760 }}>
      {error && <div className="error-banner">{error}</div>}
      {status && <div className="notice">{status}</div>}

      <div className="card" style={{ marginBottom: 12 }}>
        <h3>Appearance</h3>
        <div className="row-between">
          <div>
            <div style={{ fontWeight: 600 }}>Theme</div>
            <div className="muted" style={{ fontSize: 12, marginTop: 2 }}>
              Choose Dark, White, or follow your system appearance automatically.
            </div>
          </div>
          <div className="segmented" role="radiogroup" aria-label="Theme">
            {THEME_OPTIONS.map((opt) => {
              const active = themePref === opt.value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  className={`segmented-btn ${active ? "active" : ""}`}
                  onClick={() => handleSelectTheme(opt.value)}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </div>
      </div>

      <form onSubmit={handleSave}>
        <div className="card" style={{ marginBottom: 12 }}>
          <h3>CurseForge API Key</h3>
          <p className="text-secondary" style={{ marginTop: 0, fontSize: 13 }}>
            Status:{" "}
            {settings?.hasCurseforgeKey ? (
              <span className="badge badge-accent">
                Configured
                {settings.curseforgeKeyFromEnv ? " (from env)" : " (in config)"}
              </span>
            ) : (
              <span className="badge">Not set</span>
            )}
          </p>
          <div className="field">
            <label>
              New API Key (optional; get one at console.curseforge.com)
            </label>
            <input
              type="password"
              placeholder="Paste CurseForge API key..."
              value={cfKey}
              onChange={(e) => setCfKey(e.target.value)}
            />
          </div>
          {settings?.hasCurseforgeKey && !settings.curseforgeKeyFromEnv && (
            <button
              type="button"
              className="btn btn-danger-ghost btn-sm"
              onClick={handleClearCfKey}
            >
              Clear Stored Key
            </button>
          )}
        </div>

        <div className="card" style={{ marginBottom: 12 }}>
          <div className="row-between" style={{ marginBottom: 12 }}>
            <h3 style={{ margin: 0 }}>Java Runtime</h3>
            <button
              type="button"
              className="btn btn-sm"
              onClick={handleDetectJava}
              disabled={detecting}
            >
              {detecting ? "Scanning..." : "Detect System Javas"}
            </button>
          </div>
          <div className="field">
            <label>
              Global Java Override (leave blank to auto-download Mojang runtime)
            </label>
            <input
              type="text"
              placeholder="Auto-detect / Mojang runtime"
              value={javaPath}
              onChange={(e) => setJavaPath(e.target.value)}
            />
          </div>

          {javas.length > 0 && (
            <div className="list" style={{ marginTop: 10 }}>
              {javas.map((j) => (
                <div className="list-item" key={j.path}>
                  <div>
                    <div style={{ fontWeight: 600 }}>
                      Java {j.majorVersion} ({j.version})
                    </div>
                    <div className="muted" style={{ fontSize: 12 }}>
                      {j.path} ({j.source})
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => setJavaPath(j.path)}
                  >
                    Use
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="card" style={{ marginBottom: 14 }}>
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

        <button type="submit" className="btn btn-primary btn-lg">
          Save Settings
        </button>
      </form>
    </div>
  );
}
