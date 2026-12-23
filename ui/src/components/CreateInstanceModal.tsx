import { useEffect, useState } from "react";
import { api } from "../api";
import type {
  Instance,
  LoaderVersionInfo,
  ModLoader,
  VersionManifest,
} from "../types";

interface Props {
  defaultMemoryMb: number;
  onClose: () => void;
  onCreated: (inst: Instance) => void;
}

const LOADERS: ModLoader[] = ["vanilla", "fabric", "quilt", "neoforge", "forge"];

export function CreateInstanceModal({
  defaultMemoryMb,
  onClose,
  onCreated,
}: Props) {
  const [name, setName] = useState("");
  const [manifest, setManifest] = useState<VersionManifest | null>(null);
  const [showSnapshots, setShowSnapshots] = useState(false);
  const [mcVersion, setMcVersion] = useState("");
  const [loader, setLoader] = useState<ModLoader>("fabric");
  const [loaderVersions, setLoaderVersions] = useState<LoaderVersionInfo[]>([]);
  const [loaderVersion, setLoaderVersion] = useState("");
  const [memoryMb, setMemoryMb] = useState(defaultMemoryMb || 2048);
  const [loadingVersions, setLoadingVersions] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getVersionManifest()
      .then((m) => {
        setManifest(m);
        setMcVersion(m.latest.release);
      })
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    if (!mcVersion || loader === "vanilla") {
      setLoaderVersions([]);
      setLoaderVersion("");
      return;
    }
    let cancelled = false;
    setLoadingVersions(true);
    api
      .getLoaderVersions(loader, mcVersion)
      .then((list) => {
        if (cancelled) return;
        setLoaderVersions(list);
        const preferred = list.find((v) => v.stable) ?? list[0];
        setLoaderVersion(preferred?.version ?? "");
      })
      .catch((e) => {
        if (!cancelled) {
          setLoaderVersions([]);
          setLoaderVersion("");
          setError(String(e));
        }
      })
      .finally(() => {
        if (!cancelled) setLoadingVersions(false);
      });
    return () => {
      cancelled = true;
    };
  }, [loader, mcVersion]);

  const versions =
    manifest?.versions.filter((v) => showSnapshots || v.type === "release") ??
    [];

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    if (!name.trim()) {
      setError("Please enter an instance name.");
      return;
    }
    if (!mcVersion) {
      setError("Please select a Minecraft version.");
      return;
    }
    setSubmitting(true);
    try {
      const created = await api.createInstance({
        name: name.trim(),
        mcVersion,
        loader,
        loaderVersion: loader === "vanilla" ? null : loaderVersion || null,
        memoryMb,
      });
      onCreated(created);
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="modal-overlay" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="header-row" style={{ marginBottom: 14 }}>
          <h2>New Instance</h2>
          <button className="btn" onClick={onClose}>
            Close
          </button>
        </div>

        {error && <div className="error-box">{error}</div>}

        <form onSubmit={handleSubmit}>
          <div className="field">
            <label>Instance Name</label>
            <input
              type="text"
              placeholder="e.g. Survival 1.21.4"
              value={name}
              onChange={(e) => setName(e.target.value)}
              autoFocus
            />
          </div>

          <div className="field">
            <div className="row space-between">
              <label>Minecraft Version</label>
              <label style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <input
                  type="checkbox"
                  checked={showSnapshots}
                  onChange={(e) => setShowSnapshots(e.target.checked)}
                />
                Snapshots
              </label>
            </div>
            <select
              value={mcVersion}
              onChange={(e) => setMcVersion(e.target.value)}
              disabled={!manifest}
            >
              {!manifest && <option value="">Loading versions...</option>}
              {versions.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.id} {v.type !== "release" ? `(${v.type})` : ""}
                </option>
              ))}
            </select>
          </div>

          <div className="field">
            <label>Mod Loader</label>
            <select
              value={loader}
              onChange={(e) => setLoader(e.target.value as ModLoader)}
            >
              {LOADERS.map((l) => (
                <option key={l} value={l}>
                  {l.charAt(0).toUpperCase() + l.slice(1)}
                </option>
              ))}
            </select>
          </div>

          {loader !== "vanilla" && (
            <div className="field">
              <label>Loader Version</label>
              <select
                value={loaderVersion}
                onChange={(e) => setLoaderVersion(e.target.value)}
                disabled={loadingVersions || loaderVersions.length === 0}
              >
                {loadingVersions && <option value="">Loading...</option>}
                {!loadingVersions && loaderVersions.length === 0 && (
                  <option value="">No versions for {mcVersion}</option>
                )}
                {loaderVersions.map((lv) => (
                  <option key={lv.version} value={lv.version}>
                    {lv.version} {lv.stable ? "(stable)" : ""}
                  </option>
                ))}
              </select>
            </div>
          )}

          <div className="field">
            <label>Memory Allocation: {memoryMb} MB</label>
            <input
              type="range"
              min={1024}
              max={16384}
              step={512}
              value={memoryMb}
              onChange={(e) => setMemoryMb(Number(e.target.value))}
            />
          </div>

          <div className="row" style={{ justifyContent: "flex-end", marginTop: 18 }}>
            <button type="button" className="btn" onClick={onClose}>
              Cancel
            </button>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={submitting}
            >
              {submitting ? "Creating..." : "Create Instance"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
