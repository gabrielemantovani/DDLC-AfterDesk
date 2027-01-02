//! The character's behaviour: conversation flow, menus, setup and error handling.
//!
//! The controller is UI-toolkit agnostic. The shell feeds it input ([`Controller::click`],
//! [`Controller::press`], key presses, [`Controller::tick`]) and reads back presentation
//! state ([`Controller::look`], [`Controller::dialogue`], [`Controller::buttons`],
//! [`Controller::choices`], [`Controller::stage`], [`Controller::popup`]) plus [`ShellCommand`]s such as "quit".
//!
//! The implementation is split by concern:
//! * `mod.rs`   – core conversation state machine
//! * `menu.rs`  – menus and button derivation
//! * `actions.rs` – what each button does
//! * `input.rs` – text entry and settings prompts
//! * `choice.rs` – in-game style choice menus
//! * `setup.rs` – first-run setup and update flow
//! * `api_check.rs` – checking an API key or model before it is saved
//! * `play.rs` – games, poems, scenes and studying
//! * `past.rs` – the History page
//! * `moments.rs` – remarks on the day, and easter eggs
//! * `scene.rs` – presentation state (typewriter, sprites, window geometry)

mod actions;
mod api_check;
mod extras;
mod habits;
pub mod life;
pub mod touch;
pub mod choice;
pub mod input;
pub mod menu;
mod moments;
mod music;
mod past;
pub mod play;
pub mod scene;
mod setup;

pub use menu::{ButtonAction, Menu, SettingsPage};
pub use scene::{Look, Stage, Typewriter};

use crate::platform::Area;
use crate::ai::{AiClient, AiError, Interaction, Pending, PendingReply, Reply};
use crate::character::{Character, changes, outfits};
use crate::config::{ApiProvider, Config, ConfigStore, InputMode};
use crate::history::{Keepsakes, MemoryStore, ChatEntry, HistoryRepository};
use crate::services::music::MusicPlayer;
use crate::services::now_playing::{NowPlaying, Song};
use crate::services::updater::{UpdateCheck, Updater};
use crate::services::{
    self,
    presence::{PresenceService, PresenceState},
};
use crate::story::{self, Line};
use crate::text_edit::TextBuffer;
use crate::util::Waker;
use api_check::{ApiCheck, FailedCheck};
use choice::{ChoiceMenu, ChoicePurpose};
use input::TextInput;

/// What the conversation is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    /// Waiting for the AI.
    Thinking,
    /// Playing through a script of lines.
    Talking,
    AwaitingChoice,
    AwaitingInput,
    AwaitingSettingsInput,
}

/// Requests from the controller to the application shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellCommand {
    Quit,
    HideWindow,
    /// Without taking the keyboard from whatever the user is doing.
    ShowWindow,
    /// Sounds a note on the piano (a MIDI number).
    Note(u8),
    /// Keeps a chess game as a file.
    SaveGame(crate::games::Record),
    /// Opens the folder those are in.
    ShowGames,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupKind {
    Message,
    ConfirmUpdate,
    /// The update check failed: retry or ignore it.
    UpdateFailed,
    ConfirmPreset(String),
    ConfirmForget,
    ConfirmReset,
    ConfirmResign,
    ConfirmEncrypt,
    /// "Skip setup" was pressed: confirm it.
    SkipSetup,
    /// An API key or model didn't pass its check.
    CheckFailed(FailedCheck),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Popup {
    pub message: String,
    pub options: Vec<String>,
    kind: PopupKind,
}

/// External dependencies of the controller, created by the shell.
pub struct Services {
    pub config_store: ConfigStore,
    pub history: Box<dyn HistoryRepository>,
    pub memory: MemoryStore,
    pub keepsakes: Keepsakes,
    pub ai: AiClient,
    pub presence: PresenceService,
    pub now_playing: NowPlaying,
    pub updater: Updater,
    pub music: MusicPlayer,
    pub waker: Waker,
    pub assets: std::path::PathBuf,
    pub data: std::path::PathBuf,
}

pub struct Controller {
    config: Config,
    services: Services,
    pending_reply: Option<PendingReply>,
    /// An API key or model being checked before it is saved.
    api_check: Option<ApiCheck>,
    system_check: Option<(String, crate::ai::PendingCheck)>,
    try_on: Option<extras::TryOn>,
    /// Whose outfit the user picked in the browser, so that a reply doesn't change it.
    dressed_by_user: Option<Character>,
    pending_quota: Option<Pending<Option<(u64, u64)>>>,
    /// OpenRouter's free requests: used today, and allowed per day.
    free_quota: Option<(u64, u64)>,
    update_check: Option<UpdateCheck>,
    /// The running check was asked for in settings, so "up to date" is worth saying.
    update_check_manual: bool,
    update_checked: bool,
    presence_start: i64,

    // presentation
    look: Look,
    dialogue: Typewriter,
    stage: Stage,
    popup: Option<Popup>,

    // conversation
    phase: Phase,
    menu: Menu,
    script: Vec<Line>,
    line_index: usize,
    actions: Vec<String>,
    recovering_from_error: bool,
    /// The user reached the last line while the reply is still streaming in: the next
    /// line is shown as soon as it arrives.
    waiting_for_line: bool,
    /// What the character is answering and the script before it: if no model has room, the
    /// conversation goes back to that instead of resetting.
    interrupted_turn: Option<(Interaction, Vec<Line>)>,
    /// Her last line was still on screen when that turn began.
    interrupted_line: bool,
    /// The other club members on screen: the group, or a visitor.
    guests: Vec<Look>,
    /// How far from the middle everybody on screen is, and whether they are still walking.
    spots: Vec<(Character, f32)>,
    taking_seats: bool,
    /// How fast those who walk softly are, in window sizes a second.
    pace: Vec<(Character, f32)>,
    /// When she next starts talking on her own, and how often in a row she did so without
    /// an answer.
    reach_out_at: std::time::Instant,
    unanswered: u32,
    /// When the next visitor comes: talking to her doesn't put it off.
    visit_at: std::time::Instant,
    /// A message that didn't get through, for the text field to start with.
    draft: String,
    /// The last song she was told about, and when she may next bring one up herself.
    known_song: Option<Song>,
    song_at: std::time::Instant,
    /// The board game on screen, or a game played by talking.
    game: Option<play::ActiveGame>,
    talk_game: Option<play::TalkGame>,
    study: Option<play::Study>,
    /// The user's own poem, until she has read it.
    poem_draft: String,
    /// What the History page shows.
    log: Option<past::Log>,
    /// Who hears the current turn, the main character first: all of them remember it.
    present: Vec<Character>,
    life: life::Life,
    /// Where the mouse is, in normalised window coordinates.
    pointer: Option<(f32, f32)>,
    /// When the last conversation turn began.
    last_activity: std::time::Instant,
    /// Whether the window is on screen (not hidden to the tray).
    window_visible: bool,
    /// The less used buttons are folded out.
    more_open: bool,
    auto_mode: bool,
    auto_timer: f32,
    input_mode_switchable: bool,
    chat_input: TextBuffer,
    text_input: Option<TextInput>,
    choice: Option<ChoiceMenu>,

    // flow
    in_setup: bool,
    setup_step: u32,
    /// Showing the disclaimer on its own (see [`Config::disclaimer_shown`]).
    in_disclaimer: bool,
    needs_awake: bool,

    commands: Vec<ShellCommand>,
}

/// Streamed lines buffered before the character starts talking: a little more waiting at
/// the start, so the model stays ahead of the reader and the lines then flow unbroken.
const START_AFTER_LINES: usize = 2;

/// She doesn't speak up on her own this soon after anything was said.
const PAUSE_BEFORE_REACHING_OUT: std::time::Duration = std::time::Duration::from_secs(180);
/// Nobody walks in this soon after a turn began: there must be time to
/// read the reply.
const PAUSE_BEFORE_VISIT: std::time::Duration = std::time::Duration::from_secs(45);

/// How long until she speaks up on her own: 20 to 60 minutes, doubled each time she got no
/// answer (up to 8 times as long).
fn reach_out_delay(unanswered: u32) -> std::time::Duration {
    let minutes = (20 + crate::util::random_below(41)) << unanswered.min(3);
    std::time::Duration::from_secs(minutes * 60)
}

/// How long until the next visitor: 30 to 60 minutes, doubled like [`reach_out_delay`].
fn visit_delay(unanswered: u32) -> std::time::Duration {
    let minutes = (30 + crate::util::random_below(31)) << unanswered.min(3);
    std::time::Duration::from_secs(minutes * 60)
}

/// How long until she may bring up another song: 15 minutes, doubled like [`reach_out_delay`].
fn song_delay(unanswered: u32) -> std::time::Duration {
    std::time::Duration::from_secs((15 * 60) << unanswered.min(3))
}

/// How often a day the group starts talking by itself.
const GROUP_TALKS_A_DAY: usize = 3;

/// Seconds between lines in auto mode, by speed setting (1-5).
fn auto_delay(speed: i32) -> f32 {
    match speed.clamp(1, 5) {
        1 => 8.0,
        2 => 6.0,
        3 => 3.0,
        4 => 1.5,
        _ => 0.75,
    }
}

impl Controller {
    pub fn new(services: Services, area: Area) -> Self {
        let first_run = !services.config_store.exists();
        let config = services.config_store.load();
        let look = Look::new(config.character);

        let mut controller = Self {
            config,
            services,
            pending_reply: None,
            api_check: None,
            pending_quota: None,
            free_quota: None,
            system_check: None,
            try_on: None,
            dressed_by_user: None,
            update_check: None,
            update_check_manual: false,
            update_checked: false,
            presence_start: now_unix(),
            look,
            dialogue: Typewriter::default(),
            stage: Stage::new(area),
            popup: None,
            phase: Phase::Idle,
            menu: Menu::Main,
            script: Vec::new(),
            line_index: 0,
            actions: Vec::new(),
            recovering_from_error: false,
            waiting_for_line: false,
            interrupted_turn: None,
            interrupted_line: false,
            guests: Vec::new(),
            spots: Vec::new(),
            taking_seats: false,
            pace: Vec::new(),
            reach_out_at: std::time::Instant::now() + reach_out_delay(0),
            unanswered: 0,
            visit_at: std::time::Instant::now() + visit_delay(0),
            draft: String::new(),
            known_song: None,
            song_at: std::time::Instant::now() + PAUSE_BEFORE_VISIT,
            game: None,
            talk_game: None,
            study: None,
            poem_draft: String::new(),
            log: None,
            present: Vec::new(),
            life: life::Life::default(),
            pointer: None,
            last_activity: std::time::Instant::now(),
            window_visible: true,
            more_open: false,
            auto_mode: false,
            auto_timer: 0.0,
            input_mode_switchable: false,
            chat_input: input::new_buffer(),
            text_input: None,
            choice: None,
            in_setup: first_run,
            setup_step: 0,
            in_disclaimer: false,
            needs_awake: true,
            commands: Vec::new(),
        };
        controller.look = controller.dressed(controller.config.character);
        controller.set_character(controller.config.character, false);
        // Someone new to Monika has nothing to compare her with.
        if controller.services.keepsakes.changes_seen().is_none()
            && controller.services.history.entries(Character::Monika).is_empty()
        {
            controller.services.keepsakes.see_changes(changes::count());
        }
        controller.start_music();
        controller
    }

    // ----------------------------------------------------------------------------------
    // Read-only state for the shell
    // ----------------------------------------------------------------------------------

    /// The other club members on screen.
    #[cfg(test)]
    pub fn guests(&self) -> &[Look] {
        &self.guests
    }

    /// Whether `character` is the one talking. Between replies nobody stands back.
    pub fn has_the_word(&self, character: Character) -> bool {
        if let Some(who) = self.game.as_ref().and_then(|game| game.who()) {
            return who == character;
        }
        if let Some(who) = self.aside_by() {
            return who == character;
        }
        let line = self.script.get(self.line_index).filter(|_| self.phase == Phase::Talking);
        line.is_none_or(|line| line.speaker.unwrap_or(self.config.character) == character)
    }

    /// Everyone who isn't in the group leaves.
    fn dismiss_visitors(&mut self) {
        let group = &self.config.group;
        self.guests.retain(|look| group.contains(&look.character));
    }

    pub fn dialogue(&self) -> &Typewriter {
        &self.dialogue
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    pub fn popup(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    /// The shell reports where the user dragged the window to.
    pub fn window_moved(&mut self, x: i32, y: i32) {
        self.stage.moved(x, y);
    }

    /// The shell reports the usable area of the monitor the window is on.
    pub fn set_area(&mut self, area: Area) {
        self.stage.set_area(area);
    }

    pub fn take_commands(&mut self) -> Vec<ShellCommand> {
        std::mem::take(&mut self.commands)
    }

    /// Whether the controller needs to be ticked continuously (vs. only on events).
    pub fn is_animating(&self) -> bool {
        // A popup holds everything else up, and settings hold up the conversation.
        let paused = matches!(self.menu, Menu::Settings(_));
        self.needs_awake
            || self.taking_seats
            || self.stage.is_sliding()
            || self.popup.is_none()
                && (self.dialogue.is_typing()
                    || self.is_saying_aside()
                    || self.window_visible && self.board().is_some_and(|b| b.is_moving())
                    || !paused && self.phase == Phase::Thinking
                    || !paused && self.auto_mode && self.phase == Phase::Talking)
    }

    // ----------------------------------------------------------------------------------
    // Input from the shell
    // ----------------------------------------------------------------------------------

    /// The user clicked the character (not a button).
    pub fn click(&mut self) {
        if self.popup.is_some()
            || matches!(self.menu, Menu::Settings(_))
            || self.is_checking_api()
            || self.is_occupied()
        {
            return;
        }
        self.end_aside();
        match self.phase {
            Phase::Idle => self.begin_think(Interaction::Click),
            Phase::Talking if self.dialogue.is_typing() => {
                // click while typing -> skip to the end of the line
                self.auto_mode = false;
                self.dialogue.finish();
            }
            Phase::Talking => self.advance(),
            _ => {}
        }
    }

    /// A number key was pressed (1-based): a keyboard shortcut for the choice buttons.
    pub fn choose(&mut self, number: usize) {
        if let Some(index) = number.checked_sub(1) {
            self.pick_choice(index);
        }
    }

    /// The user picked popup option `index`.
    pub fn answer_popup(&mut self, index: usize) {
        let Some(popup) = self.popup.take() else {
            return;
        };
        let yes = index == 0;
        match popup.kind {
            PopupKind::Message => {}
            PopupKind::ConfirmUpdate => self.confirm_update(yes),
            PopupKind::UpdateFailed => {
                if yes {
                    self.start_update_check(self.update_check_manual);
                }
            }
            PopupKind::SkipSetup => {
                if yes {
                    self.skip_setup();
                }
            }
            PopupKind::CheckFailed(failed) => self.answer_failed_check(failed, index),
            PopupKind::ConfirmForget => {
                if yes {
                    self.services.memory.clear();
                    self.services.keepsakes.clear();
                    self.open_settings(SettingsPage::User);
                }
            }
            PopupKind::ConfirmReset => {
                if yes {
                    self.reset_fully();
                }
            }
            PopupKind::ConfirmEncrypt => {
                if yes {
                    self.set_encryption(true);
                }
            }
            PopupKind::ConfirmResign => {
                if yes {
                    self.resign();
                }
            }
            PopupKind::ConfirmPreset(preset) => {
                if yes {
                    self.config.behaviour_preset = preset;
                    self.save_config();
                    self.reset_fully();
                }
            }
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.tick_conversation(dt);
        self.tick_life(dt, std::time::Instant::now());
    }

    fn tick_conversation(&mut self, dt: f32) {
        if self.needs_awake {
            self.needs_awake = false;
            self.awake();
        }
        self.tick_seating(dt);
        self.poll_update_check();
        self.poll_api_check();
        self.poll_free_quota();
        self.poll_system_check();
        self.tick_music();
        self.tick_recital();

        if self.popup.is_some() {
            return;
        }

        if self.menu != Menu::Main {
            self.dialogue.tick(dt);
            if self.menu != Menu::Setup {
                // conversation is paused while in settings
                return;
            }
        }

        if self.window_visible {
            self.tick_game(dt);
        }
        self.tick_study();
        self.poll_reply();
        self.maybe_reach_out();
        self.maybe_habit();
        match self.phase {
            Phase::Talking if self.auto_mode && !self.dialogue.is_typing() => {
                self.auto_timer += dt;
                if self.auto_timer >= auto_delay(self.config.auto_mode_speed) {
                    self.auto_timer = 0.0;
                    self.advance();
                }
            }
            _ => {}
        }

        self.dialogue.tick(dt);
    }

    // ----------------------------------------------------------------------------------
    // Conversation flow
    // ----------------------------------------------------------------------------------

    /// Runs once at startup and after every reset.
    fn awake(&mut self) {
        if self.in_setup {
            self.show_setup_step();
            return;
        }
        if !self.config.disclaimer_shown {
            self.show_disclaimer();
            return;
        }
        self.show_main_menu();

        // The check runs in the background; its result shows as a popup when it's in.
        if !self.update_checked && self.services.updater.is_installed() {
            if self.silent_updates_on() {
                self.update_checked = true;
                self.update_check_manual = false;
                let waker = self.services.waker.clone();
                self.update_check = Some(self.services.updater.stage_async(waker));
            } else if self.config.check_updates_on_start {
                self.update_checked = true;
                self.start_update_check(false);
            }
        }
        self.ask_free_quota();
        self.begin_think(Interaction::WindowOpen);
    }

    fn begin_think(&mut self, interaction: Interaction) {
        self.input_mode_switchable = false;
        self.choice = None;
        self.interrupted_line = self.phase == Phase::Talking;
        self.display_think();
        self.phase = Phase::Thinking;
        // Streamed lines collect here until there are enough to start talking.
        let interrupted = std::mem::take(&mut self.script);
        let visitor = interaction.visitor();
        self.dismiss_visitors();
        for member in &self.config.group {
            if !self.guests.iter().any(|look| look.character == *member) {
                self.guests.push(self.dressed(*member));
            }
        }
        if !interaction.unprompted() && self.unanswered > 0 {
            self.unanswered = 0;
            // The user is back: no need to wait out the longer pause.
            self.visit_at = self.visit_at.min(std::time::Instant::now() + visit_delay(0));
        }
        self.reach_out_at = std::time::Instant::now() + reach_out_delay(self.unanswered);
        self.interrupted_turn = Some((interaction.clone(), interrupted));
        self.waiting_for_line = false;

        let character = self.config.character;
        let user = self.config.display_user_name();
        let mut action = interaction.describe(user, character);
        if let Some(song) = self.new_song() {
            action.push_str(&format!(" (Playing on {user}'s computer: {song}.)"));
            self.known_song = Some(song);
        }
        let current = ChatEntry::user_action(action);
        let note = self.note_for(&interaction);

        self.last_activity = std::time::Instant::now();
        let history = self.services.history.entries(character);
        let routes = crate::ai::routes(
            &self.config,
            visitor,
            &note,
            self.services.memory.facts(character),
            history,
            &current,
        );
        self.present = std::iter::once(character)
            .chain(visitor)
            .chain(self.config.group.iter().copied().filter(|_| visitor.is_none()))
            .collect();
        self.record(current);

        // Replacing the handle cancels any request still in flight.
        self.pending_reply = Some(self.services.ai.send(routes, character));
    }

    /// What only this one reply needs to know: the rules of a game, how long it should be,
    /// and now and then a small idea.
    fn note_for(&mut self, interaction: &Interaction) -> String {
        let character = self.config.character;
        let mut note = self.talk_rules(interaction);
        if !note.is_empty() {
            note.push(' ');
        }
        let now = chrono::Local::now().naive_local();
        let entries = self.services.history.entries(character);
        let first_day = moments::first_day(entries).unwrap_or(now.date());
        let met = self.services.keepsakes.met(character, first_day);
        let history = self.services.history.as_ref();
        let talking = matches!(
            interaction,
            Interaction::Click | Interaction::ChoiceMade { .. } | Interaction::CustomMessage(_)
        );
        let day = moments::first_of_day(history.entries(character), now)
            .filter(|_| talking || *interaction == Interaction::WindowOpen);
        let entries = history.entries(character);
        let draw = crate::util::random_below;
        let wink = || moments::wink(history, character, now.date(), draw);
        let mut hints = Vec::new();
        if let Some(away) = self.services.keepsakes.away() {
            hints.push(moments::back(away, now));
        }
        if self.talk_game.is_none() {
            if let Some(day) = day {
                let facts = self.services.memory.facts(character);
                let last = moments::last_day(entries);
                hints.push(moments::anniversary(met, last, facts, now.date()).unwrap_or(day));
            } else if talking {
                hints.extend(wink().or_else(|| moments::notice(entries, character, now, draw)));
            } else if *interaction == Interaction::ReachOut && draw(2) == 0 {
                hints.extend(moments::old_remark(entries, now, draw));
            }
        }
        if self.tells_news(interaction) {
            hints.extend(changes::news(self.services.keepsakes.changes_seen().unwrap_or(changes::OLD)));
        }
        let worn = moments::worn_out(entries);
        if !worn.is_empty() {
            hints.push(format!(
                "{} has worn these phrases out lately. None of them, nor a variation of one, is in \
                 this reply: \"{}\".",
                character.name(),
                worn.join("\", \"")
            ));
        }
        hints.push(moments::wardrobe(entries, character, now));
        hints.extend(self.what_happened());
        for hint in hints {
            note.push_str(&hint);
            note.push(' ');
        }
        let range = moments::length(
            character,
            interaction,
            self.config.group.len(),
            self.talk_game.is_some(),
        );
        note.push_str(&crate::character::prompts::length_note(character, range));
        note
    }

    /// Whether Monika tells of changes to the program with this turn, if there are any.
    fn tells_news(&self, interaction: &Interaction) -> bool {
        self.config.character == Character::Monika
            && self.talk_game.is_none()
            && matches!(interaction, Interaction::WindowOpen | Interaction::Click)
    }

    /// Writes `entry` into the history of everybody who is there.
    fn record(&mut self, entry: ChatEntry) {
        for (i, listener) in self.present.iter().enumerate() {
            let entry = if i == 0 {
                entry.clone()
            } else {
                entry.as_heard_by(*listener, self.present[0])
            };
            self.services.history.append(*listener, entry);
        }
    }

    /// Takes a turn that didn't get through back out of everybody's history.
    fn unrecord(&mut self) {
        for listener in std::mem::take(&mut self.present) {
            self.services.history.remove_last(listener);
        }
        if let Some(game) = &mut self.talk_game {
            game.unhear();
        }
    }

    /// Whether the character could start talking right now without cutting anything off.
    fn can_start_turn(&self) -> bool {
        self.popup.is_none()
            && self.menu == Menu::Main
            && !self.is_occupied()
            && !self.is_checking_api()
            && match self.phase {
                Phase::Idle | Phase::AwaitingChoice => true,
                // Not while the user is typing something.
                Phase::AwaitingInput => self.chat_input.view().text.is_empty(),
                // Her last line is still on screen, or she was closed while talking.
                Phase::Talking => {
                    let said = self.line_index + 1 >= self.script.len() && !self.dialogue.is_typing();
                    self.pending_reply.is_none()
                        && !self.recovering_from_error
                        && !self.in_disclaimer
                        && (said || !self.window_visible)
                }
                _ => false,
            }
    }

    /// Whether she may do something on her own, so the app must wake now and then even with
    /// nothing on screen moving.
    pub fn may_speak_up(&self) -> bool {
        !self.config.quiet_mode && self.services.keepsakes.away().is_none()
    }

    /// The song that is playing, if she doesn't know of it yet.
    fn new_song(&self) -> Option<Song> {
        let song = self.services.now_playing.song().filter(|_| self.config.follow_music);
        song.filter(|song| self.known_song.as_ref() != Some(song))
    }

    /// Has a visitor now and then, brings up a new song, or starts talking after a while without the user saying
    /// anything.
    fn maybe_reach_out(&mut self) {
        let now = std::time::Instant::now();
        let quiet_for = self.last_activity.elapsed();
        let visit = now >= self.visit_at
            && quiet_for >= PAUSE_BEFORE_VISIT
            && self.config.group.is_empty();
        let reach_out = now >= self.reach_out_at && quiet_for >= PAUSE_BEFORE_REACHING_OUT;
        let song = now >= self.song_at
            && quiet_for >= PAUSE_BEFORE_VISIT
            && self.new_song().is_some();
        if !(visit || song || reach_out)
            || !self.may_speak_up()
            || self.talk_game.is_some()
            || !self.can_start_turn()
            || !user_is_free()
        {
            return;
        }
        let together = reach_out && !song && !self.config.group.is_empty();
        if together {
            let today = chrono::Local::now().date_naive();
            let history = self.services.history.entries(self.config.character);
            if moments::times_today(history, today, crate::ai::AMONG_THEMSELVES) >= GROUP_TALKS_A_DAY {
                self.reach_out_at = now + reach_out_delay(self.unanswered);
                return;
            }
        }
        self.unanswered += 1;
        let interaction = if visit {
            self.visit_at = now + visit_delay(self.unanswered);
            self.random_visit()
        } else if song {
            self.song_at = now + song_delay(self.unanswered);
            Interaction::Song
        } else if together {
            Interaction::GroupTalk(self.config.group.clone())
        } else {
            Interaction::ReachOut
        };
        log::info!("Speaking up: {interaction:?}");
        self.begin_think(interaction);
    }

    fn random_visit(&self) -> Interaction {
        let others = Character::ALL.into_iter().filter(|c| *c != self.config.character);
        let others: Vec<Character> = others.collect();
        Interaction::Visit(others[crate::util::random_below(others.len() as u64) as usize])
    }

    /// Brings the window back once she has something to say on her own.
    fn come_back(&mut self) {
        let speaking_up = |(turn, _): &(Interaction, _)| turn.unprompted();
        if !self.window_visible && self.interrupted_turn.as_ref().is_some_and(speaking_up) {
            self.commands.push(ShellCommand::ShowWindow);
        }
    }

    pub fn set_window_visible(&mut self, visible: bool) {
        self.window_visible = visible;
        // Coming back is a fresh start, not a reason to speak up at once.
        self.last_activity = std::time::Instant::now();
        // Closed before she could say what she wanted to: then she doesn't come back with it.
        if !visible
            && self.phase == Phase::Thinking
            && let Some((turn, script)) = self.interrupted_turn.take_if(|(turn, _)| turn.unprompted())
        {
            self.pending_reply = None;
            self.turn_failed(turn, script);
        }
        let now = chrono::Local::now().naive_local();
        let back = self.services.keepsakes.away().is_some_and(|away| moments::has_left(away, now));
        if visible && back && !self.needs_awake && self.can_start_turn() {
            self.begin_think(Interaction::WindowOpen);
        }
    }

    /// Takes in streamed lines and, at the end, the finished reply.
    fn poll_reply(&mut self) {
        let Some(pending) = &self.pending_reply else {
            return;
        };
        let mut lines: Vec<Line> = std::iter::from_fn(|| pending.next_line()).collect();
        let result = pending.poll();
        if result.is_some() {
            // Lines sent just before the result.
            lines.extend(std::iter::from_fn(|| pending.next_line()));
        }

        match self.phase {
            Phase::Thinking => {
                self.script.extend(lines);
                if result.is_none() && self.script.len() >= START_AFTER_LINES {
                    self.come_back();
                    self.dialogue.set_speed(50.0);
                    self.phase = Phase::Talking;
                    self.line_index = 0;
                    self.display_current_line();
                }
            }
            Phase::Talking => {
                self.script.extend(lines);
                self.show_waiting_line();
            }
            _ => {}
        }

        let Some(result) = result else {
            return;
        };
        self.pending_reply = None;
        if self.phase != Phase::Talking {
            self.on_reply(result);
            return;
        }
        // Already talking: the reply only adds what the stream couldn't.
        match result {
            Ok(reply) => {
                if reply.lines.len() > self.script.len() {
                    self.script.extend_from_slice(&reply.lines[self.script.len()..]);
                }
                self.keep(reply.history_entry, &reply.remember, &reply.forget);
                self.actions = reply.actions;
            }
            Err(e) => {
                log::error!("The reply ended badly after it started: {e}");
                self.actions.clear();
            }
        }
        if !self.show_waiting_line() && self.waiting_for_line {
            // Nothing more is coming: finish the script as normal.
            self.waiting_for_line = false;
            self.advance();
        }
    }

    /// Moves on to a line that has just arrived if the user was waiting for it.
    fn show_waiting_line(&mut self) -> bool {
        if self.waiting_for_line && self.line_index + 1 < self.script.len() {
            self.waiting_for_line = false;
            self.line_index += 1;
            self.display_current_line();
            return true;
        }
        false
    }

    fn on_reply(&mut self, result: Result<Reply, AiError>) {
        self.dialogue.set_speed(50.0);
        let reply = match result {
            Ok(reply) => reply,
            Err(e) => {
                log::error!("AI request failed: {e}");
                // A local server that can't be reached is for the user to start.
                let temporary = e.is_temporary()
                    && !(self.config.api == ApiProvider::Custom && matches!(e, AiError::Transport(_)));
                if let Some((turn, script)) = self.interrupted_turn.take() {
                    if turn.unprompted() || temporary {
                        self.turn_failed(turn, script);
                        return;
                    }
                    self.unrecord();
                    if let Interaction::CustomMessage(text) = turn {
                        self.draft = text;
                    }
                }
                self.handle_error(&e.to_string());
                return;
            }
        };

        if reply.lines.is_empty()
            && let Some((_, script)) = self.interrupted_turn.take_if(|(turn, _)| turn.unprompted())
        {
            // She saw nothing worth a comment.
            self.unrecord();
            self.script = script;
            self.resume_last_line();
            return;
        }
        self.keep(reply.history_entry, &reply.remember, &reply.forget);
        self.actions = reply.actions;

        if reply.lines.is_empty() {
            self.dialogue.clear();
            self.end_turn();
        } else {
            self.come_back();
            self.play_script(reply.lines);
        }
    }

    /// Nobody could answer for now: take the turn back and carry on as before. The character
    /// covers for it, unless nobody asked: then it is just tried again later.
    fn turn_failed(&mut self, turn: Interaction, interrupted: Vec<Line>) {
        self.unrecord();
        self.known_song = None; // It went with the turn.
        if turn.unprompted() {
            // She never said anything, so she wasn't ignored either.
            self.unanswered = self.unanswered.saturating_sub(1);
            let now = std::time::Instant::now();
            self.reach_out_at = now + reach_out_delay(self.unanswered);
            self.visit_at = self.visit_at.min(now + visit_delay(self.unanswered));
        }
        if turn.unprompted() {
            self.script = interrupted;
            self.resume_last_line();
            return;
        }
        if let Interaction::CustomMessage(text) = turn {
            self.draft = text;
        }
        self.play_script(vec![story::offline(self.config.character)]);
    }

    /// Back to the user, with the last line said on screen again.
    fn resume_last_line(&mut self) {
        let last = self.script.last().map_or("", |line| &line.saying);
        self.dialogue.set_speed(50.0);
        self.dialogue.say(last);
        self.dialogue.finish();
        if self.interrupted_line && !self.script.is_empty() {
            // It may not have been read yet.
            self.line_index = self.script.len() - 1;
            self.phase = Phase::Talking;
            return;
        }
        self.end_turn();
    }

    /// `character` as she is dressed today. Only the main character shows up in yesterday's
    /// clothes, until she has chosen.
    fn dressed(&self, character: Character) -> Look {
        let now = chrono::Local::now().naive_local();
        let own = moments::outfit(self.services.history.entries(character), character, now);
        let main = character == self.config.character;
        let outfit = match own.filter(|(_, today)| *today || main) {
            Some((outfit, _)) => outfit,
            None if main => outfits::NORMAL,
            None => character.usual_outfit(now),
        };
        Look { outfit, ..Look::new(character) }
    }

    /// She changes once a day, or when the user talks her into it. Models that slip the rest
    /// of the time don't get their way.
    fn wear_what_she_chose(&mut self, entry: &mut ChatEntry) {
        let ChatEntry::CharacterResponse { style, .. } = entry else {
            return;
        };
        let character = self.config.character;
        let now = chrono::Local::now().naive_local();
        let own = moments::outfit(self.services.history.entries(character), character, now);
        let chosen = own.is_some_and(|(_, today)| today)
            || self.dressed_by_user == Some(character);
        let asked = self.interrupted_turn.as_ref().is_some_and(|(turn, _)| {
            matches!(turn, Interaction::CustomMessage(_) | Interaction::ChoiceMade { .. })
        });
        match character.outfit(style) {
            Some(outfit) if !chosen || asked => self.look.outfit = outfit,
            None if !chosen => return, // She still has to choose.
            _ => {}
        }
        *style = self.look.outfit.into();
    }

    /// Stores a reply and what the character learnt from the exchange.
    fn keep(&mut self, mut entry: ChatEntry, remember: &[String], forget: &[usize]) {
        self.wear_what_she_chose(&mut entry);
        self.record(entry);
        self.has_heard();
        for (i, listener) in std::mem::take(&mut self.present).into_iter().enumerate() {
            // The numbers to forget are from the main character's list.
            let forget = if i == 0 { forget } else { &[] };
            self.services.memory.update(listener, remember, forget);
        }
        if self.talk_game.as_ref().is_some_and(|game| game.finished) {
            self.talk_game = None;
        }
        let now = chrono::Local::now().naive_local();
        if self.services.keepsakes.away().is_some_and(|away| moments::has_left(away, now)) {
            self.services.keepsakes.set_away(None); // She has welcomed them back.
        }
        if self.interrupted_turn.as_ref().is_some_and(|(turn, _)| self.tells_news(turn)) {
            self.services.keepsakes.see_changes(changes::count());
        }
        let read = |(turn, _): &(Interaction, _)| matches!(turn, Interaction::Activity { .. });
        if self.interrupted_turn.as_ref().is_some_and(read) {
            self.poem_draft.clear();
        }
    }

    /// Starts playing `lines` from the first one.
    fn play_script(&mut self, lines: Vec<Line>) {
        self.script = lines;
        self.phase = Phase::Talking;
        self.line_index = 0;
        self.display_current_line();
    }

    /// Something went wrong: Monika explains, then everything resets.
    fn handle_error(&mut self, message: &str) {
        self.stage.place_center_large();
        self.guests.clear();
        self.look = self.dressed(Character::Monika);
        self.dialogue.set_speed(50.0);
        self.actions.clear();
        self.recovering_from_error = true;
        let user = self.config.user_name.clone();
        self.play_script(story::error(&user, message));
    }

    fn display_think(&mut self) {
        self.display_think_after("");
    }

    /// Shows `prefix` followed by the "thinking" dots, typed slowly over and over until
    /// something else is said.
    fn display_think_after(&mut self, prefix: &str) {
        self.dialogue.set_speed(2.0);
        self.dialogue.say_looping(prefix, "... ");
    }

    fn display_current_line(&mut self) {
        self.auto_timer = 0.0;
        let Some(line) = self.script.get(self.line_index).cloned() else {
            return;
        };
        self.end_aside(); // Her own face for this line.
        self.dialogue.say(&line.saying);
        if line.speaker.is_none()
            && self.pending_reply.is_none()
            && !self.script[self.line_index..].iter().any(|line| line.speaker.is_some())
        {
            self.dismiss_visitors(); // She has said her last words and left.
        }
        let newcomer = line.speaker.map(|speaker| self.dressed(speaker));
        let look = match line.speaker {
            Some(speaker) => {
                let known = self.guests.iter().position(|look| look.character == speaker);
                let i = known.unwrap_or_else(|| {
                    self.guests.extend(newcomer);
                    self.guests.len() - 1
                });
                &mut self.guests[i]
            }
            None => &mut self.look,
        };
        look.expression = line.expression;
        look.pose_left = line.pose_left;
        look.pose_right = line.pose_right;

        if self.config.enable_window_controls {
            self.stage.move_to(line.new_x, line.new_scale);
        }
    }

    fn advance(&mut self) {
        // The reply is still being written: wait for its next line instead of ending.
        if self.pending_reply.is_some()
            && self.phase == Phase::Talking
            && self.line_index + 1 >= self.script.len()
        {
            self.waiting_for_line = true;
            return;
        }

        self.line_index += 1;
        if self.line_index < self.script.len() {
            self.display_current_line();
            return;
        }

        // end of the script
        self.line_index = 0;
        if self.recovering_from_error {
            self.reset();
        } else if self.in_setup {
            self.setup_step += 1;
            self.show_setup_step();
        } else if self.in_disclaimer {
            self.finish_disclaimer();
        } else {
            self.end_turn();
        }
    }

    /// The character is done talking: over to the user.
    fn end_turn(&mut self) {
        self.dismiss_visitors();
        // The user's answer is next.
        self.services.ai.warm_up(crate::ai::services(&self.config));
        // Without suggestions there is still the text field.
        self.input_mode_switchable = !self.actions.is_empty();
        match self.config.input_mode {
            InputMode::Choice if self.input_mode_switchable => self.await_choice(false),
            _ => self.await_input(),
        }
    }

    /// Shows the AI's suggested actions as choice buttons. The textbox keeps the last line
    /// said (as in the game); with `show_prompt` it is re-displayed right away.
    fn await_choice(&mut self, show_prompt: bool) {
        let prompt = self
            .script
            .last()
            .map(|line| line.saying.clone())
            .unwrap_or_default();
        self.open_choice(
            ChoicePurpose::AiAction,
            self.actions.clone(),
            prompt,
            show_prompt,
        );
        self.phase = Phase::AwaitingChoice;
    }

    fn await_input(&mut self) {
        self.choice = None;
        self.chat_input.set_text(&std::mem::take(&mut self.draft));
        self.phase = Phase::AwaitingInput;
    }

    /// Re-displays whatever the current phase should show (e.g. after leaving settings).
    fn refresh_display(&mut self) {
        match self.phase {
            Phase::Idle => {
                self.dialogue.set_speed(50.0);
                self.dialogue.say("");
                self.input_mode_switchable = false;
            }
            Phase::Thinking => {
                self.display_think();
                self.input_mode_switchable = false;
            }
            Phase::Talking => {
                self.dialogue.set_speed(50.0);
                self.display_current_line();
                self.input_mode_switchable = false;
            }
            Phase::AwaitingChoice => {
                self.show_choice_prompt();
                let menu = self.choice.as_ref().map(|choice| choice.purpose);
                self.input_mode_switchable = menu == Some(ChoicePurpose::AiAction);
            }
            Phase::AwaitingInput => self.input_mode_switchable = !self.actions.is_empty(),
            Phase::AwaitingSettingsInput => {}
        }
    }

    fn show_main_menu(&mut self) {
        self.menu = Menu::Main;
        self.refresh_display();
    }

    fn show_popup(&mut self, message: &str, options: &[&str], kind: PopupKind) {
        // About what fits in the box; error messages from servers can be much longer.
        const MAX_CHARS: usize = 180;
        let mut message = message.to_string();
        if let Some((end, _)) = message.char_indices().nth(MAX_CHARS) {
            log::info!("Shortened a long message");
            message.truncate(end);
            message.push('…');
        }
        self.popup = Some(Popup {
            message,
            options: options.iter().map(|s| s.to_string()).collect(),
            kind,
        });
    }

    /// The volume (0–100) to play UI sounds at, or `None` if they are off.
    pub fn ui_sound_volume(&self) -> Option<u32> {
        self.config.ui_sounds.then_some(self.config.sound_volume)
    }

    /// The volume (0-100) of the piano, which is there to be heard even without UI sounds.
    pub fn note_volume(&self) -> u32 {
        self.config.sound_volume
    }

    /// The shell reports where the mouse is over the window, if it is.
    pub fn set_pointer(&mut self, pointer: Option<(f32, f32)>) {
        self.pointer = pointer;
    }

    /// Shows `message` in a popup (for things the shell finds out, like a failed update).
    pub fn notify(&mut self, message: &str) {
        self.show_message(message);
    }

    /// Opens `url` in the browser, or says where to go if that fails.
    pub(super) fn open_link(&mut self, url: &str) {
        if let Err(e) = services::open_url(url) {
            log::warn!("Failed to open browser: {e}");
            self.show_message(&format!(
                "Failed to open web browser. Please visit {url} manually."
            ));
        }
    }

    fn show_message(&mut self, message: &str) {
        self.show_popup(message, &["OK"], PopupKind::Message);
    }

    /// Restarts the conversation (keeps history).
    fn reset(&mut self) {
        self.pending_reply = None; // cancels any in-flight request
        self.waiting_for_line = false;
        self.script.clear();
        self.actions.clear();
        self.line_index = 0;
        // After an error the message that caused it goes back in the text field.
        if !std::mem::take(&mut self.recovering_from_error) {
            self.draft.clear();
        }
        self.known_song = None;
        self.end_aside();
        self.text_input = None;
        self.choice = None;
        if let Some(game) = self.game.take() {
            self.close_piano(game.paused_music);
        }
        self.talk_game = None;
        self.study = None;
        self.guests.clear();

        self.dialogue.clear();
        self.look = self.dressed(self.config.character);
        self.stage.reset();
        self.phase = Phase::Idle;
        self.show_main_menu();

        // greet again on the next tick
        self.needs_awake = true;
    }

    /// Restarts the conversation and forgets the history.
    fn reset_fully(&mut self) {
        self.services.history.clear_channel(self.config.character);
        self.reset();
    }

    fn set_character(&mut self, character: Character, warn_about_preset: bool) {
        self.config.character = character;
        self.config.group.retain(|c| *c != character);
        if !character.supports_preset(&self.config.behaviour_preset) {
            if warn_about_preset {
                self.show_message(&format!(
                    "Current behaviour preset '{}' is not supported by the new character. \
                     Reverting to default preset.",
                    self.config.behaviour_preset
                ));
            }
            self.config.behaviour_preset = "default".into();
        }
        self.update_presence(true);
    }

    fn update_presence(&mut self, restart_timer: bool) {
        if restart_timer {
            self.presence_start = now_unix();
        }
        let state = self.config.rpc_enable.then(|| PresenceState {
            status: if self.config.rpc_display_current_character {
                format!("Hanging out with {}!", self.config.character)
            } else {
                "Hanging out with the club!".to_string()
            },
            start_time: self.presence_start,
        });
        self.services.presence.set(state);
    }

    fn save_config(&self) {
        self.services.config_store.save(&self.config);
    }

    /// The "Close" button.
    fn close(&mut self) {
        if self.config.run_in_background {
            self.commands.push(ShellCommand::HideWindow);
            return;
        }
        if !self.in_setup {
            self.save_config();
            let action =
                crate::ai::describe_close(self.config.display_user_name(), self.config.character);
            self.services
                .history
                .append(self.config.character, ChatEntry::user_action(action));
        }
        self.commands.push(ShellCommand::Quit);
    }
}

/// Whether the user is there and not busy with something full screen.
fn user_is_free() -> bool {
    cfg!(test) || crate::paths::is_isolated() || crate::platform::user_is_free()
}

fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}

#[cfg(test)]
pub(super) mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::history::JsonHistoryRepository;
    use crate::secrets::testing::MemorySecrets;

    /// Fails every request like an image model that is down. Reports each request body.
    fn failing_server() -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/responses", listener.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let _ = tx.send(String::from_utf8(body).unwrap());
                let body = r#"{"error":{"message":"screening unavailable","code":503}}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 503 Down\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (url, rx)
    }

    pub(super) fn controller(dir: &std::path::Path, endpoint: String) -> Controller {
        let config_store = ConfigStore::with_secrets(
            dir.join("config.json"),
            Box::new(MemorySecrets::default()),
            Box::new(MemorySecrets::default()),
            Box::new(MemorySecrets::default()),
        );
        config_store.save(&Config {
            api: ApiProvider::Custom,
            custom_endpoint: endpoint,
            disclaimer_shown: true,
            check_updates_on_start: false,
            music_enabled: false,
            rpc_enable: false,
            character: Character::Yuri,
            ..Config::default()
        });
        let waker: Waker = Arc::new(|| {});
        let services = Services {
            config_store,
            history: Box::new(JsonHistoryRepository::open(dir.join("history.json"))),
            memory: MemoryStore::open(dir.join("memories.json")),
            keepsakes: Keepsakes::open(dir.join("keepsakes.json")),
            ai: AiClient::new(waker.clone()).unwrap(),
            presence: PresenceService::new(),
            now_playing: NowPlaying::default(),
            updater: Updater::new(dir.join("updater.exe"), dir.to_path_buf()),
            assets: dir.join("assets"),
            data: dir.join("data"),
            music: MusicPlayer::new(None, dir),
            waker,
        };
        let mut controller = Controller::new(
            services,
            Area {
                left: 0,
                top: 0,
                width: 1920,
                height: 1040,
            },
        );
        controller.needs_awake = false; // No greeting: the tests start mid-conversation.
        controller.script = vec![Line::new("\"So, that book...\"", "a", "1", "1")];
        controller.actions = vec!["Tell me more".into()];
        controller.phase = Phase::AwaitingInput;
        controller
    }

    fn wait_for_reply(controller: &mut Controller) {
        let start = Instant::now();
        while controller.pending_reply.is_some() {
            assert!(start.elapsed() < Duration::from_secs(30), "no answer");
            std::thread::sleep(Duration::from_millis(10));
            controller.tick(0.01);
        }
    }

    #[test]
    fn she_only_changes_when_asked_after_dressing() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), "http://127.0.0.1:1".into());
        let said = Interaction::CustomMessage("Hi".into());
        let mut turn = |interaction: Interaction, style: &str| {
            let json = format!(
                r#"{{"interactions":[{{"saying":"Hello.","expression":"a","pose":"neutral"}}],"actions":[]{style}}}"#
            );
            c.present = vec![Character::Yuri, Character::Monika];
            c.interrupted_turn = Some((interaction, Vec::new()));
            c.on_reply(Ok(crate::ai::response::parse_reply(&json, Character::Yuri).unwrap()));
            (c.look.outfit, c.dressed(Character::Yuri).outfit, c.dressed(Character::Monika).outfit)
        };
        let monika = Character::Monika.usual_outfit(chrono::Local::now().naive_local());
        let wears = |outfit| (outfit, outfit, monika); // What the host wears isn't the listener's.
        assert_eq!(turn(Interaction::Click, ""), wears("normal"));
        assert_eq!(turn(Interaction::Click, r#","style":"winter_coat""#), wears("winter_coat"));
        assert_eq!(turn(Interaction::Click, r#","style":"casual""#), wears("winter_coat"));
        assert_eq!(turn(said, r#","style":"casual""#), wears("casual"));
        assert_eq!(turn(Interaction::Click, ""), wears("casual"));
        // Also after a restart.
        drop(c);
        assert_eq!(controller(dir.path(), "http://127.0.0.1:1".into()).look.outfit, "casual");
    }

    #[test]
    fn a_failure_nobody_asked_for_keeps_the_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let (url, _requests) = failing_server();
        let mut c = controller(dir.path(), url);

        // Nobody asked for this turn, so nobody hears about it failing.
        c.begin_think(Interaction::ReachOut);
        wait_for_reply(&mut c);
        assert!(c.popup.is_none());
        assert_eq!(c.phase, Phase::AwaitingInput);
        assert_eq!(c.look.character, Character::Yuri, "Monika doesn't take over");
        assert_eq!((c.script.len(), c.actions.len()), (1, 1));
        assert!(!c.recovering_from_error && !c.needs_awake);

        // An ordinary message that really fails still gets the error story.
        c.begin_think(Interaction::Click);
        wait_for_reply(&mut c);
        assert!(c.recovering_from_error);
    }

    #[test]
    fn a_message_nobody_has_room_for_is_given_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.begin_think(Interaction::CustomMessage("Hi there".into()));
        c.pending_reply = None;
        c.on_reply(Err(AiError::Stalled));
        // She covers for it in character, then the message is there to send again.
        assert_eq!((c.phase, c.script.len()), (Phase::Talking, 1));
        assert_eq!(c.look.character, Character::Yuri);
        assert!(c.popup.is_none() && !c.recovering_from_error);
        c.click();
        c.click();
        assert_eq!(c.phase, Phase::AwaitingInput);
        assert_eq!(c.chat_input.text(), "Hi there");
        assert!(c.services.history.entries(Character::Yuri).is_empty());

        // The greeting too: a click tries again.
        c.reset();
        c.needs_awake = false;
        c.begin_think(Interaction::WindowOpen);
        c.pending_reply = None;
        c.on_reply(Err(AiError::Stalled));
        c.click();
        c.click();
        assert_eq!(c.phase, Phase::AwaitingInput, "the text field opens either way");
        assert!(!c.input_mode_switchable, "there is nothing to choose from");
    }

    /// Makes it time for her to speak up.
    fn long_silence(c: &mut Controller) {
        let ago = |seconds| Instant::now().checked_sub(Duration::from_secs(seconds)).unwrap();
        c.last_activity = ago(200);
        c.reach_out_at = ago(1);
    }

    #[test]
    fn speaks_up_on_her_own_unless_quiet() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.tick(0.0);
        assert_eq!(c.phase, Phase::AwaitingInput, "not yet");

        long_silence(&mut c);
        c.press(ButtonAction::ToggleQuiet);
        c.tick(0.0);
        assert_eq!(c.phase, Phase::AwaitingInput, "quiet");
        c.press(ButtonAction::ToggleQuiet);
        c.chat_input.set_text("I was about to");
        c.tick(0.0);
        assert_eq!(c.phase, Phase::AwaitingInput, "the user is typing");

        // Her last line may still be on screen, and the window hidden.
        c.chat_input.set_text("");
        c.phase = Phase::Talking;
        c.line_index = 0;
        c.set_window_visible(false);
        long_silence(&mut c);
        c.tick(0.0);
        assert_eq!((c.phase, c.unanswered), (Phase::Thinking, 1));
        assert!(c.reach_out_at > Instant::now() + Duration::from_secs(39 * 60), "less often");
        assert!(c.take_commands().is_empty(), "she has nothing to say yet");
        c.pending_reply = None;
        let json = r#"{"interactions":[{"saying":"Hm."}],"actions":[]}"#;
        c.on_reply(Ok(crate::ai::response::parse_reply(json, Character::Yuri).unwrap()));
        assert_eq!(c.take_commands(), [ShellCommand::ShowWindow]);

        // It fails: nobody notices, and an unread line is still there.
        c.set_window_visible(true);
        c.begin_think(Interaction::ReachOut);
        c.pending_reply = None;
        c.on_reply(Err(AiError::Unparseable));
        assert_eq!((c.phase, c.dialogue.visible()), (Phase::Talking, "Hm."));
        assert!(c.popup.is_none());

        // Closed while she was still thinking of something: she stays away.
        c.begin_think(Interaction::ReachOut);
        c.set_window_visible(false);
        assert!(c.pending_reply.is_none() && c.take_commands().is_empty());
        c.begin_think(Interaction::Click);
        assert_eq!(c.unanswered, 0);
    }

    #[test]
    fn nothing_typed_or_said_is_lost() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let entries = |c: &Controller| c.services.history.entries(Character::Yuri).len();

        // An error that won't pass: the message is back in the field after the reset.
        c.begin_think(Interaction::CustomMessage("Hello there".into()));
        c.pending_reply = None;
        c.on_reply(Err(AiError::Api("[code 401]".into())));
        assert!(c.recovering_from_error);
        assert_eq!(entries(&c), 0, "the unanswered message is taken back");
        c.reset();
        assert_eq!(c.draft, "Hello there");
        c.reset();
        assert_eq!(c.draft, "", "but not for good");

        // Starting over asks first.
        c.needs_awake = false;
        let hello = ChatEntry::user_action("Hello");
        c.services.history.append(Character::Yuri, hello);
        c.press(ButtonAction::Reset);
        c.answer_popup(1);
        assert_eq!(entries(&c), 1);

        // Setting the app up again keeps the conversations.
        c.in_setup = true;
        c.skip_setup();
        assert_eq!(entries(&c), 1);

        c.press(ButtonAction::Reset);
        c.answer_popup(0);
        assert_eq!(entries(&c), 0);
    }

    #[test]
    fn a_failed_check_does_not_strand_the_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.begin_think(Interaction::Click);
        let target = super::api_check::CheckTarget::Model;
        c.answer_failed_check(FailedCheck { target, value: "x".into(), unknown: false }, 0);
        assert_eq!(c.phase, Phase::AwaitingSettingsInput);
        assert!(matches!(c.menu, Menu::Settings(_)), "the conversation waits meanwhile");
        c.cancel_input();
        assert!(c.phase == Phase::Thinking && c.pending_reply.is_some());
    }

    #[test]
    fn a_failed_visit_is_not_the_users_fault() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.unanswered = 1;
        c.visit_at = Instant::now() + Duration::from_secs(120 * 60);
        c.begin_think(Interaction::Visit(Character::Sayori));
        c.pending_reply = None;
        c.on_reply(Err(AiError::Stalled));
        assert_eq!(c.unanswered, 0);
        assert!(c.visit_at <= Instant::now() + Duration::from_secs(60 * 60));
    }

    #[test]
    fn nothing_moves_behind_a_popup() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.begin_think(Interaction::Click);
        assert!(c.is_animating());
        c.show_message("Hello");
        assert!(!c.is_animating());
        c.popup = None;
        assert!(c.is_animating());
    }

    #[test]
    fn chatting_does_not_put_visitors_off() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let ago = |seconds| Instant::now().checked_sub(Duration::from_secs(seconds)).unwrap();
        let is_visit = |c: &Controller| {
            matches!(c.interrupted_turn, Some((Interaction::Visit(_), _)))
        };
        c.visit_at = ago(1);
        c.begin_think(Interaction::Click);
        c.pending_reply = None;
        c.phase = Phase::AwaitingInput;
        c.tick(0.0);
        assert!(!is_visit(&c), "the reply has only just come");

        c.last_activity = ago(60);
        c.tick(0.0);
        assert!(is_visit(&c));
        assert!(c.visit_at > Instant::now() + Duration::from_secs(59 * 60), "less often");
        c.begin_think(Interaction::Click);
        assert!(c.visit_at <= Instant::now() + Duration::from_secs(60 * 60), "the user is back");
    }

    #[test]
    fn a_visitor_comes_and_goes() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        assert_ne!(c.random_visit(), Interaction::Visit(Character::Yuri));
        c.begin_think(Interaction::Visit(Character::Natsuki));
        c.pending_reply = None;
        let json = r#"{"interactions":[
            {"speaker":"Yuri","saying":"Oh?","expression":"nervous","pose":"neutral"},
            {"speaker":"Natsuki","saying":"Hey!","expression":"joyful","pose":"neutral"},
            {"speaker":"Yuri","saying":"H-hello.","expression":"smile","pose":"neutral"},
            {"speaker":"Natsuki","saying":"Bye!","expression":"joyful","pose":"neutral"},
            {"speaker":"Yuri","saying":"She left.","expression":"smile","pose":"neutral"}],
            "actions":["Wave"]}"#;
        c.on_reply(Ok(crate::ai::response::parse_reply(json, Character::Yuri).unwrap()));
        let mut seen = Vec::new();
        while c.phase == Phase::Talking {
            seen.push(c.guests().first().map(|g| (g.character, c.has_the_word(g.character))));
            c.dialogue.finish();
            c.dialogue.tick(0.0);
            c.advance();
        }
        let natsuki = |speaks| Some((Character::Natsuki, speaks));
        assert_eq!(seen, [None, natsuki(true), natsuki(false), natsuki(true), None]);
        assert_eq!(c.look.character, Character::Yuri);
        assert!(c.guests().is_empty() && c.phase == Phase::AwaitingInput);
    }

    #[test]
    fn a_group_stays_together() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let here = |c: &Controller| c.guests().iter().map(|g| g.character).collect::<Vec<_>>();
        c.press(ButtonAction::ToggleMore);
        assert!(c.buttons().iter().any(|b| b.label == "Group"));
        c.press(ButtonAction::Open(SettingsPage::Group));
        assert!(!c.buttons().iter().any(|b| b.action == ButtonAction::CallGroup && b.enabled));
        c.press(ButtonAction::ToggleGroupMember(Character::Natsuki));
        c.press(ButtonAction::ToggleGroupMember(Character::Monika));
        c.press(ButtonAction::CallGroup);
        assert_eq!((c.phase, c.menu), (Phase::Thinking, Menu::Main));
        assert!(!c.more_open);
        assert_eq!(here(&c), [Character::Natsuki, Character::Monika]);

        c.pending_reply = None;
        let json = r#"{"interactions":[
            {"speaker":"Monika","saying":"Hi!","expression":"joyful","pose":"neutral"},
            {"speaker":"Yuri","saying":"Oh?","expression":"nervous","pose":"neutral"}],
            "actions":["Hello, everyone!"]}"#;
        c.on_reply(Ok(crate::ai::response::parse_reply(json, Character::Yuri).unwrap()));
        assert!(c.has_the_word(Character::Monika) && !c.has_the_word(Character::Yuri));
        c.advance();
        assert!(c.has_the_word(Character::Yuri) && !c.has_the_word(Character::Natsuki));
        c.advance();
        assert_eq!(c.phase, Phase::AwaitingInput);
        assert_eq!(here(&c).len(), 2, "they stay for the answer");

        // Nobody is in a group with herself, and it is still there after a restart.
        c.press(ButtonAction::SwitchCharacter(Character::Monika));
        assert_eq!(c.config.group, [Character::Natsuki]);
        assert_eq!(c.services.config_store.load().group, [Character::Natsuki]);
        c.press(ButtonAction::ToggleGroupMember(Character::Natsuki));
        assert!(here(&c).is_empty());
    }

    #[test]
    fn a_group_plays_together_in_a_larger_window() {
        let dir = tempfile::tempdir().unwrap();
        let (url, requests) = failing_server();
        let mut c = controller(dir.path(), url);
        let alone = *c.stage();
        c.config.group = vec![Character::Natsuki, Character::Monika, Character::Sayori];
        c.press(ButtonAction::Do(play::Activities::Games));
        pick(&mut c, "Truth or Dare");
        let sent = requests.recv().unwrap();
        assert!(sent.contains("Natsuki, Monika and Sayori play as well"));
        answer(&mut c, r#"{"interactions":[{"speaker":"Yuri","saying":"Truth or dare?"}]}"#);
        c.press(ButtonAction::StopActivity);
        c.dialogue.finish();
        c.tick(0.0);
        assert!(c.stage().width() > alone.width() && c.stage().size == alone.size);

        c.press(ButtonAction::Do(play::Activities::Games));
        pick(&mut c, "NOU");
        pick(&mut c, "Everyone");
        for _ in 0..20_000 {
            let board = c.board().unwrap();
            if board.result().is_some() {
                break;
            }
            // Whoever did something last is the one to see, and nobody else's words are left.
            let (who, spots) = (board.who().unwrap(), board.spots());
            assert!(c.has_the_word(who) && c.people().len() == 4);
            let said = c.dialogue().visible().lines().nth(1).map(String::from);
            assert!(said.is_none_or(|said| said.starts_with(who.name())));
            match spots.as_slice() {
                [] => c.tick(0.6),
                spots => c.click_board(spots[crate::util::random_below(spots.len() as u64) as usize].1),
            }
        }
        c.press(ButtonAction::StopActivity);
        let sent = requests.recv().unwrap();
        assert!(sent.contains("have just finished a game of NOU") && sent.contains("cards left"));
        answer(&mut c, r#"{"interactions":[{"speaker":"Sayori","saying":"Again!"}]}"#);

        c.press(ButtonAction::ToggleGroupMember(Character::Natsuki));
        c.press(ButtonAction::ToggleGroupMember(Character::Sayori));
        // Whoever only dropped by doesn't stay for a game.
        c.press(ButtonAction::BackToMain);
        c.guests.push(Look::new(Character::Sayori));
        c.phase = Phase::AwaitingInput;
        c.press(ButtonAction::Do(play::Activities::Games));
        pick(&mut c, "Hangman");
        pick(&mut c, "Everyone");
        assert!(c.guests().iter().all(|look| look.character == Character::Monika));
        c.press(ButtonAction::StopActivity);

        c.press(ButtonAction::ToggleGroupMember(Character::Monika));
        assert!(c.is_animating() || c.stage().width() > alone.width());
        for _ in 0..200 {
            c.tick(0.016);
        }
        assert_eq!(*c.stage(), alone);
    }

    fn answer(c: &mut Controller, json: &str) {
        c.pending_reply = None;
        c.on_reply(Ok(crate::ai::response::parse_reply(json, c.config.character).unwrap()));
    }

    fn pick(c: &mut Controller, option: &str) {
        let options = &c.choices().expect("a menu").options;
        let index = options.iter().position(|o| o == option).expect(option);
        c.pick_choice(index);
    }

    #[test]
    fn the_user_writes_a_poem_and_she_reads_it() {
        let dir = tempfile::tempdir().unwrap();
        let (url, requests) = failing_server();
        let mut c = controller(dir.path(), url);
        let poem = ButtonAction::Do(play::Activities::Poem);

        c.press(poem);
        pick(&mut c, "Never mind");
        assert!(c.phase == Phase::AwaitingInput && c.can_start_turn());

        c.press(poem);
        pick(&mut c, "Pick words");
        assert!(!c.can_start_turn() && c.phase == Phase::Idle);
        c.click();
        assert_eq!(c.phase, Phase::Idle, "a click beside a word does nothing");
        for _ in 0..20 {
            c.click_board(0);
        }
        assert!(c.game.is_some(), "the last sticker still hops");
        c.tick(1.0);
        assert!(c.game.is_none() && c.phase == Phase::Thinking);
        let sent = requests.recv().unwrap();
        assert!(sent.contains("wrote a poem for the club") && sent.contains("Yuri reads it"));

        // One of the user's own isn't lost if nobody can read it.
        wait_for_reply(&mut c);
        c.reset();
        c.needs_awake = false;
        c.press(poem);
        pick(&mut c, "Write it myself");
        c.edit(crate::text_edit::EditCommand::Insert("Rain / on glass".into()));
        c.submit_input();
        assert!(requests.recv().unwrap().contains("Rain"));
        c.pending_reply = None;
        c.on_reply(Err(AiError::Stalled));
        assert_eq!(c.poem_draft, "Rain / on glass");
        c.begin_think(Interaction::Activity { text: "x".into(), brief: true });
        answer(&mut c, r#"{"interactions":[{"saying":"Oh."}]}"#);
        assert_eq!(c.poem_draft, "");
    }

    #[test]
    fn games_and_studying_hold_the_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let has = |c: &Controller, label: &str| c.buttons().iter().any(|b| b.label == label);
        c.press(ButtonAction::Do(play::Activities::Games));
        pick(&mut c, "Chess");
        pick(&mut c, "Play a game");
        assert!(!has(&c, "PGN") && !has(&c, "Take back"));
        // Two moves of the user's, whatever she answers.
        for square in [8, 16, 15, 23] {
            c.click_board(square);
            while c.board().is_some_and(|b| b.is_moving()) {
                std::thread::sleep(Duration::from_millis(2));
                c.tick(0.05);
            }
        }
        assert!(has(&c, "PGN") && has(&c, "Take back"));
        let saved = c.take_commands().into_iter().filter_map(|command| match command {
            ShellCommand::SaveGame(record) => Some(record),
            _ => None,
        });
        let saved: Vec<_> = saved.collect();
        assert_eq!(saved.len(), 1, "saved after every move, once there are four");
        assert!(saved[0].name.ends_with(" vs Yuri.pgn") && saved[0].text.contains("1. a3 "));
        c.press(ButtonAction::StopActivity);
        assert_eq!(c.look.expression, Look::new(Character::Yuri).expression);

        c.press(ButtonAction::Do(play::Activities::Games));
        pick(&mut c, "Pong");
        c.click_board(0);
        assert!(c.holds_pointer().is_some() && c.is_animating());
        c.notify("Something else.");
        assert!(c.holds_pointer().is_none(), "a popup has to be reachable");
        c.answer_popup(0);
        assert!(c.holds_pointer().is_some());
        c.pause_board();
        assert!(c.holds_pointer().is_none() && !c.is_animating());
        c.click_board(0);
        c.press(ButtonAction::StopActivity);
        assert!(c.holds_pointer().is_none());

        for game in ["Chess", "Pong", "Hangman", "NOU", "Piano"] {
            c.press(ButtonAction::Do(play::Activities::Games));
            pick(&mut c, game);
            if game == "Chess" {
                pick(&mut c, "Play a game");
            }
            long_silence(&mut c);
            c.tick(0.02);
            assert!(c.board().is_some() && c.phase == Phase::Idle, "{game}");
            assert!(has(&c, "Stop") && !has(&c, "Settings"));
            c.press(ButtonAction::StopActivity);
            assert_eq!(c.phase, Phase::AwaitingInput, "nothing to say about an unfinished game");
        }

        c.press(ButtonAction::Do(play::Activities::Games));
        pick(&mut c, "Piano");
        assert!(!has(&c, "Play for me"), "Yuri doesn't play");
        c.config.character = Character::Monika;
        assert!(has(&c, "Play for me"));
        c.press(ButtonAction::Perform);
        assert!(c.is_animating() && c.dialogue.visible().starts_with("Monika plays "));
        c.config.character = Character::Yuri;
        c.take_commands();
        c.type_in_game("asdfghjk");
        assert_eq!(c.take_commands().len(), 8);
        c.press(ButtonAction::StopActivity);
        assert_eq!(c.phase, Phase::Thinking);
        answer(&mut c, r#"{"interactions":[{"saying":"Lovely."}]}"#);
        c.dialogue.finish();
        c.advance();

        c.press(ButtonAction::Do(play::Activities::Study));
        pick(&mut c, "25 minutes");
        c.tick(0.0);
        assert!(c.dialogue.visible().contains("25:00") || c.dialogue.visible().contains("24:5"));
        long_silence(&mut c);
        c.tick(0.0);
        assert!(c.is_studying() && c.phase == Phase::Idle, "she keeps quiet");
        c.end_study_now();
        c.tick(0.0);
        assert!(!c.is_studying() && c.phase == Phase::Thinking);
    }

    #[test]
    fn she_lets_the_user_go_and_welcomes_them_back() {
        let dir = tempfile::tempdir().unwrap();
        let (url, requests) = failing_server();
        let mut c = controller(dir.path(), url);
        let reply = r#"{"interactions":[{"saying":"Sleep well."}]}"#;
        c.press(ButtonAction::Do(play::Activities::Off));
        pick(&mut c, "Sleep");
        assert!(requests.recv().unwrap().contains("is off to sleep and says goodbye"));
        answer(&mut c, reply);
        assert!(!c.may_speak_up(), "she keeps quiet");
        c.begin_think(Interaction::CustomMessage("Good night".into()));
        assert!(requests.recv().unwrap().contains("about to leave to sleep"));
        answer(&mut c, reply);
        assert!(!c.may_speak_up());

        // The next morning.
        let mut away = c.services.keepsakes.away().unwrap().clone();
        away.since -= chrono::TimeDelta::minutes(485);
        c.services.keepsakes.set_away(Some(away));
        c.begin_think(Interaction::CustomMessage("Morning!".into()));
        assert!(requests.recv().unwrap().contains("8 h 05 min ago"));
        answer(&mut c, reply);
        assert!(c.may_speak_up() && c.services.keepsakes.away().is_none());
    }

    #[test]
    fn monika_hears_of_changes_once_and_old_moments_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let (url, requests) = failing_server();
        let mut c = controller(dir.path(), url);
        assert_eq!(c.services.keepsakes.changes_seen(), Some(changes::count()), "new to her");
        c.config.character = Character::Monika;
        c.services.keepsakes.see_changes(changes::count() - 1);
        let say = |text: &str| Interaction::CustomMessage(text.into());
        c.services.history.append(Character::Monika, ChatEntry::user_action("Max: \"My sister Clara plays the cello\""));
        for i in 0..60 {
            c.services.history.append(Character::Monika, ChatEntry::user_action(format!("Max: \"Day {i} was fine\"")));
        }
        c.begin_think(say("Clara has a concert with her cello"));
        let sent = requests.recv().unwrap();
        assert!(!sent.contains("she noticed it herself") && sent.contains("reminds Monika of earlier moments"));
        answer(&mut c, r#"{"interactions":[{"saying":"Lovely."}]}"#);
        c.begin_think(Interaction::WindowOpen);
        assert!(requests.recv().unwrap().contains("she noticed it herself"));
        answer(&mut c, r#"{"interactions":[{"saying":"I felt that."}]}"#);
        c.begin_think(Interaction::WindowOpen);
        let sent = requests.recv().unwrap();
        assert!(!sent.contains("she noticed it herself") && sent.contains("aware of the program she lives in"));
        c.config.character = Character::Yuri;
        c.begin_think(say("Hello"));
        assert!(!requests.recv().unwrap().contains("aware of the program she lives in"), "only Monika knows");
    }

    #[test]
    fn the_user_picks_whom_to_play_in_a_group() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.config.group = vec![Character::Natsuki, Character::Monika];
        c.guests = c.config.group.iter().map(|who| Look::new(*who)).collect();
        let games = ButtonAction::Do(play::Activities::Games);
        c.press(games);
        pick(&mut c, "Chess");
        pick(&mut c, "Play a game");
        assert_eq!(c.choices().unwrap().options, ["Yuri", "Natsuki", "Monika", "Never mind"]);
        pick(&mut c, "Never mind");
        assert!(c.game.is_none() && c.phase == Phase::AwaitingInput);
        c.press(games);
        pick(&mut c, "Chess");
        pick(&mut c, "Play a game");
        pick(&mut c, "Natsuki");
        assert!(c.has_the_word(Character::Natsuki) && !c.has_the_word(Character::Yuri));
        c.press(ButtonAction::RestartGame);
        assert_eq!(c.game.as_ref().unwrap().who(), Some(Character::Natsuki));
        c.press(ButtonAction::StopActivity);
        c.press(games);
        pick(&mut c, "NOU");
        assert_eq!(c.choices().unwrap().options[0], "Everyone");
        pick(&mut c, "Monika");
        assert_eq!(c.game.as_ref().unwrap().who(), Some(Character::Monika));
        c.press(ButtonAction::StopActivity);
        assert!(c.game.is_none() && c.guests.len() == 2);
    }

    #[test]
    fn the_user_watches_two_of_them() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let games = ButtonAction::Do(play::Activities::Games);
        c.press(games);
        pick(&mut c, "Chess");
        pick(&mut c, "Watch two of them play");
        pick(&mut c, "Monika");
        assert_eq!(c.choices().unwrap().options, ["Yuri", "Natsuki", "Sayori", "Never mind"]);
        pick(&mut c, "Yuri");
        // Yuri lives here and Monika comes over: both are to be seen.
        let here = |c: &Controller| c.people().iter().map(|(look, _)| look.character).collect::<Vec<_>>();
        assert_eq!(here(&c).len(), 2);
        assert!(c.dialogue.visible().contains("Monika is thinking, with white"));
        assert!(c.buttons().iter().all(|b| !["Resign", "Offer draw", "Take back", "Scores"].contains(&&*b.label)));
        c.press(ButtonAction::RestartGame);
        assert!(c.dialogue.visible().contains("Yuri is thinking, with white"));
        c.press(ButtonAction::StopActivity);
        assert_eq!(here(&c), [Character::Yuri]);
        c.press(games);
        pick(&mut c, "Chess");
        pick(&mut c, "Watch two of them play");
        pick(&mut c, "Sayori");
        pick(&mut c, "Never mind");
        assert!(c.game.is_none() && c.phase == Phase::AwaitingInput);
    }

    #[test]
    fn a_championship_is_resigned_adjourned_and_won() {
        let dir = tempfile::tempdir().unwrap();
        let (url, requests) = failing_server();
        let mut c = controller(dir.path(), url);
        let has = |c: &Controller, label: &str| c.buttons().iter().any(|b| b.label == label && b.enabled);
        let games = ButtonAction::Do(play::Activities::Games);
        let play = |c: &mut Controller, squares: &[usize]| {
            for square in squares {
                c.click_board(*square);
                while c.board().is_some_and(|b| b.is_moving()) {
                    std::thread::sleep(Duration::from_millis(2));
                    c.tick(0.05);
                }
            }
        };
        c.press(games);
        pick(&mut c, "Chess");
        pick(&mut c, "Championship");
        assert!(c.dialogue.visible().contains("Candidates, match 1 of 3"), "{}", c.dialogue.visible());
        // Sayori comes over to play it.
        assert_eq!(c.people()[0].0.character, Character::Sayori);
        assert!(!has(&c, "New game") && !has(&c, "Resign"));
        play(&mut c, &[8, 16, 15, 23]);
        assert!(has(&c, "Resign") && has(&c, "Offer draw") && !has(&c, "Take back"));
        c.press(ButtonAction::StopActivity);
        assert!(c.popup.is_some() && c.guests.is_empty(), "adjourned");
        c.answer_popup(0);

        // The same game goes on, even after a restart of the program.
        drop(c);
        let (url, _) = failing_server();
        let mut c = controller(dir.path(), url);
        c.press(games);
        pick(&mut c, "Chess");
        pick(&mut c, "Championship");
        assert!(c.dialogue.visible().contains("adjourned game goes on") && has(&c, "Resign"));
        c.press(ButtonAction::Resign);
        c.answer_popup(1);
        assert!(has(&c, "Resign"), "thought better of it");
        c.press(ButtonAction::Resign);
        c.answer_popup(0);
        assert!(c.dialogue.visible().contains("You resign. Sayori wins. The match against Sayori: 0:1."));
        assert_eq!(c.services.keepsakes.rivalry(Character::Sayori).unwrap().her, 1);
        assert!(has(&c, "Next game") && has(&c, "Done"));
        c.press(ButtonAction::ToggleScores);
        let shown = format!("{:?}", c.board_shapes());
        assert!(shown.contains("Candidates 1") && c.board_spots().is_empty() && has(&c, "Board"));
        c.press(ButtonAction::ToggleScores);
        assert!(c.board_spots().len() == 64);
        c.press(ButtonAction::RestartGame);
        // Black this time, and the match is lost.
        while c.board().is_some_and(|b| b.is_moving()) {
            std::thread::sleep(Duration::from_millis(2));
            c.tick(0.05);
        }
        play(&mut c, &[48, 40]);
        c.press(ButtonAction::Resign);
        c.answer_popup(0);
        assert!(c.dialogue.visible().contains("you are out") && !has(&c, "Next game"));
        drop(requests);
        c.press(ButtonAction::StopActivity);
        assert!(c.game.is_none() && c.phase == Phase::Thinking);
        // The scoreboard keeps it until the next one begins.
        let mut championship = c.services.keepsakes.championship().clone();
        assert_ne!(championship, Default::default());
        championship.begin();
        assert_eq!(championship, Default::default());
    }

    #[test]
    fn a_rematch_starts_with_the_score() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        for id in 0..3 {
            c.services.keepsakes.add_match(Character::Yuri, crate::games::Match {
                id: id.to_string(),
                user_won: Some(false),
                first: "e4".into(),
                slips: vec!["left a knight where it could be taken".into()],
            });
        }
        c.press(ButtonAction::Do(play::Activities::Games));
        pick(&mut c, "Chess");
        pick(&mut c, "Play a game");
        let said = c.dialogue.visible().to_string();
        assert!(said.contains("You 0, Yuri 3") && said.contains("watch your knights"), "{said}");
    }

    #[test]
    fn talking_games_end_by_themselves() {
        let dir = tempfile::tempdir().unwrap();
        let (url, requests) = failing_server();
        let mut c = controller(dir.path(), url);
        c.press(ButtonAction::Do(play::Activities::Games));
        pick(&mut c, "20 Questions");
        assert!(requests.recv().unwrap().contains("thought of: "));
        answer(&mut c, r#"{"interactions":[{"saying":"Ask away."}]}"#);
        let kept = c.services.history.entries(Character::Yuri);
        assert!(!format!("{kept:?}").contains("thought of: "), "the word isn't in the history");
        for i in 0..20 {
            assert!(c.talk_game.is_some(), "{i}");
            c.begin_think(Interaction::CustomMessage("Hm?".into()));
            answer(&mut c, r#"{"interactions":[{"saying":"No."}]}"#);
        }
        assert!(c.talk_game.is_none());
    }

    #[test]
    fn a_group_remembers_together() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.config.group = vec![Character::Natsuki];
        let said = |c: &Controller, who| match c.services.history.entries(who).last() {
            Some(ChatEntry::CharacterResponse { sayings, .. }) => sayings.clone(),
            other => panic!("{other:?}"),
        };
        c.begin_think(Interaction::CustomMessage("Tea?".into()));
        answer(&mut c, r#"{"interactions":[{"speaker":"Yuri","saying":"\"Please.\""},
            {"speaker":"Natsuki","saying":"\"Ew.\""}],"remember":["Likes tea."]}"#);
        assert_eq!(said(&c, Character::Yuri), ["\"Please.\"", "Natsuki says: \"Ew.\""]);
        assert_eq!(said(&c, Character::Natsuki), ["Yuri says: \"Please.\"", "\"Ew.\""]);
        assert!(c.services.history.entries(Character::Monika).is_empty());
        assert_eq!(c.services.memory.facts(Character::Natsuki), ["Likes tea."]);

        // What didn't get through is gone everywhere.
        c.begin_think(Interaction::CustomMessage("Hello?".into()));
        assert_eq!(c.services.history.entries(Character::Natsuki).len(), 3);
        c.pending_reply = None;
        c.on_reply(Err(AiError::Stalled));
        assert_eq!(c.services.history.entries(Character::Natsuki).len(), 2);
        assert_eq!(c.services.history.entries(Character::Yuri).len(), 2);
    }

    #[test]
    fn the_group_talks_by_itself_three_times_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.config.group = vec![Character::Sayori];
        for i in 0..4 {
            c.phase = Phase::AwaitingInput;
            long_silence(&mut c);
            c.tick(0.0);
            assert_eq!(c.phase == Phase::Thinking, i < 3, "{i}");
            c.pending_reply = None;
        }
    }

    #[test]
    fn scenes_and_history_open_from_their_pages() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.config.group = vec![Character::Natsuki];
        c.press(ButtonAction::Open(SettingsPage::Group));
        c.press(ButtonAction::OpenScenes);
        pick(&mut c, "Yuri and Natsuki argue");
        assert_eq!(c.phase, Phase::Thinking);
        answer(&mut c, r#"{"interactions":[{"saying":"\"Hm.\""}]}"#);

        c.press(ButtonAction::Open(SettingsPage::History));
        assert_eq!(c.log().unwrap().last().unwrap(), "Yuri: \"Hm.\"");
        assert!(c.scroll_log(-50) && !c.log().unwrap().is_empty());
        c.press(ButtonAction::BackToMain);
        assert!(c.log().is_none() && !c.scroll_log(1));
    }

    #[test]
    fn learns_facts_and_stays_quiet_with_nothing_to_say() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let reply = |json: &str| crate::ai::response::parse_reply(json, Character::Yuri).unwrap();

        c.begin_think(Interaction::Click);
        c.pending_reply = None;
        c.on_reply(Ok(reply(
            r#"{"interactions":[{"saying":"Oh."}],"actions":[],"remember":["Likes tea."]}"#,
        )));
        assert_eq!(c.services.memory.facts(Character::Yuri), ["Likes tea."]);
        c.reset_fully();
        assert_eq!(c.services.memory.facts(Character::Yuri).len(), 1, "a reset keeps them");

        c.needs_awake = false;
        c.script = vec![Line::new("So...", "a", "1", "1")];
        c.actions = vec!["Go on".into()];
        c.begin_think(Interaction::ReachOut);
        c.pending_reply = None;
        c.on_reply(Ok(reply(r#"{"interactions":[],"actions":[]}"#)));
        assert_eq!((c.phase, c.script.len()), (Phase::AwaitingInput, 1));
        assert_eq!(c.actions, ["Go on"]);
    }

    #[test]
    fn she_follows_the_music() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.needs_awake = false;
        let play = |c: &Controller, title: &str| {
            let (title, artist) = (title.into(), "Dan Salvato".into());
            c.services.now_playing.set(Some(Song { title, artist }));
        };
        let said = |c: &Controller| match c.services.history.entries(Character::Yuri).last() {
            Some(ChatEntry::UserAction { action, .. }) => action.clone(),
            other => panic!("{other:?}"),
        };
        let idle = |c: &mut Controller, seconds| {
            c.pending_reply = None;
            c.phase = Phase::AwaitingInput;
            c.last_activity = Instant::now().checked_sub(Duration::from_secs(seconds)).unwrap();
        };
        play(&c, "Your Reality");
        c.begin_think(Interaction::Click);
        assert!(said(&c).contains("\"Your Reality\" by Dan Salvato"));
        c.begin_think(Interaction::Click);
        assert!(!said(&c).contains("Your Reality"), "she knows");

        // A new song: she brings it up herself, but not right away and not every one.
        play(&c, "Poem Panic!");
        c.song_at = Instant::now();
        idle(&mut c, 5);
        c.maybe_reach_out();
        assert!(!said(&c).contains("Poem Panic!"));
        idle(&mut c, 60);
        c.maybe_reach_out();
        assert!(said(&c).contains("notices the song") && said(&c).contains("Poem Panic!"));
        play(&c, "Okay, Everyone!");
        idle(&mut c, 60);
        c.maybe_reach_out();
        assert!(!said(&c).contains("Okay, Everyone!"), "too soon");

        c.config.follow_music = false;
        c.begin_think(Interaction::Click);
        assert!(!said(&c).contains("Okay, Everyone!"));
    }
}
