//! AfterDesk: an AI-driven DDLC character that lives on your desktop.
//!
//! Module map:
//! * [`app`]        – window + event loop shell
//! * [`controller`] – character behaviour (conversation, menus, setup)
//! * [`ui`]         – turns controller state into a drawable frame + hit regions
//! * [`render`]     – CPU rasteriser (sprites, text)
//! * [`platform`]   – getting pixels onto a transparent window per OS
//! * [`ai`]         – prompt building, response parsing, async requests
//! * [`character`], [`story`] – static content
//! * [`config`], [`history`]  – persistence ([`migrate`] moves data from old installs,
//!   [`secrets`] keeps the API key in the OS credential store)
//! * [`services`]   – Discord presence, updater, autostart, clipboard
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod app;
mod character;
mod config;
mod controller;
mod games;
mod history;
mod keys;
mod logging;
mod migrate;
mod paths;
mod platform;
mod render;
mod secrets;
mod services;
mod story;
mod text_edit;
mod tray;
mod ui;
mod util;
mod vault;
mod words;

/// This build's version: the crate version, unless `DDLC_BUILD_VERSION` was set when
/// building (test release packages use it to look newer than the installed build).
pub const VERSION: &str = match option_env!("DDLC_BUILD_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

fn main() {
    let mut paths = paths::AppPaths::discover();
    // Two characters would answer, and what the old one saves would not come along.
    // Versions before 4.0 leave no sign but their process, which matters while their data
    // hasn't been copied yet.
    let not_copied_yet = paths.old_user_dir().is_some_and(|old| old.is_dir()) && !paths.user_dir().exists();
    if !paths::is_isolated()
        && (platform::old_version_running()
            || (not_copied_yet && platform::another_process("DDLCDesktop.exe")))
    {
        platform::fatal_dialog(
            "The previous version is still running. Quit it from its tray icon, then start AfterDesk again.",
        );
        return;
    }
    let mut adopted = migrate::adopt_old_folder(&mut paths);
    // Before logging starts, so an old log.txt moves over too.
    adopted.extend(migrate::migrate_legacy_data(&paths));
    let migration = adopted;
    logging::init(&paths.log_file());
    log::info!("Root directory: {}", paths.root().display());
    log::info!("User data directory: {}", paths.user_dir().display());
    for note in &migration {
        note.log();
    }

    let log_file = paths.log_file();
    std::panic::set_hook(Box::new(move |info| {
        log::error!(
            "FATAL ERROR: {info}\n{}",
            std::backtrace::Backtrace::force_capture()
        );
        log::logger().flush();
        platform::fatal_dialog(&format!(
            "The application has crashed. Check {} for details.",
            log_file.display()
        ));
    }));

    // An update that stopped partway is undone by the updater before anything else
    // (even writing manifest.json would get in its way).
    let mut notice = services::updater::recovery_notice(std::env::args());
    if notice.is_none() && services::updater::update_interrupted(paths.root()) {
        log::warn!("The last update didn't finish; starting the updater to undo it");
        let updater = services::updater::Updater::new(paths.updater_exe(), paths.root().into());
        match updater.launch_recovery() {
            Ok(()) => return,
            Err(e) => {
                log::error!("Couldn't start the updater to undo the last update: {e}");
                notice = Some(services::updater::RECOVERY_FAILED_MESSAGE);
            }
        }
    }

    let Some(wait_for_show) = platform::claim_single_instance() else {
        log::info!("Another copy is already running; showing that one");
        return;
    };
    // A downloaded update goes in now, before anything is open. Not straight after one.
    let updater = services::updater::Updater::new(paths.updater_exe(), paths.root().into());
    if services::updater::PUBLIC_BUILD
        && updater.has_staged()
        && !std::env::args().any(|a| a == services::updater::TRIAL_FLAG)
        && config::ConfigStore::new(paths.config_file())
            .load()
            .silent_updates
    {
        match updater.launch_staged() {
            Ok(()) => return,
            Err(e) => log::warn!("Couldn't install the downloaded update: {e}"),
        }
    }
    if let Err(e) = app::run(paths, notice, wait_for_show) {
        log::error!("FATAL ERROR: {e:#}");
        log::logger().flush();
        platform::fatal_dialog(&format!("{e:#}"));
        std::process::exit(1);
    }
}
