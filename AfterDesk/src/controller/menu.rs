//! Menus and the textbox buttons.
//!
//! Instead of building widget objects with closures and raw pointers into the config (the
//! original approach), buttons are *derived* from state every frame: [`Controller::buttons`]
//! returns plain data whose labels and enabled flags always reflect the current state, and
//! pressing one yields a [`ButtonAction`] that the controller dispatches.

use super::Controller;
use super::input::InputField;
use super::play::Activities;
use crate::character::Character;
use crate::config::ApiProvider;
use crate::config::{InputMode, MAX_SOUND_VOLUME};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Main,
    Settings(SettingsPage),
    Setup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    Root,
    Application,
    /// UI sounds and music settings.
    Audio,
    /// Music controls, opened from the main menu.
    Music,
    /// Who takes part in the conversation, opened from the main menu.
    Group,
    /// What was said before, opened from the main menu.
    History,
    Discord,
    Api,
    Character,
    CharacterSwitch,
    /// Blinking and the like, and the right mouse button.
    Motion,
    /// Seeing the desktop, knowing the music, and what services may do with it.
    Extras,
    User,
    Updates,
    Outfits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    // main menu
    Close,
    ToggleAuto,
    Reset,
    ToggleInputMode,
    /// The "•••" button: folds the less used buttons out and in.
    ToggleMore,
    ToggleGroupMember(Character),
    CallGroup,
    OpenScenes,
    /// A menu of things to do.
    Do(Activities),
    RestartGame,
    TakeBack,
    /// Offers a draw, or takes hers.
    Draw,
    DeclineDraw,
    Resign,
    /// The scoreboard of the championship, or the board again.
    ToggleScores,
    /// Copies the game as a PGN and opens the folder with all of them.
    ShowGames,
    /// She plays the piano herself.
    Perform,
    PerformHerSong,
    /// Leaves the game, or stops studying.
    StopActivity,
    ScrollLog(isize),
    // navigation
    Open(SettingsPage),
    BackToMain,
    // settings
    ToggleRunInBackground,
    ToggleRunOnBoot,
    CycleAutoSpeed,
    ToggleAnimations,
    ToggleTouch,
    ToggleUiSounds,
    SoundVolumeDown,
    SoundVolumeUp,
    // music (the Music page, the music settings and setup)
    ToggleMusic,
    MusicVolumeDown,
    MusicVolumeUp,
    ToggleShuffle,
    MusicPlayPause,
    MusicNext,
    MusicPrevious,
    ToggleRichPresence,
    ToggleRichPresenceCharacter,
    ToggleWindowControl,
    ToggleSongs,
    TogglePrivate,
    ForgetMemories,
    /// No first messages or visitors.
    ToggleQuiet,
    ToggleCheckUpdatesOnStart,
    TogglePrereleases,
    ToggleSilentUpdates,
    CheckForUpdatesNow,
    OpenReleaseNotes,
    OpenDiscord,
    ToggleEncrypt,
    SystemCheck,
    OutfitPrevious,
    OutfitNext,
    OutfitWear,
    OutfitSource,
    OutfitAdd,
    OpenModelList,
    SwitchCharacter(Character),
    Edit(InputField),
    // setup
    SkipSetup,
    Quit,
    // text input
    InputSubmit,
    InputClear,
    InputCopy,
    InputPaste,
    InputCancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonSpec {
    pub label: String,
    pub enabled: bool,
    pub action: ButtonAction,
}

fn button(label: impl Into<String>, action: ButtonAction) -> ButtonSpec {
    ButtonSpec {
        label: label.into(),
        enabled: true,
        action,
    }
}

fn toggle(label: &str, on: bool, action: ButtonAction) -> ButtonSpec {
    button(format!("{label}{}", if on { "ON" } else { "OFF" }), action)
}

pub const AUTO_SPEED_LABELS: [&str; 5] = ["Very slow", "Slow", "Normal", "Fast", "Very fast"];

impl Controller {
    /// The buttons currently shown along the textbox.
    pub fn buttons(&self) -> Vec<ButtonSpec> {
        use ButtonAction as A;
        use SettingsPage as P;

        let cfg = &self.config;
        if self.text_input.is_some() {
            let mut buttons = vec![
                button("Submit", A::InputSubmit),
                button("Clear", A::InputClear),
                button("Copy", A::InputCopy),
                button("Paste", A::InputPaste),
                button("Cancel", A::InputCancel),
            ];
            if self.in_setup {
                buttons.push(toggle("Music: ", cfg.music_enabled, A::ToggleMusic));
                buttons.push(button("Skip setup", A::SkipSetup));
            }
            if self.text_input.as_ref().map(|input| input.field) == Some(InputField::Model) {
                buttons.push(button("OpenRouter model list", A::OpenModelList));
            }
            return buttons;
        }

        let back = |page| button("Back", A::Open(page));

        match self.menu {
            Menu::Main if self.is_occupied() => {
                let mut buttons = Vec::new();
                if let Some(board) = self.board() {
                    let over = board.result().is_some();
                    let championship = self.game.as_ref().filter(|game| game.is_championship());
                    if championship.is_some_and(|game| over && !game.is_championship_over()) {
                        buttons.push(button("Next game", A::RestartGame));
                    } else if championship.is_none() && board.seat() == crate::games::Seat::Aside {
                        buttons.push(button("New game", A::RestartGame));
                    }
                    if board.draw_offered() {
                        buttons.push(button("Accept draw", A::Draw));
                        buttons.push(button("Decline", A::DeclineDraw));
                    }
                    if board.can_resign() {
                        if !board.draw_offered() {
                            let mut draw = button("Offer draw", A::Draw);
                            draw.enabled = board.can_offer_draw();
                            buttons.push(draw);
                        }
                        buttons.push(button("Resign", A::Resign));
                    }
                    if championship.is_some() {
                        let label = if self.shows_scores() { "Board" } else { "Scores" };
                        buttons.push(button(label, A::ToggleScores));
                    }
                    if board.can_take_back() {
                        buttons.push(button("Take back", A::TakeBack));
                    }
                    if self.has_record() {
                        buttons.push(button("PGN", A::ShowGames));
                    }
                    if self.can_perform() {
                        buttons.push(button("Play for me", A::Perform));
                        if self.has_her_song() {
                            buttons.push(button("Your Reality", A::PerformHerSong));
                        }
                    }
                    buttons.push(button(if over { "Done" } else { "Stop" }, A::StopActivity));
                } else {
                    buttons.push(button("Stop studying", A::StopActivity));
                }
                buttons.push(button("Close", A::Close));
                buttons
            }
            Menu::Main if self.more_open => {
                let mut buttons = vec![
                    button("Games", A::Do(Activities::Games)),
                    button("Poem", A::Do(Activities::Poem)),
                    button("Study", A::Do(Activities::Study)),
                    button("I'm off to...", A::Do(Activities::Off)),
                    button("Group", A::Open(P::Group)),
                    button("History", A::Open(P::History)),
                    button("Music", A::Open(P::Music)),
                    toggle("Quiet: ", cfg.quiet_mode, A::ToggleQuiet),
                    button("Back", A::ToggleMore),
                ];
                for b in &mut buttons {
                    let starts = matches!(b.action, A::Do(_));
                    b.enabled = !starts || self.can_start_turn();
                }
                buttons
            }
            Menu::Main => {
                let mut input_mode = button(
                    format!(
                        "Input Mode: {}",
                        match cfg.input_mode {
                            InputMode::Choice => "Choice",
                            InputMode::Text => "Text",
                        }
                    ),
                    A::ToggleInputMode,
                );
                input_mode.enabled = self.input_mode_switchable;
                let stop = self.talk_game.is_some().then(|| button("Stop game", A::StopActivity));
                let mut buttons = vec![
                    button("Close", A::Close),
                    toggle("Auto: ", self.auto_mode, A::ToggleAuto),
                    button("Reset", A::Reset),
                    input_mode,
                    button("Settings", A::Open(P::Root)),
                    button("•••", A::ToggleMore),
                ];
                buttons.splice(0..0, stop);
                buttons
            }
            Menu::Settings(P::History) => vec![
                button("Older", A::ScrollLog(-1)),
                button("Newer", A::ScrollLog(1)),
                button("Back", A::BackToMain),
            ],
            Menu::Settings(P::Group) => {
                let mut call = button("Call them", A::CallGroup);
                call.enabled = !cfg.group.is_empty();
                let mut scenes = button("Scenes", A::OpenScenes);
                scenes.enabled = call.enabled;
                Character::ALL
                    .into_iter()
                    .filter(|c| *c != cfg.character)
                    .map(|c| {
                        let label = format!("{c}: ");
                        toggle(&label, cfg.group.contains(&c), A::ToggleGroupMember(c))
                    })
                    .chain([call, scenes, button("Back", A::BackToMain)])
                    .collect()
            }
            Menu::Settings(P::Root) => vec![
                button("Application", A::Open(P::Application)),
                button("Audio", A::Open(P::Audio)),
                button("Discord status", A::Open(P::Discord)),
                button("API", A::Open(P::Api)),
                button("Character", A::Open(P::Character)),
                button("User", A::Open(P::User)),
                button("Updates", A::Open(P::Updates)),
                button("Join Discord", A::OpenDiscord),
                button("Back", A::BackToMain),
            ],
            Menu::Settings(P::Application) => vec![
                toggle(
                    "Run in background: ",
                    cfg.run_in_background,
                    A::ToggleRunInBackground,
                ),
                toggle("Run on boot: ", cfg.run_on_boot, A::ToggleRunOnBoot),
                button(
                    format!(
                        "Auto Speed: {}",
                        AUTO_SPEED_LABELS[(cfg.auto_mode_speed - 1).clamp(0, 4) as usize]
                    ),
                    A::CycleAutoSpeed,
                ),
                button("System check", A::SystemCheck),
                back(P::Root),
            ],
            Menu::Settings(P::Audio) => {
                let mut sounds_down = button("SFX -", A::SoundVolumeDown);
                sounds_down.enabled = cfg.ui_sounds && cfg.sound_volume > 0;
                let mut sounds_up = button("SFX +", A::SoundVolumeUp);
                sounds_up.enabled = cfg.ui_sounds && cfg.sound_volume < MAX_SOUND_VOLUME;
                let [music_down, music_up] = self.music_volume_buttons("Music -", "Music +");
                vec![
                    toggle("SFX: ", cfg.ui_sounds, A::ToggleUiSounds),
                    sounds_down,
                    sounds_up,
                    toggle("Music: ", cfg.music_enabled, A::ToggleMusic),
                    music_down,
                    music_up,
                    toggle("Shuffle: ", cfg.music_shuffle, A::ToggleShuffle),
                    back(P::Root),
                ]
            }
            Menu::Settings(P::Music) => {
                let on = cfg.music_enabled && self.services.music.status().is_some();
                let mut play_pause = button(
                    if self.is_music_playing() {
                        "Pause"
                    } else {
                        "Play"
                    },
                    A::MusicPlayPause,
                );
                let mut previous = button("Previous", A::MusicPrevious);
                let mut next = button("Next", A::MusicNext);
                for b in [&mut play_pause, &mut previous, &mut next] {
                    b.enabled = on;
                }
                let [down, up] = self.music_volume_buttons("Volume -", "Volume +");
                vec![
                    play_pause,
                    previous,
                    next,
                    toggle("Shuffle: ", cfg.music_shuffle, A::ToggleShuffle),
                    toggle("Music: ", cfg.music_enabled, A::ToggleMusic),
                    down,
                    up,
                    button("Back", A::BackToMain),
                ]
            }
            Menu::Settings(P::Discord) => {
                let mut show_character = toggle(
                    "Display character: ",
                    cfg.rpc_display_current_character,
                    A::ToggleRichPresenceCharacter,
                );
                show_character.enabled = cfg.rpc_enable;
                vec![
                    toggle(
                        "Discord Rich Presence: ",
                        cfg.rpc_enable,
                        A::ToggleRichPresence,
                    ),
                    show_character,
                    back(P::Root),
                ]
            }
            Menu::Settings(P::Api) => {
                let mut buttons = vec![
                    button("API Mode", A::Edit(InputField::ApiMode)),
                    button("Model", A::Edit(InputField::Model)),
                    button("API Key", A::Edit(InputField::ApiKey)),
                    button("Token Limit", A::Edit(InputField::TokenLimit)),
                ];
                if cfg.api == crate::config::ApiProvider::Custom {
                    buttons.push(button("Endpoint", A::Edit(InputField::Endpoint)));
                }
                // Nothing to change while a new key or model is being checked.
                if self.is_checking_api() {
                    for b in &mut buttons {
                        b.enabled = false;
                    }
                }
                buttons.push(back(P::Root));
                buttons
            }
            Menu::Settings(P::Character) => vec![
                button("Switch character", A::Open(P::CharacterSwitch)),
                button("Preset", A::Edit(InputField::Preset)),
                toggle(
                    "Window control: ",
                    cfg.enable_window_controls,
                    A::ToggleWindowControl,
                ),
                button("Motion", A::Open(P::Motion)),
                // A page of its own: with these the row overflowed the window.
                button("Extras", A::Open(P::Extras)),
                button("Outfits", A::Open(P::Outfits)),
                back(P::Root),
            ],
            Menu::Settings(P::Motion) => vec![
                toggle("Animations: ", cfg.animations, A::ToggleAnimations),
                toggle("Touch: ", cfg.touch, A::ToggleTouch),
                back(P::Character),
            ],
            Menu::Settings(P::Outfits) => vec![
                button("Previous", A::OutfitPrevious),
                button("Next", A::OutfitNext),
                button("Wear", A::OutfitWear),
                button("Artist page", A::OutfitSource),
                button("Add outfit", A::OutfitAdd),
                back(P::Character),
            ],
            Menu::Settings(P::Extras) => {
                let mut buttons = vec![
                toggle("Songs: ", cfg.follow_music, A::ToggleSongs),
                toggle("Private: ", cfg.private_mode, A::TogglePrivate),
                button("Gemini key", A::Edit(InputField::GeminiKey)),
                button("Groq key", A::Edit(InputField::GroqKey)),
                ];
                // One check at a time: another would replace the one that is running.
                for b in &mut buttons {
                    b.enabled &= !(self.is_checking_api() && matches!(b.action, A::Edit(_)));
                }
                buttons.push(back(P::Character));
                buttons
            }
            Menu::Settings(P::CharacterSwitch) => Character::ALL
                .into_iter()
                .map(|c| button(c.name(), A::SwitchCharacter(c)))
                .chain(std::iter::once(back(P::Character)))
                .collect(),
            Menu::Settings(P::User) => vec![
                button("Name", A::Edit(InputField::UserName)),
                button("Pronouns", A::Edit(InputField::Pronouns)),
                button("Language", A::Edit(InputField::Language)),
                button("Forget memories", A::ForgetMemories),
                toggle("Encrypt chats: ", cfg.encrypt_chats, A::ToggleEncrypt),
                back(P::Root),
            ],
            Menu::Settings(P::Updates) => {
                let checking = self.update_check.is_some();
                let mut check_now = button(
                    if checking { "Checking..." } else { "Check now" },
                    A::CheckForUpdatesNow,
                );
                check_now.enabled = !checking && self.services.updater.is_installed();
                let mut items = vec![
                    toggle(
                        "Check on start: ",
                        cfg.check_updates_on_start,
                        A::ToggleCheckUpdatesOnStart,
                    ),
                    toggle(
                        "Pre-releases: ",
                        cfg.include_prereleases,
                        A::TogglePrereleases,
                    ),
                    check_now,
                    button("Release notes", A::OpenReleaseNotes),
                    back(P::Root),
                ];
                if crate::services::updater::PUBLIC_BUILD {
                    items.insert(
                        0,
                        toggle(
                            "Silent updates: ",
                            cfg.silent_updates,
                            A::ToggleSilentUpdates,
                        ),
                    );
                }
                items
            }
            // The disclaimer on its own (for older installs) can't be skipped.
            Menu::Setup if self.in_setup => {
                let mut skip = button("Skip setup", A::SkipSetup);
                skip.enabled = !self.is_checking_api();
                vec![
                    // Setup has no settings, so music can be turned off here.
                    toggle("Music: ", cfg.music_enabled, A::ToggleMusic),
                    skip,
                    button("Quit", A::Quit),
                ]
            }
            Menu::Setup => vec![button("Quit", A::Quit)],
        }
    }

    /// Music volume down/up buttons, disabled at the ends and while music is off.
    fn music_volume_buttons(&self, down: &str, up: &str) -> [ButtonSpec; 2] {
        let cfg = &self.config;
        let mut down = button(down, ButtonAction::MusicVolumeDown);
        down.enabled = cfg.music_enabled && cfg.music_volume > 0;
        let mut up = button(up, ButtonAction::MusicVolumeUp);
        up.enabled = cfg.music_enabled && cfg.music_volume < MAX_SOUND_VOLUME;
        [down, up]
    }

    /// Opens a settings page and shows its description in the textbox.
    pub(super) fn api_page_text(&self) -> String {
        let cfg = &self.config;
        let mut text = format!("API: {} | Model: {}\n", cfg.api.display_name(), cfg.model);
        if cfg.api == ApiProvider::Custom {
            let endpoint = if cfg.custom_endpoint.is_empty() {
                "[Not set]"
            } else {
                &cfg.custom_endpoint
            };
            // A long address takes the room of the last line.
            text.push_str(&format!("Endpoint: {endpoint}"));
            return text;
        }
        if let (ApiProvider::OpenRouter, Some((used, limit))) = (cfg.api, self.free_quota) {
            text.push_str(&format!("Free requests used today: {used} of {limit}\n"));
        }
        // It takes the place of the last line, which is the one to spare.
        match self.services.ai.switched() {
            Some(switched) => text.push_str(&switched),
            None => text.push_str("Choose an option..."),
        }
        text
    }

    pub(super) fn open_settings(&mut self, page: SettingsPage) {
        self.menu = Menu::Settings(page);
        self.dialogue.set_speed(100.0);
        if page != SettingsPage::Outfits {
            self.stop_trying_on();
        }

        let cfg = &self.config;
        let text = match page {
            SettingsPage::Root => Some("Choose an option...".to_string()),
            SettingsPage::Audio => Some(format!(
                "SFX volume: {}% | Music volume: {}%\nChoose an option...",
                cfg.sound_volume, cfg.music_volume
            )),
            SettingsPage::Music => Some(self.music_page_text()),
            SettingsPage::History => Some(format!(
                "What you and {} said before.\nScroll with the mouse wheel.",
                cfg.character
            )),
            SettingsPage::Group => Some(if cfg.group.is_empty() {
                format!("Who should join {}?", cfg.character)
            } else {
                let names = crate::character::prompts::names(&cfg.group);
                format!("Together with {}: {names}.\nThey stay until you turn them off.", cfg.character)
            }),
            SettingsPage::Api => {
                let text = self.api_page_text();
                self.ask_free_quota();
                Some(text)
            }
            SettingsPage::Character => Some(format!(
                "Current character: {}\nCurrent preset: {}\nChoose an option...",
                cfg.character, cfg.behaviour_preset
            )),
            SettingsPage::Outfits => Some(self.outfit_page_text()),
            SettingsPage::Extras => Some(format!(
                "{}\nChoose an option...",
                match (cfg.gemini_key.is_empty(), cfg.groq_key.is_empty()) {
                    (true, true) => "Free Gemini and Groq keys back up the chat.",
                    (false, true) => "Gemini backs up the chat. A free Groq key adds another.",
                    (true, false) => "Groq backs up the chat.",
                    (false, false) => "Gemini and Groq back up the chat.",
                }
            )),
            SettingsPage::CharacterSwitch => Some(format!(
                "Select a new character...\nCurrent: {}",
                cfg.character
            )),
            SettingsPage::User => Some(format!(
                "User name: {} | Language: {}\nPronouns: {} | {} remembers {} things about you\n{}\nChoose an option...",
                cfg.user_name,
                cfg.language,
                cfg.pronouns,
                cfg.character,
                self.services.memory.facts(cfg.character).len(),
                if cfg.encrypt_chats {
                    "Saved chats: only your Windows account can read them."
                } else {
                    "Saved chats: plain files on this PC."
                }
            )),
            SettingsPage::Updates => Some(if self.services.updater.is_installed() {
                let last = self
                    .services
                    .updater
                    .last_silent_update()
                    .map(|l| format!(" Updated quietly to {l}."))
                    .unwrap_or_default();
                format!(
                    "Installed version: {}.{last}\nChoose an option...",
                    crate::VERSION
                )
            } else {
                format!(
                    "Installed version: {}\nThe updater (Updater.exe) is missing, so updates \
                     can't be checked. Reinstall AfterDesk to get it back.",
                    crate::VERSION
                )
            }),
            SettingsPage::Motion => Some(
                "Touch: right-click the head, nose, hand or shoulder.\n\
                 Hold the button to stroke or to hold hands.\nChoose an option..."
                    .to_string(),
            ),
            SettingsPage::Application | SettingsPage::Discord => None,
        };
        if let Some(text) = text {
            self.dialogue.say(&text);
        }
        if page == SettingsPage::History {
            self.open_log();
        }
    }
}
