import { useState } from "react";
import { api } from "../api";
import type { PublicAccount, PublicSettings } from "../types";

interface Props {
  accounts: PublicAccount[];
  settings: PublicSettings | null;
  onChange: (accounts: PublicAccount[]) => void;
}

export function AccountsView({ accounts, settings, onChange }: Props) {
  const [username, setUsername] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const msConfigured = Boolean(settings?.msClientId);

  async function handleAddOffline(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    if (!username.trim()) return;
    setSubmitting(true);
    try {
      const updated = await api.addOfflineAccount(username.trim());
      onChange(updated);
      setUsername("");
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  }

  async function handleSetActive(id: string) {
    setError(null);
    try {
      onChange(await api.setActiveAccount(id));
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleRemove(id: string) {
    setError(null);
    try {
      onChange(await api.removeAccount(id));
    } catch (err) {
      setError(String(err));
    }
  }

  return (
    <div style={{ maxWidth: 680 }}>
      <div className="header-row">
        <h1>Accounts</h1>
      </div>

      {error && <div className="error-box">{error}</div>}

      <div className="card" style={{ marginBottom: 18 }}>
        <h3>Microsoft Account Sign-In</h3>
        <p className="muted" style={{ margin: 0, lineHeight: 1.5 }}>
          Microsoft sign-in requires an Azure AD application registration that
          has been approved by Mojang for the Minecraft Services API. Until an
          approved Client ID is configured in Settings, use offline profiles
          below.
        </p>
        <div>
          <button
            className="btn"
            disabled={!msConfigured}
            title={
              msConfigured
                ? "Start Microsoft device-code sign-in"
                : "Requires an Azure AD Client ID approved by Mojang"
            }
          >
            Sign in with Microsoft {msConfigured ? "" : "(Unavailable)"}
          </button>
        </div>
      </div>

      <div className="card" style={{ marginBottom: 18 }}>
        <h3>Add Offline Profile</h3>
        <form className="row" onSubmit={handleAddOffline}>
          <input
            type="text"
            style={{ flex: 1 }}
            placeholder="Minecraft username (1-16 chars, letters/digits/_)"
            value={username}
            onChange={(e) => setUsername(e.target.value)}
            maxLength={16}
          />
          <button
            type="submit"
            className="btn btn-primary"
            disabled={submitting}
          >
            Add Offline Profile
          </button>
        </form>
      </div>

      <h3 style={{ marginBottom: 10 }}>Saved Profiles</h3>
      {accounts.length === 0 ? (
        <div className="notice-box muted">
          No profiles yet. Add an offline profile above to launch the game.
        </div>
      ) : (
        <div className="list">
          {accounts.map((acc) => (
            <div className="list-item" key={acc.id}>
              <div>
                <div className="row">
                  <strong>{acc.username}</strong>
                  <span className="badge">{acc.kind}</span>
                  {acc.active && (
                    <span className="badge badge-accent">Active</span>
                  )}
                </div>
                <div className="muted" style={{ fontSize: 12, marginTop: 4 }}>
                  UUID: {acc.uuid}
                </div>
              </div>
              <div className="row">
                {!acc.active && (
                  <button
                    className="btn"
                    onClick={() => handleSetActive(acc.id)}
                  >
                    Set Active
                  </button>
                )}
                <button
                  className="btn btn-danger"
                  onClick={() => handleRemove(acc.id)}
                >
                  Remove
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
