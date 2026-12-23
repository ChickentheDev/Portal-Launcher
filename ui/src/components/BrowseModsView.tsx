import { memo, useCallback, useEffect, useState } from "react";
import { api, formatDownloads } from "../api";
import type {
  Instance,
  ModLoader,
  ModSearchResult,
  ModSource,
  ModVersionSummary,
  PublicSettings,
} from "../types";
import { useDebouncedValue } from "../utils/perf";
import { DownloadIcon, SearchIcon } from "./Icons";

interface Props {
  instances: Instance[];
  settings: PublicSettings | null;
  initialInstanceId?: string | null;
}

interface ModRowProps {
  mod: ModSearchResult;
  expanded: boolean;
  versions: ModVersionSummary[];
  loadingVersions: boolean;
  installingId: string | null;
  canInstall: boolean;
  onToggleVersions: (mod: ModSearchResult) => void;
  onInstall: (mod: ModSearchResult, ver: ModVersionSummary) => void;
}

export const ModResultRow = memo(function ModResultRow({
  mod,
  expanded,
  versions,
  loadingVersions,
  installingId,
  canInstall,
  onToggleVersions,
  onInstall,
}: ModRowProps) {
  return (
    <div className="mod-row-card">
      <div className="mod-row-main">
        {mod.iconUrl ? (
          <img
            src={mod.iconUrl}
            alt=""
            width={56}
            height={56}
            loading="lazy"
            decoding="async"
            className="mod-icon"
          />
        ) : (
          <div className="mod-icon-fallback">
            {mod.title.slice(0, 1).toUpperCase()}
          </div>
        )}

        <div className="mod-row-body">
          <div className="mod-row-header">
            <span className="mod-row-title">{mod.title}</span>
            <span className="mod-row-author">by {mod.author}</span>
          </div>
          <p className="mod-row-desc">{mod.description}</p>
          <div className="mod-row-tags">
            <span className="badge badge-accent">{mod.source}</span>
            <span className="mod-stat">
              <DownloadIcon size={13} />
              {formatDownloads(mod.downloads)} downloads
            </span>
          </div>
        </div>

        <div className="mod-row-actions">
          <button
            type="button"
            className={expanded ? "btn btn-sm" : "btn btn-primary btn-sm"}
            onClick={() => onToggleVersions(mod)}
          >
            {expanded ? "Hide Versions" : "Install"}
          </button>
        </div>
      </div>

      {expanded && (
        <div className="version-drawer">
          {loadingVersions ? (
            <div className="muted" style={{ fontSize: 12 }}>
              Loading compatible versions...
            </div>
          ) : versions.length === 0 ? (
            <div className="muted" style={{ fontSize: 12 }}>
              No compatible versions found for the selected Minecraft version / loader.
            </div>
          ) : (
            versions.slice(0, 8).map((v) => (
              <div className="version-row" key={v.id}>
                <div style={{ minWidth: 0 }}>
                  <div style={{ fontSize: 13, fontWeight: 600 }}>
                    {v.name || v.versionNumber}
                  </div>
                  <div className="muted" style={{ fontSize: 11 }}>
                    {v.fileName}
                    {v.loaders.length > 0 ? ` · ${v.loaders.join(", ")}` : ""}
                  </div>
                </div>
                {v.downloadUrl === null && v.webUrl ? (
                  <span className="muted" style={{ fontSize: 11 }}>
                    Manual download: <code>{v.webUrl}</code>
                  </span>
                ) : (
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    disabled={!canInstall || installingId === v.id}
                    onClick={() => onInstall(mod, v)}
                  >
                    {installingId === v.id ? "Installing..." : "Install"}
                  </button>
                )}
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
});

const LOADERS: Array<{ value: "" | ModLoader; label: string }> = [
  { value: "", label: "Any loader" },
  { value: "fabric", label: "Fabric" },
  { value: "neoforge", label: "NeoForge" },
  { value: "quilt", label: "Quilt" },
  { value: "forge", label: "Forge" },
];

export default function BrowseModsView({
  instances,
  settings,
  initialInstanceId,
}: Props) {
  const [source, setSource] = useState<ModSource>("modrinth");
  const [query, setQuery] = useState("");
  const debouncedQuery = useDebouncedValue(query, 300);

  const [targetId, setTargetId] = useState<string>(
    initialInstanceId ?? instances[0]?.id ?? ""
  );
  const targetInstance = instances.find((i) => i.id === targetId) ?? null;

  const [mcVersion, setMcVersion] = useState<string>(
    targetInstance?.mcVersion ?? ""
  );
  const [loader, setLoader] = useState<"" | ModLoader>(
    targetInstance && targetInstance.loader !== "vanilla"
      ? targetInstance.loader
      : ""
  );

  const [results, setResults] = useState<ModSearchResult[]>([]);
  const [searching, setSearching] = useState(false);
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const [versions, setVersions] = useState<ModVersionSummary[]>([]);
  const [loadingVersions, setLoadingVersions] = useState(false);
  const [installingId, setInstallingId] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (targetInstance) {
      setMcVersion(targetInstance.mcVersion);
      setLoader(
        targetInstance.loader === "vanilla" ? "" : targetInstance.loader
      );
    }
  }, [targetInstance?.id]);

  useEffect(() => {
    let cancelled = false;
    setError(null);
    setSearching(true);
    setExpandedId(null);

    api
      .searchMods(
        source,
        debouncedQuery,
        mcVersion || undefined,
        loader || undefined
      )
      .then((res) => {
        if (!cancelled) setResults(res);
      })
      .catch((err) => {
        if (!cancelled) {
          setError(String(err));
          setResults([]);
        }
      })
      .finally(() => {
        if (!cancelled) setSearching(false);
      });

    return () => {
      cancelled = true;
    };
  }, [source, debouncedQuery, mcVersion, loader]);

  const handleToggleVersions = useCallback(
    async (mod: ModSearchResult) => {
      setError(null);
      if (expandedId === mod.id) {
        setExpandedId(null);
        return;
      }
      setExpandedId(mod.id);
      setVersions([]);
      setLoadingVersions(true);
      try {
        const list = await api.getModVersions(
          mod.source,
          mod.id,
          mcVersion || undefined,
          loader || undefined
        );
        setVersions(list);
      } catch (err) {
        setError(String(err));
      } finally {
        setLoadingVersions(false);
      }
    },
    [expandedId, mcVersion, loader]
  );

  const handleInstall = useCallback(
    async (mod: ModSearchResult, ver: ModVersionSummary) => {
      if (!targetInstance) {
        setError("Create or select an instance to install mods into.");
        return;
      }
      setError(null);
      setStatusMsg(null);
      setInstallingId(ver.id);
      try {
        const files = await api.installMod(
          targetInstance.id,
          mod.source,
          mod.id,
          ver.id,
          mod.title
        );
        setStatusMsg(
          `Installed ${files.join(", ")} into ${targetInstance.name}.`
        );
      } catch (err) {
        setError(String(err));
      } finally {
        setInstallingId(null);
      }
    },
    [targetInstance]
  );

  return (
    <div>
      {error && <div className="error-banner">{error}</div>}
      {statusMsg && <div className="notice">{statusMsg}</div>}

      <div className="toolbar-row">
        <div className="pill-group" role="tablist" aria-label="Mod source">
          <button
            type="button"
            className={`pill ${source === "modrinth" ? "active" : ""}`}
            onClick={() => setSource("modrinth")}
          >
            Modrinth
          </button>
          <button
            type="button"
            className={`pill ${source === "curseforge" ? "active" : ""}`}
            onClick={() => setSource("curseforge")}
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
            placeholder={`Search ${source === "modrinth" ? "Modrinth" : "CurseForge"} mods (e.g. sodium, lithium, iris)...`}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>

        <div className="row">
          <select
            className="select-pill"
            aria-label="Filter by loader"
            value={loader}
            onChange={(e) => setLoader(e.target.value as "" | ModLoader)}
          >
            {LOADERS.map((l) => (
              <option key={l.label} value={l.value}>
                {l.label}
              </option>
            ))}
          </select>

          <select
            className="select-pill"
            aria-label="Target instance"
            value={targetId}
            onChange={(e) => setTargetId(e.target.value)}
          >
            {instances.length === 0 ? (
              <option value="">No instances yet</option>
            ) : (
              instances.map((inst) => (
                <option key={inst.id} value={inst.id}>
                  Install to: {inst.name} ({inst.mcVersion})
                </option>
              ))
            )}
          </select>
        </div>
      </div>

      {source === "curseforge" && !settings?.hasCurseforgeKey && (
        <div className="notice">
          CurseForge requires an API key. Add yours in <strong>Settings</strong>{" "}
          or set the <code>CURSEFORGE_API_KEY</code> environment variable.
        </div>
      )}

      {searching ? (
        <div className="suspense-fallback">Searching {source}...</div>
      ) : results.length === 0 ? (
        <div className="empty-state">
          <h3>No mods found</h3>
          <p className="muted" style={{ margin: 0 }}>
            Try another search query, switch loader filter, or try the other mod source.
          </p>
        </div>
      ) : (
        <div className="mod-list">
          {results.map((mod) => (
            <ModResultRow
              key={`${mod.source}-${mod.id}`}
              mod={mod}
              expanded={expandedId === mod.id}
              versions={expandedId === mod.id ? versions : []}
              loadingVersions={expandedId === mod.id && loadingVersions}
              installingId={installingId}
              canInstall={Boolean(targetInstance)}
              onToggleVersions={handleToggleVersions}
              onInstall={handleInstall}
            />
          ))}
        </div>
      )}
    </div>
  );
}
