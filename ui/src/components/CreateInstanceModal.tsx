import React, { useEffect, useState } from "react";
import { api } from "../api";
import type {
  Instance,
  LoaderVersionInfo,
  ModLoader,
  VersionEntry,
} from "../types";

interface Props {
  defaultMemoryMb: number;
  onClose: () => void;
  onCreated: (instance: Instance) => void;
}

const LOADERS: ModLoader[] = [
  "fabric",
  "neoforge",
  "quilt",
  "forge",
  "vanilla",
];

export default function CreateInstanceModal({
  defaultMemoryMb,
  onClose,
  onCreated,
}: Props) {
  const [name, setName] = useState("");
  const [versions, setVersions] = useState<VersionEntry[]>([]);
  const [showSnapshots, setShowSnapshots] = useState(false);
  const [mcVersion, setMcVersion] = useState("");
  const [loader, setLoader] = useState<ModLoader>("fabric");
  const [loaderVersions, setLoaderVersions] = useState<LoaderVersionInfo[]>([]);
  const [loaderVersion, setLoaderVersion] = useState("");
  const [memoryMb, setMemoryMb] = useState(defaultMemoryMb || 2048);
  const [loadingManifest, setLoadingManifest] = useState(true);
  const [loadingLoaders, setLoadingLoaders] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .getVersionManifest()
      .then((manifest) => {
        if (cancelled) return;
        setVersions(manifest.versions);
        setMcVersion(
          manifest.latest.release || manifest.versions[0]?.id || ""
        );
      })
      .catch((e) => {
        if (!cancelled) setError(String(e));
      })
      .finally(() => {
        if (!cancelled) setLoadingManifest(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!mcVersion || loader === "vanilla") {
      setLoaderVersions([]);
      setLoaderVersion("");
      return;
    }
    let cancelled = false;
    setLoadingLoaders(true);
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
        if (!cancelled) setLoadingLoaders(false);
      });
    return () => {
      cancelled = true;
    };
  }, [loader, mcVersion]);

  const visibleVersions = showSnapshots
    ? versions
    : versions.filter((v) => v.type === "release");

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    const trimmed = name.trim() || `${loader} ${mcVersion}`;
    if (!mcVersion) {
      setError("Please select a Minecraft version.");
      return;
    }
    setSubmitting(true);
    try {
      const created = await api.createInstance({
        name: trimmed,
        mcVersion,
        loader,
        loaderVersion: loader === "vanilla" ? null : loaderVersion || null,
        memoryMb,
      });
      onCreated(created);
    } catch (err) {
      setError(String(err));
      setSubmitting(false);
    }
  }

  return (
    <div className="modal-overlay" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h3>Create Instance</h3>
        {error && <div className="error-banner">{error}</div>}
        <form onSubmit={handleSubmit}>
          <div className="field">
            <label>Instance Name</label>
            <input
              type="text"
              placeholder={`e.g. ${loader} ${mcVersion || "1.21.4"}`}
              value={name}
              onChange={(e) => setName(e.target.value)}
              autoFocus
            />
          </div>

          <div className="field">
            <label>Mod Loader</label>
            <div className="pill-group">
              {LOADERS.map((l) => (
                <button
                  key={l}
                  type="button"
                  className={`pill ${loader === l ? "active" : ""}`}
                  style={{ textTransform: "capitalize" }}
                  onClick={() => setLoader(l)}
                >
                  {l}
                </button>
              ))}
            </div>
          </div>

          <div className="field">
            <div className="row-between">
              <label style={{ margin: 0 }}>Minecraft Version</label>
              <label
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 6,
                  cursor: "pointer",
                  fontSize: 12,
                }}
              >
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
              disabled={loadingManifest}
            >
              {loadingManifest ? (
                <option>Loading versions...</option>
              ) : (
                visibleVersions.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.id} {v.type !== "release" ? `(${v.type})` : ""}
                  </option>
                ))
              )}
            </select>
          </div>

          {loader !== "vanilla" && (
            <div className="field">
              <label>Loader Version</label>
              <select
                value={loaderVersion}
                onChange={(e) => setLoaderVersion(e.target.value)}
                disabled={loadingLoaders || loaderVersions.length === 0}
              >
                {loadingLoaders ? (
                  <option>Loading {loader} versions...</option>
                ) : loaderVersions.length === 0 ? (
                  <option value="">No versions available for {mcVersion}</option>
                ) : (
                  loaderVersions.slice(0, 40).map((lv) => (
                    <option key={lv.version} value={lv.version}>
                      {lv.version} {lv.stable ? "(stable)" : ""}
                    </option>
                  ))
                )}
              </select>
            </div>
          )}

          <div className="field">
            <label>Allocated Memory: {memoryMb} MB</label>
            <input
              type="range"
              min={512}
              max={16384}
              step={256}
              value={memoryMb}
              onChange={(e) => setMemoryMb(Number(e.target.value))}
            />
          </div>

          <div
            className="row"
            style={{ justifyContent: "flex-end", marginTop: 18 }}
          >
            <button type="button" className="btn" onClick={onClose}>
              Cancel
            </button>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={submitting || loadingManifest}
            >
              {submitting ? "Creating..." : "Create Instance"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
