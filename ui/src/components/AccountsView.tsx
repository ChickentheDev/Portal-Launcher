import React, { memo, useCallback, useState } from "react";
import { api } from "../api";
import type { PublicAccount, PublicSettings } from "../types";
import { CheckIcon, PlusIcon, TrashIcon } from "./Icons";

interface Props {
  accounts: PublicAccount[];
  settings: PublicSettings | null;
  onChange: (accounts: PublicAccount[]) => void;
}

const AccountRow = memo(function AccountRow({
  account,
  onSetActive,
  onRemove,
}: {
  account: PublicAccount;
  onSetActive: (id: string) => void;
  onRemove: (id: string) => void;
}) {
  return (
    <div className="list-item">
      <div className="row" style={{ gap: 12, minWidth: 0 }}>
        <div
          className="account-avatar"
          style={{ width: 38, height: 38, fontSize: 15 }}
        >
          {account.username.slice(0, 1).toUpperCase()}
        </div>
        <div style={{ minWidth: 0 }}>
          <div className="row" style={{ gap: 8 }}>
            <span style={{ fontWeight: 700, fontSize: 15 }}>
              {account.username}
            </span>
            <span className="badge">{account.kind}</span>
            {account.active && (
              <span className="badge badge-accent">
                <CheckIcon size={11} />
                Active
              </span>
            )}
          </div>
          <div className="muted" style={{ fontSize: 12, marginTop: 2 }}>
            UUID: <code>{account.uuid}</code>
          </div>
        </div>
      </div>

      <div className="row">
        {!account.active && (
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => onSetActive(account.id)}
          >
            Set Active
          </button>
        )}
        <button
          type="button"
          className="btn btn-danger-ghost btn-sm"
          aria-label={`Remove ${account.username}`}
          onClick={() => onRemove(account.id)}
        >
          <TrashIcon size={14} />
        </button>
      </div>
    </div>
  );
});

export default function AccountsView({ accounts, settings, onChange }: Props) {
  const [username, setUsername] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function handleAddOffline(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    if (!username.trim()) return;
    setBusy(true);
    try {
      const updated = await api.addOfflineAccount(username.trim());
      onChange(updated);
      setUsername("");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  const handleSetActive = useCallback(
    async (id: string) => {
      setError(null);
      try {
        onChange(await api.setActiveAccount(id));
      } catch (err) {
        setError(String(err));
      }
    },
    [onChange]
  );

  const handleRemove = useCallback(
    async (id: string) => {
      setError(null);
      try {
        onChange(await api.removeAccount(id));
      } catch (err) {
        setError(String(err));
      }
    },
    [onChange]
  );

  return (
    <div style={{ maxWidth: 760 }}>
      {error && <div className="error-banner">{error}</div>}

      <div className="card" style={{ marginBottom: 16 }}>
        <h3>Microsoft Account</h3>
        {settings?.msClientId ? (
          <p className="text-secondary" style={{ margin: 0, fontSize: 13 }}>
            Azure Client ID configured (<code>{settings.msClientId}</code>).
            Device-code login is ready once Mojang approves your app ID.
          </p>
        ) : (
          <p className="text-secondary" style={{ margin: 0, fontSize: 13 }}>
            Microsoft sign-in requires a Mojang-approved Azure AD app client ID.
            Add it in <strong>Settings</strong> when approved, or use an offline
            profile below for singleplayer and local servers.
          </p>
        )}
      </div>

      <form
        className="card"
        style={{ marginBottom: 16 }}
        onSubmit={handleAddOffline}
      >
        <h3>Add Offline Profile</h3>
        <div className="row">
          <input
            type="text"
            placeholder="Minecraft username (3-16 chars, A-Z, 0-9, _)"
            value={username}
            onChange={(e) => setUsername(e.target.value)}
            style={{
              flex: 1,
              background: "var(--surface-raised)",
              border: "1px solid var(--border)",
              borderRadius: 10,
              color: "var(--text)",
              padding: "9px 12px",
              fontSize: 13,
            }}
          />
          <button
            type="submit"
            className="btn btn-primary"
            disabled={busy || !username.trim()}
          >
            <PlusIcon size={15} />
            Add Profile
          </button>
        </div>
      </form>

      <div className="card">
        <h3>Saved Profiles ({accounts.length})</h3>
        {accounts.length === 0 ? (
          <p className="muted" style={{ margin: 0 }}>
            No accounts configured yet. Add an offline profile above to launch
            Minecraft.
          </p>
        ) : (
          <div className="list">
            {accounts.map((acc) => (
              <AccountRow
                key={acc.id}
                account={acc}
                onSetActive={handleSetActive}
                onRemove={handleRemove}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
