use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{Error, GsaAccount};

fn account_bytes(path: &std::path::Path, data: Vec<u8>, writing: bool) -> std::io::Result<Vec<u8>> {
    if path.extension().is_none_or(|x| x != "dpapi") {
        return Ok(data);
    }
    if writing {
        crate::secrets::encode(&data)
    } else {
        crate::secrets::decode(&data)
    }
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
pub struct AccountStore {
    selected_account: Option<String>,      // Email
    accounts: HashMap<String, GsaAccount>, // Email -> GsaAccount
    // Keep previous settings intact when an account is updated.
    #[serde(default)]
    refreshes: HashMap<String, serde_json::Value>,
    #[serde(default)]
    locale: Option<String>, // None = system locale
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl AccountStore {
    pub async fn load(path: &Option<PathBuf>) -> Result<Self, Error> {
        let Some(path) = path else {
            return Ok(Self::default());
        };
        let mut store = match tokio::fs::read(path).await {
            Ok(data) => serde_json::from_slice(&account_bytes(path, data, false)?)?,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(err) => return Err(err.into()),
        };
        store.path = Some(path.clone());
        Ok(store)
    }

    pub async fn save(&self) -> Result<(), Error> {
        if let Some(path) = &self.path {
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }

            tokio::fs::write(
                path,
                account_bytes(path, serde_json::to_vec_pretty(self)?, true)?,
            )
            .await?;
        }
        Ok(())
    }

    pub fn accounts(&self) -> &HashMap<String, GsaAccount> {
        &self.accounts
    }

    pub fn get_account(&self, email: &str) -> Option<&GsaAccount> {
        self.accounts.get(email)
    }

    pub async fn accounts_add(&mut self, account: GsaAccount) -> Result<(), Error> {
        let email = account.email().clone();
        self.accounts.insert(email.clone(), account);
        self.selected_account = Some(email);
        self.save().await
    }

    pub async fn accounts_remove(&mut self, email: &str) -> Result<(), Error> {
        self.accounts.remove(email);
        if self.selected_account.as_deref() == Some(email) {
            self.selected_account = None;
        }
        self.save().await
    }

    pub async fn account_select(&mut self, email: &str) -> Result<(), Error> {
        if !self.accounts.contains_key(email) {
            return Err(Error::Parse);
        }
        self.selected_account = Some(email.to_owned());
        self.save().await
    }

    pub fn selected_account(&self) -> Option<&GsaAccount> {
        self.accounts.get(self.selected_account.as_ref()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unreadable_store_is_not_treated_as_an_empty_account_list() {
        let dir = tempfile::tempdir().unwrap();
        let path = Some(dir.path().to_path_buf());
        assert!(matches!(AccountStore::load(&path).await, Err(Error::Io(_))));
    }

    #[tokio::test]
    async fn account_change_preserves_saved_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("accounts.json");
        let previous = serde_json::json!({
            "selected_account": null,
            "accounts": {},
            "locale": "it",
            "refreshes": {"device": {
                "udid": "device", "name": "Phone", "account": "test@example.invalid",
                "is_mac": false, "apps": [{
                    "path": "app.ipa", "scheduled_refresh": "2025-01-02T03:04:05Z"
                }]
            }}
        });
        std::fs::write(&file, previous.to_string()).unwrap();
        let mut store = AccountStore::load(&Some(file.clone())).await.unwrap();
        store
            .accounts_add(GsaAccount::new(
                "test@example.invalid".into(),
                "Test".into(),
                "123".into(),
                "token".into(),
                "TEAM123456".into(),
            ))
            .await
            .unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(saved["selected_account"], "test@example.invalid");
        let account = &saved["accounts"]["test@example.invalid"];
        assert!(account.get("remote_mac").is_none());
        assert!(account.get("serial_provisioning").is_none());
        let legacy = AccountStore::load(&Some(file)).await.unwrap();
        let selected = legacy.selected_account().unwrap();
        assert!(!selected.remote_mac());
        assert!(!selected.serial_provisioning());
        assert_eq!(saved["locale"], previous["locale"]);
        assert_eq!(saved["refreshes"], previous["refreshes"]);
    }

    #[tokio::test]
    async fn unknown_account_does_not_change_selection() {
        let mut store = AccountStore::default();
        for email in ["first@example.invalid", "second@example.invalid"] {
            store
                .accounts_add(GsaAccount::new(
                    email.into(),
                    "Test".into(),
                    "123".into(),
                    "token".into(),
                    "TEAM".into(),
                ))
                .await
                .unwrap();
        }
        store.account_select("first@example.invalid").await.unwrap();
        assert!(matches!(
            store.account_select("missing@example.invalid").await,
            Err(Error::Parse)
        ));
        assert_eq!(
            store.selected_account().unwrap().email(),
            "first@example.invalid"
        );
    }

    #[tokio::test]
    async fn selected_account_survives_protected_save_and_reload() {
        let dir = tempfile::tempdir().unwrap();
        let path = Some(dir.path().join("accounts.dpapi"));
        let mut store = AccountStore::load(&path).await.unwrap();
        let local = GsaAccount::new(
            "local@example.invalid".into(),
            "Local".into(),
            "456".into(),
            "local-session-token".into(),
            "TEAM654321".into(),
        );
        store
            .accounts_add(local.with_serial_provisioning(true))
            .await
            .unwrap();
        let account = GsaAccount::new(
            "test@example.invalid".into(),
            "Test".into(),
            "123".into(),
            "test-session-token".into(),
            "TEAM123456".into(),
        );
        store
            .accounts_add(account.with_remote_mac(true))
            .await
            .unwrap();
        #[cfg(windows)]
        {
            let bytes = std::fs::read(path.as_ref().unwrap()).unwrap();
            let token = b"test-session-token";
            assert!(!bytes.windows(token.len()).any(|part| part == token));
        }
        let loaded = AccountStore::load(&path).await.unwrap();
        let local = loaded.get_account("local@example.invalid").unwrap();
        assert!(local.serial_provisioning());
        assert!(!local.remote_mac());
        let selected = loaded.selected_account().unwrap();
        assert_eq!(selected.email(), "test@example.invalid");
        assert_eq!(selected.team_id(), "TEAM123456");
        assert!(selected.remote_mac());
        assert!(!selected.serial_provisioning());
        assert_eq!(selected.xcode_gs_token(), "test-session-token");
    }
}
