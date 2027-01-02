//! The outfit browser and the system check. Neither writes or deletes anything on disk.

use std::path::PathBuf;

use super::menu::SettingsPage;
use super::{Controller, Menu};
use crate::ai::{CheckOutcome, Endpoint, PendingCheck};
use crate::character::Character;

/// Where the fan outfits come from, and their artists.
const ARCHIVE: &str = "https://sites.google.com/view/dokimodding-archive/outfits";
const CREDITS: &str = include_str!("../../../docs/CREDITS.md");

/// Who drew `who`'s outfit `key`, from the table in the credits.
fn artists(who: Character, key: &str) -> &'static str {
    let row = format!("| {who} | ");
    let listed = CREDITS.lines().filter_map(|line| line.strip_prefix(&row));
    let mut entries = listed.flat_map(|line| line.trim_end_matches(['|', ' ']).split("; "));
    // "casual, summer: someone", and "five tees: someone" for Natsuki's.
    let by = entries.find_map(|entry| {
        let (keys, by) = entry.split_once(": ")?;
        let among = |k: &str| k == key || (k == "five tees" && key.ends_with("_tee"));
        keys.split(", ").any(among).then_some(by)
    });
    by.unwrap_or("Team Salvato, from the game")
}

/// The outfit being tried on, and what she wore before.
pub(super) struct TryOn {
    at: usize,
    before: &'static str,
}

impl Controller {
    fn outfit_folder(&self) -> PathBuf {
        self.services.assets.join("images").join(self.config.character.key())
    }

    /// The current character's outfits whose drawings are there.
    fn installed_outfits(&self) -> Vec<&'static str> {
        let who = self.config.character;
        let folder = self.outfit_folder();
        let there = |key: &str| {
            key == crate::character::outfits::NORMAL
                || (key == "casual" && who != Character::Monika)
                || folder.join(key).is_dir()
        };
        who.outfits().iter().map(|o| o.key).filter(|key| there(key)).collect()
    }

    /// Shows the outfit `step` places further on, on her.
    pub(super) fn try_on(&mut self, step: isize) {
        let installed = self.installed_outfits();
        let count = installed.len() as isize;
        let worn = self.look.outfit;
        let try_on = self.try_on.get_or_insert_with(|| TryOn {
            at: installed.iter().position(|&key| key == worn).unwrap_or(0),
            before: worn,
        });
        try_on.at = (try_on.at as isize + step).rem_euclid(count) as usize;
        self.look.outfit = installed[try_on.at];
    }

    /// Keeps what she has on, for the rest of the day.
    pub(super) fn wear_this(&mut self) {
        self.dressed_by_user = Some(self.config.character);
        if let Some(try_on) = &mut self.try_on {
            try_on.before = self.look.outfit;
        }
    }

    /// Leaving the browser: back into what she had on, unless it was kept.
    pub(super) fn stop_trying_on(&mut self) {
        if let Some(try_on) = self.try_on.take() {
            self.look.outfit = try_on.before;
        }
    }

    pub(super) fn outfit_page_text(&self) -> String {
        let installed = self.installed_outfits();
        let key = self.look.outfit;
        let at = installed.iter().position(|&k| k == key).map_or(0, |i| i + 1);
        let who = self.config.character;
        let name = key.replace('_', " ");
        format!("{name} ({at} of {})\nArt: {}", installed.len(), artists(who, key))
    }

    pub(super) fn open_artist_page(&mut self) {
        self.open_link(ARCHIVE);
    }

    /// Opens her folder, saying which outfits could still be put in it.
    pub(super) fn add_outfit(&mut self) {
        let installed = self.installed_outfits();
        let missing: Vec<_> = self.config.character.outfits().iter().map(|o| o.key)
            .filter(|key| !installed.contains(key))
            .collect();
        let folder = self.outfit_folder();
        if let Err(e) = crate::services::open_url(&folder.to_string_lossy()) {
            log::warn!("Failed to open the outfit folder: {e}");
        }
        self.show_message(&if missing.is_empty() {
            "Every outfit the app knows for her is already installed.".to_string()
        } else {
            format!(
                "Copy the outfit's folder into the one that opened, under one of these names: {}.",
                missing.join(", ")
            )
        });
    }

    /// Switches "Encrypt chat files" and converts what is saved already.
    pub(super) fn set_encryption(&mut self, on: bool) {
        crate::vault::set(on);
        self.services.history.flush();
        let failed = crate::vault::convert_folder(&self.services.data);
        self.config.encrypt_chats = on;
        self.save_config();
        self.open_settings(SettingsPage::User);
        let mut message = if on {
            "Chats and memories are now encrypted. Old copies elsewhere, such as the DDLCDesktop \
             folder kept from before the rename, stay readable."
                .to_string()
        } else {
            "Chats and memories are plain files again.".to_string()
        };
        if !failed.is_empty() {
            message = format!("These files couldn't be converted and were left as they were: {}.", failed.join(", "));
        }
        self.show_message(&message);
    }

    /// What of the installation is on this computer, without the key.
    fn file_report(&self) -> String {
        let assets = &self.services.assets;
        let images = assets.join("images");
        let mut missing: Vec<String> = Character::ALL
            .iter()
            .filter(|who| !images.join(who.key()).is_dir())
            .map(|who| format!("{who}'s pictures"))
            .collect();
        if !assets.join("gui").join("textbox.png").is_file() {
            missing.push("the text box".into());
        }
        let files = if missing.is_empty() {
            "found".to_string()
        } else {
            format!("missing {}", missing.join(", "))
        };
        let chess = assets.join("chess");
        let broken: Vec<String> = [1100, 1300, 1500, 1900]
            .into_iter()
            .filter(|rating| !crate::games::chess::maia::Maia::intact(&chess, *rating))
            .map(|rating| rating.to_string())
            .collect();
        let maia = if broken.is_empty() {
            "intact".to_string()
        } else {
            format!("missing or damaged: {}", broken.join(", "))
        };
        format!("DDLC files: {files}\nMaia chess networks: {maia}")
    }

    /// Checks the files at once and the key in the background.
    pub(super) fn system_check(&mut self) {
        let files = self.file_report();
        if self.config.api_key.is_empty() {
            self.show_message(&format!("{files}\nAPI key: none saved"));
            return;
        }
        let endpoint = Endpoint::from_config(&self.config);
        let pending = self.services.ai.check_key(self.config.api, endpoint);
        self.system_check = Some((files, pending));
        self.dialogue.say("Checking...");
    }

    pub(super) fn poll_system_check(&mut self) {
        if self.popup.is_some() {
            return;
        }
        let Some(outcome) = self.system_check.as_ref().and_then(|(_, p): &(_, PendingCheck)| p.poll())
        else {
            return;
        };
        let Some((files, _)) = self.system_check.take() else {
            return;
        };
        // The service's own words are left out: they may quote the key.
        let key = match outcome {
            CheckOutcome::Valid => "accepted",
            CheckOutcome::Invalid(_) => "rejected",
            CheckOutcome::Unknown(_) => "couldn't be checked",
        };
        if self.menu == Menu::Settings(SettingsPage::Application) {
            self.dialogue.say("Choose an option...");
        }
        self.show_message(&format!("{files}\nAPI key: {key}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fan_outfit_has_its_artists() {
        for who in Character::ALL {
            for outfit in who.outfits() {
                let fan = outfit.key != "normal" && (outfit.key != "casual" || who == Character::Monika);
                assert_eq!(artists(who, outfit.key).starts_with("Team Salvato"), !fan, "{who} {}", outfit.key);
            }
        }
    }

    #[test]
    fn trying_on_is_undone_unless_kept_and_the_check_shows_no_key() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = super::super::tests::controller(dir.path(), String::new());
        std::fs::create_dir_all(c.outfit_folder().join("summer")).unwrap();
        let worn = c.look.outfit;
        c.try_on(1);
        assert_ne!(c.look.outfit, worn);
        c.stop_trying_on();
        assert_eq!(c.look.outfit, worn);
        c.try_on(1);
        c.wear_this();
        let kept = c.look.outfit;
        c.stop_trying_on();
        assert_eq!(c.look.outfit, kept);
        c.config.api_key = String::new();
        c.system_check();
        let shown = &c.popup().unwrap().message;
        assert!(shown.contains("missing") && shown.contains("none saved"), "{shown}");
    }
}
