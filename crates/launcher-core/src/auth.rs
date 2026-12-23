use crate::config::write_secret_file;
use crate::{http_client, LauncherError, Result};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    Offline,
    Microsoft,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub kind: AccountKind,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_at: Option<i64>,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Account")
            .field("id", &self.id)
            .field("username", &self.username)
            .field("uuid", &self.uuid)
            .field("kind", &self.kind)
            .field(
                "access_token",
                &self.access_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// Public-safe summary of an account (never exposes OAuth tokens to the frontend).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicAccount {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub kind: AccountKind,
    pub active: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountStore {
    pub accounts: Vec<Account>,
    pub active_id: Option<String>,
}

impl AccountStore {
    pub fn file_path(config_dir: &Path) -> PathBuf {
        config_dir.join("accounts.json")
    }

    pub fn load(config_dir: &Path) -> Result<Self> {
        let path = Self::file_path(config_dir);
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(&path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn save(&self, config_dir: &Path) -> Result<()> {
        let path = Self::file_path(config_dir);
        let serialized = serde_json::to_string_pretty(self)?;
        write_secret_file(&path, serialized.as_bytes())
    }

    pub fn add_offline(&mut self, username: &str) -> Result<Account> {
        let trimmed = username.trim();
        if trimmed.is_empty() || trimmed.len() > 16 {
            return Err(LauncherError::InvalidInput(
                "Offline username must be 1 to 16 characters".into(),
            ));
        }
        if !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(LauncherError::InvalidInput(
                "Offline username may only contain letters, digits, and underscores".into(),
            ));
        }
        let uuid = offline_uuid(trimmed);
        if let Some(existing) = self
            .accounts
            .iter()
            .find(|a| a.kind == AccountKind::Offline && a.username.eq_ignore_ascii_case(trimmed))
        {
            self.active_id = Some(existing.id.clone());
            return Ok(existing.clone());
        }
        let account = Account {
            id: uuid::Uuid::new_v4().to_string(),
            username: trimmed.to_string(),
            uuid,
            kind: AccountKind::Offline,
            access_token: None,
            refresh_token: None,
            expires_at: None,
        };
        self.active_id = Some(account.id.clone());
        self.accounts.push(account.clone());
        Ok(account)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.accounts.len();
        self.accounts.retain(|a| a.id != id);
        if self.active_id.as_deref() == Some(id) {
            self.active_id = self.accounts.first().map(|a| a.id.clone());
        }
        self.accounts.len() != before
    }

    pub fn set_active(&mut self, id: &str) -> Result<()> {
        if self.accounts.iter().any(|a| a.id == id) {
            self.active_id = Some(id.to_string());
            Ok(())
        } else {
            Err(LauncherError::NotFound(format!("Account {id} not found")))
        }
    }

    pub fn active_account(&self) -> Option<&Account> {
        if let Some(ref id) = self.active_id {
            if let Some(acc) = self.accounts.iter().find(|a| &a.id == id) {
                return Some(acc);
            }
        }
        self.accounts.first()
    }

    pub fn public_list(&self) -> Vec<PublicAccount> {
        let active = self.active_account().map(|a| a.id.as_str());
        self.accounts
            .iter()
            .map(|a| PublicAccount {
                id: a.id.clone(),
                username: a.username.clone(),
                uuid: a.uuid.clone(),
                kind: a.kind.clone(),
                active: Some(a.id.as_str()) == active,
            })
            .collect()
    }
}

/// Computes the deterministic Minecraft offline-mode UUID (RFC 4122 UUID v3 / MD5)
/// from `"OfflinePlayer:<username>"`.
pub fn offline_uuid(username: &str) -> String {
    let input = format!("OfflinePlayer:{username}");
    let mut hasher = Md5::new();
    hasher.update(input.as_bytes());
    let mut bytes: [u8; 16] = hasher.finalize().into();
    // Version 3 (MD5)
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    // RFC 4122 variant
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3],
        bytes[4], bytes[5],
        bytes[6], bytes[7],
        bytes[8], bytes[9],
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

// ---------------------------------------------------------------------------
// Microsoft Device-Code OAuth -> Xbox Live -> XSTS -> Minecraft Services
// Scaffolded behind an Azure AD client_id (empty by default).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeResponse {
    pub user_code: String,
    pub device_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MsDeviceCodeRaw {
    user_code: String,
    device_code: String,
    verification_uri: String,
    expires_in: u64,
    #[serde(default = "default_poll_interval")]
    interval: u64,
    message: Option<String>,
}

fn default_poll_interval() -> u64 {
    5
}

#[derive(Deserialize)]
struct MsTokenRaw {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
}

/// Starts the Microsoft OAuth2 device-code flow.
/// Returns `MicrosoftAuthNotConfigured` when `client_id` is empty.
pub async fn start_microsoft_device_code(client_id: Option<&str>) -> Result<DeviceCodeResponse> {
    let cid = client_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(LauncherError::MicrosoftAuthNotConfigured)?;

    let client = http_client()?;
    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .form(&[
            ("client_id", cid),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(LauncherError::Auth(format!(
            "Microsoft device code request failed with status {}",
            resp.status()
        )));
    }
    let raw: MsDeviceCodeRaw = resp.json().await?;
    Ok(DeviceCodeResponse {
        user_code: raw.user_code,
        device_code: raw.device_code,
        verification_uri: raw.verification_uri,
        expires_in: raw.expires_in,
        interval: raw.interval,
        message: raw.message,
    })
}

/// Completes Microsoft device-code authentication through Xbox Live -> XSTS -> Minecraft Services.
pub async fn complete_microsoft_device_code(
    client_id: Option<&str>,
    device_code: &str,
) -> Result<Account> {
    let cid = client_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(LauncherError::MicrosoftAuthNotConfigured)?;

    let client = http_client()?;
    let token_resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", cid),
            ("device_code", device_code),
        ])
        .send()
        .await?;

    if !token_resp.status().is_success() {
        return Err(LauncherError::Auth(format!(
            "Microsoft token exchange failed with status {}",
            token_resp.status()
        )));
    }
    let ms_token: MsTokenRaw = token_resp.json().await?;

    // Step 1: Xbox Live
    let xbl_body = serde_json::json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={}", ms_token.access_token)
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });
    let xbl_resp: serde_json::Value = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&xbl_body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let xbl_token = xbl_resp["Token"]
        .as_str()
        .ok_or_else(|| LauncherError::Auth("Missing Xbox Live token".into()))?;
    let user_hash = xbl_resp["DisplayClaims"]["xui"][0]["uhs"]
        .as_str()
        .ok_or_else(|| LauncherError::Auth("Missing Xbox Live user hash".into()))?;

    // Step 2: XSTS
    let xsts_body = serde_json::json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl_token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });
    let xsts_resp: serde_json::Value = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&xsts_body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let xsts_token = xsts_resp["Token"]
        .as_str()
        .ok_or_else(|| LauncherError::Auth("Missing XSTS token".into()))?;

    // Step 3: Minecraft Services login
    let mc_login_body = serde_json::json!({
        "identityToken": format!("XBL3.0 x={user_hash};{xsts_token}")
    });
    let mc_login_resp: serde_json::Value = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&mc_login_body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let mc_access_token = mc_login_resp["access_token"]
        .as_str()
        .ok_or_else(|| LauncherError::Auth("Missing Minecraft access token".into()))?
        .to_string();

    // Step 4: Minecraft profile
    let profile_resp: serde_json::Value = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_access_token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let raw_id = profile_resp["id"]
        .as_str()
        .ok_or_else(|| LauncherError::Auth("Missing Minecraft profile id".into()))?;
    let username = profile_resp["name"]
        .as_str()
        .ok_or_else(|| LauncherError::Auth("Missing Minecraft profile name".into()))?
        .to_string();

    let formatted_uuid = if raw_id.len() == 32 {
        format!(
            "{}-{}-{}-{}-{}",
            &raw_id[0..8],
            &raw_id[8..12],
            &raw_id[12..16],
            &raw_id[16..20],
            &raw_id[20..32]
        )
    } else {
        raw_id.to_string()
    };

    let expires_at = ms_token
        .expires_in
        .map(|s| chrono::Utc::now().timestamp() + s);

    Ok(Account {
        id: uuid::Uuid::new_v4().to_string(),
        username,
        uuid: formatted_uuid,
        kind: AccountKind::Microsoft,
        access_token: Some(mc_access_token),
        refresh_token: ms_token.refresh_token,
        expires_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_uuid_matches_minecraft_algorithm() {
        // Known Minecraft offline UUID for "Notch":
        // MD5("OfflinePlayer:Notch") with v3 + RFC4122 bits = b50ad385-829d-3141-a216-7e7d7539ba7f
        assert_eq!(
            offline_uuid("Notch"),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
        // Known Minecraft offline UUID for "Steve":
        // MD5("OfflinePlayer:Steve") with v3 + RFC4122 bits = 5627dd98-e6be-3c21-b8a8-e92344183641
        let steve = offline_uuid("Steve");
        assert_eq!(steve.len(), 36);
        assert_eq!(&steve[14..15], "3"); // UUID version 3
    }

    #[test]
    fn account_store_offline_crud_and_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = AccountStore::default();
        let acc = store.add_offline("PlayerOne").unwrap();
        assert_eq!(acc.username, "PlayerOne");
        assert_eq!(acc.kind, AccountKind::Offline);
        assert_eq!(store.active_account().unwrap().id, acc.id);
        store.save(dir.path()).unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let meta = std::fs::metadata(AccountStore::file_path(dir.path())).unwrap();
            assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        }

        let loaded = AccountStore::load(dir.path()).unwrap();
        assert_eq!(loaded.accounts.len(), 1);
        assert_eq!(loaded.accounts[0].username, "PlayerOne");
    }

    #[test]
    fn account_debug_redacts_tokens() {
        let acc = Account {
            id: "1".into(),
            username: "Test".into(),
            uuid: offline_uuid("Test"),
            kind: AccountKind::Microsoft,
            access_token: Some("secret-access-token".into()),
            refresh_token: Some("secret-refresh-token".into()),
            expires_at: None,
        };
        let dbg = format!("{:?}", acc);
        assert!(!dbg.contains("secret-access-token"));
        assert!(!dbg.contains("secret-refresh-token"));
    }

    #[tokio::test]
    async fn ms_device_code_fails_cleanly_without_client_id() {
        let err = start_microsoft_device_code(None).await.unwrap_err();
        assert!(matches!(err, LauncherError::MicrosoftAuthNotConfigured));
    }
}
