//! Locations of every file the application reads or writes.
//!
//! The original build resolved everything relative to the *current working directory*,
//! which broke whenever the app was launched from somewhere else (e.g. "run on boot",
//! where Windows starts the process in `System32`). Paths are now resolved against a
//! single root directory, discovered once at startup.
//!
//! The user's own files (settings, chat history, logs) live in a separate per-user folder,
//! `%APPDATA%\AfterDesk` on Windows, so the app works when installed somewhere that
//! needs administrator rights to write to. Versions up to 2.1 kept them in the install
//! folder; [`crate::migrate`] moves them over.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

/// Environment variable that overrides the root directory (handy for development).
pub const ROOT_ENV_VAR: &str = "AFTERDESK_ROOT";

/// Environment variable that overrides the user data folder (handy for development).
pub const DATA_ENV_VAR: &str = "AFTERDESK_DATA";

/// Set for a copy that is being tried out next to the installed one (development only): it
/// keeps API keys in memory instead of reading or writing the credential store, doesn't count
/// as the same running app, and takes the user to be there. Use it with [`ROOT_ENV_VAR`] and
/// [`DATA_ENV_VAR`]; the real per-user folder is never used.
pub const ISOLATED_ENV_VAR: &str = "AFTERDESK_ISOLATED";

pub fn is_isolated() -> bool {
    std::env::var_os(ISOLATED_ENV_VAR).is_some()
}

/// Name of the per-user data folder.
const APP_FOLDER: &str = "AfterDesk";
/// What it was called before. Its contents are copied over once and then left alone.
const OLD_APP_FOLDER: &str = "DDLCDesktop";

#[derive(Debug, Clone)]
pub struct AppPaths {
    /// The install folder: executables and assets.
    root: PathBuf,
    /// The user's settings, chat history and logs.
    user: PathBuf,
}

impl AppPaths {
    pub fn new(root: impl Into<PathBuf>, user: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            user: user.into(),
        }
    }

    /// Finds the installation root, in order of preference:
    /// 1. the `AFTERDESK_ROOT` environment variable,
    /// 2. the directory containing the executable, if it has an `assets` folder,
    /// 3. the current working directory.
    ///
    /// The user data folder is `AFTERDESK_DATA` if set, otherwise the platform's
    /// per-user folder, falling back to the root if there is none.
    pub fn discover() -> Self {
        let root = Self::discover_root();
        let user = std::env::var_os(DATA_ENV_VAR)
            .map(PathBuf::from)
            .or_else(|| if is_isolated() { None } else { default_user_dir() })
            .unwrap_or_else(|| root.clone());
        Self::new(root, user)
    }

    fn discover_root() -> PathBuf {
        if let Some(root) = std::env::var_os(ROOT_ENV_VAR) {
            return PathBuf::from(root);
        }

        if let Some(exe_dir) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            && exe_dir.join("assets").is_dir()
        {
            return exe_dir;
        }

        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder the old name used, if these are the user's real files (not a trial's).
    pub fn old_user_dir(&self) -> Option<PathBuf> {
        (default_user_dir().as_ref() == Some(&self.user))
            .then(|| self.user.with_file_name(OLD_APP_FOLDER))
    }

    /// Goes on using `user` for this run.
    pub fn use_user_dir(&mut self, user: PathBuf) {
        self.user = user;
    }

    /// The per-user folder holding settings, chat history and logs.
    pub fn user_dir(&self) -> &Path {
        &self.user
    }

    /// Where chess games are kept: next to the app, where they are easy to find, or with the
    /// user's own files if that can't be written to.
    pub fn games(&self) -> PathBuf {
        let [here, with_the_rest] = [&self.root, &self.user].map(|dir| dir.join("Chess games"));
        if std::fs::create_dir_all(&here).is_ok() {
            return here;
        }
        if let Err(e) = std::fs::create_dir_all(&with_the_rest) {
            log::warn!("Couldn't create {}: {e}", with_the_rest.display());
        }
        with_the_rest
    }

    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }

    pub fn images(&self) -> PathBuf {
        self.assets().join("images")
    }

    pub fn gui(&self) -> PathBuf {
        self.assets().join("gui")
    }

    /// DDLC's soundtrack.
    pub fn music(&self) -> PathBuf {
        self.assets().join("bgm")
    }

    /// DDLC's menu sound effects.
    pub fn ui_sounds(&self) -> PathBuf {
        self.gui().join("sfx")
    }

    /// Fonts extracted from the game's `fonts.rpa` by the installer.
    pub fn fonts(&self) -> PathBuf {
        self.gui().join("font")
    }

    pub fn config_file(&self) -> PathBuf {
        self.user.join("config.json")
    }

    pub fn manifest_file(&self) -> PathBuf {
        self.root.join("manifest.json")
    }

    pub fn log_file(&self) -> PathBuf {
        self.user.join("log.txt")
    }

    pub fn data_dir(&self) -> PathBuf {
        self.user.join("data")
    }

    pub fn history_file(&self) -> PathBuf {
        self.data_dir().join("chat_sessions.json")
    }

    pub fn memory_file(&self) -> PathBuf {
        self.data_dir().join("memories.json")
    }

    pub fn keepsakes_file(&self) -> PathBuf {
        self.data_dir().join("keepsakes.json")
    }

    /// The networks that tell how people play chess.
    pub fn chess(&self) -> PathBuf {
        self.assets().join("chess")
    }

    pub fn updater_exe(&self) -> PathBuf {
        if cfg!(windows) {
            self.root.join("Updater.exe")
        } else {
            self.root.join("Updater")
        }
    }

    /// Checks that the game assets have been installed, with friendly error messages.
    pub fn verify_assets(&self) -> Result<()> {
        if !self.assets().is_dir() {
            bail!("Assets directory './assets/' not found (you may have a corrupted installation)");
        }
        if !self.images().is_dir() {
            bail!(
                "Assets images directory './assets/images/' not found \
                 (did you read the installation instructions on the github?)"
            );
        }
        if !self.gui().is_dir() {
            bail!(
                "Assets GUI directory './assets/gui/' not found \
                 (did you read the installation instructions on the github?)"
            );
        }
        Ok(())
    }
}

/// `%APPDATA%\AfterDesk` on Windows; `$XDG_CONFIG_HOME/AfterDesk` (or
/// `~/.config/AfterDesk`) elsewhere.
fn default_user_dir() -> Option<PathBuf> {
    let non_empty = |var: &str| std::env::var_os(var).filter(|v| !v.is_empty());
    let base = if cfg!(windows) {
        non_empty("APPDATA").map(PathBuf::from)?
    } else {
        non_empty("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| non_empty("HOME").map(|home| PathBuf::from(home).join(".config")))?
    };
    Some(base.join(APP_FOLDER))
}
