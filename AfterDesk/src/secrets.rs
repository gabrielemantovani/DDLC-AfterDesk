//! Where the API key is kept: the operating system's credential store (Windows Credential
//! Manager), rather than in plain text in `config.json`.

use anyhow::{Result, anyhow};

/// The credentials' names. On Windows the store names them `api_key.AfterDesk`,
/// `vision_key.AfterDesk` and so on; the uninstaller deletes them under those names.
const SERVICE: &str = "AfterDesk";
/// Keys saved before the rename are still found under this.
const OLD_SERVICE: &str = "DDLCDesktop";
pub const API_KEY: &str = "api_key";
// The stored name predates this constant: changing it would lose saved keys.
pub const GEMINI_KEY: &str = "vision_key";
pub const GROQ_KEY: &str = "groq_key";

/// Somewhere to keep one secret.
pub trait SecretStore {
    /// The secret, or `None` if none is stored.
    fn get(&self) -> Result<Option<String>>;
    fn set(&self, value: &str) -> Result<()>;
    /// Removes the secret. Not an error if there is none.
    fn delete(&self) -> Result<()>;
}

/// Where the credential called `name` is kept. An `isolated` copy of the app (see
/// [`crate::paths::is_isolated`]) forgets it when it closes, and never sees the real one.
pub fn store(name: &str, isolated: bool) -> Box<dyn SecretStore> {
    if isolated { Box::new(InMemory::default()) } else { Box::new(Keyring::new(name)) }
}

#[derive(Default)]
struct InMemory(std::sync::Mutex<Option<String>>);

impl InMemory {
    fn secret(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl SecretStore for InMemory {
    fn get(&self) -> Result<Option<String>> {
        Ok(self.secret().clone())
    }

    fn set(&self, value: &str) -> Result<()> {
        *self.secret() = Some(value.into());
        Ok(())
    }

    fn delete(&self) -> Result<()> {
        *self.secret() = None;
        Ok(())
    }
}

/// The OS credential store. Every call fails on platforms without one, which makes the
/// API key stay in `config.json` there.
pub struct Keyring {
    entry: Option<keyring_core::Entry>,
    old: Option<keyring_core::Entry>,
}

impl Keyring {
    /// The store for the credential called `name`.
    pub fn new(name: &str) -> Self {
        let old = Self::open(OLD_SERVICE, name).ok();
        let entry = match Self::open(SERVICE, name) {
            Ok(entry) => Some(entry),
            Err(e) => {
                log::warn!("Credential store unavailable: {e}");
                None
            }
        };
        Self { entry, old }
    }

    #[cfg(windows)]
    fn open(service: &str, name: &str) -> Result<keyring_core::Entry> {
        let store: std::sync::Arc<keyring_core::CredentialStore> =
            windows_native_keyring_store::Store::new()?;
        Ok(keyring_core::Entry::new_in_store(&store, service, name)?)
    }

    #[cfg(not(windows))]
    fn open(service: &str, name: &str) -> Result<keyring_core::Entry> {
        let _ = (service, name);
        Err(anyhow!("not supported on this platform"))
    }

    fn entry(&self) -> Result<&keyring_core::Entry> {
        self.entry
            .as_ref()
            .ok_or_else(|| anyhow!("no credential store"))
    }
}

impl SecretStore for Keyring {
    fn get(&self) -> Result<Option<String>> {
        match self.entry()?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring_core::Error::NoEntry) => {
                let Some(value) = self.old.as_ref().and_then(|old| old.get_password().ok()) else {
                    return Ok(None);
                };
                if let Err(e) = self.set(&value) {
                    log::warn!("Couldn't copy a saved key to its new name: {e}");
                }
                Ok(Some(value))
            }
            Err(e) => Err(e.into()),
        }
    }

    fn set(&self, value: &str) -> Result<()> {
        Ok(self.entry()?.set_password(value)?)
    }

    fn delete(&self) -> Result<()> {
        // The old one too, or a removed key would come back.
        if let Some(old) = &self.old {
            match old.delete_credential() {
                Ok(()) | Err(keyring_core::Error::NoEntry) => {}
                Err(e) => return Err(e.into()),
            }
        }
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key saved by 3.1 (credential `<name>.DDLCDesktop`) is found and copied. The name is
    /// made up, so no real key is read or touched.
    #[cfg(windows)]
    #[test]
    fn a_key_saved_under_the_old_name_is_carried_over() {
        let name = format!("upgrade_test_{}", std::process::id());
        let old = Keyring::open(OLD_SERVICE, &name).unwrap();
        old.set_password("made-up-key").unwrap();
        let store = Keyring::new(&name);
        let read = store.get();
        let copied = Keyring::open(SERVICE, &name).unwrap().get_password();
        store.delete().unwrap();
        assert_eq!(read.unwrap().as_deref(), Some("made-up-key"));
        assert_eq!(copied.unwrap(), "made-up-key");
        assert!(matches!(old.get_password(), Err(keyring_core::Error::NoEntry)));
    }

    #[test]
    fn an_isolated_copy_never_reaches_the_credential_store() {
        const NAME: &str = "isolation_test";
        let ours = store(NAME, true);
        assert_eq!(ours.get().unwrap(), None);
        ours.set("made up").unwrap();
        assert_eq!(ours.get().unwrap().as_deref(), Some("made up"));
        assert_eq!(store(NAME, true).get().unwrap(), None, "nor another copy");
        #[cfg(windows)]
        assert_eq!(Keyring::new(NAME).get().unwrap(), None);
        ours.delete().unwrap();
        assert_eq!(ours.get().unwrap(), None);
    }
}

/// In-memory stores for tests.
#[cfg(test)]
pub mod testing {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// Shares its contents between clones, so a test can look inside.
    #[derive(Clone, Default)]
    pub struct MemorySecrets(pub Arc<Mutex<Option<String>>>);

    impl SecretStore for MemorySecrets {
        fn get(&self) -> Result<Option<String>> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn set(&self, value: &str) -> Result<()> {
            *self.0.lock().unwrap() = Some(value.to_string());
            Ok(())
        }
        fn delete(&self) -> Result<()> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    /// A store that is never available.
    pub struct BrokenSecrets;

    impl SecretStore for BrokenSecrets {
        fn get(&self) -> Result<Option<String>> {
            Err(anyhow!("broken"))
        }
        fn set(&self, _: &str) -> Result<()> {
            Err(anyhow!("broken"))
        }
        fn delete(&self) -> Result<()> {
            Err(anyhow!("broken"))
        }
    }
}
