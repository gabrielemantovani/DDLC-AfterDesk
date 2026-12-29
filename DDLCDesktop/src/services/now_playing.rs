//! The song a music player such as Spotify is playing. Windows knows it (it is what the
//! volume popup shows), so nothing is recorded and following along all day costs nothing.

use std::fmt;
use std::sync::{Arc, Mutex};

/// How often to look.
#[cfg(windows)]
const POLL: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub title: String,
    pub artist: String,
}

impl fmt::Display for Song {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\" by {}", self.title, self.artist)
    }
}

#[derive(Clone, Default)]
pub struct NowPlaying(Arc<Mutex<Option<Song>>>);

impl NowPlaying {
    /// Follows the music from now on, on a thread of its own.
    pub fn start() -> Self {
        let playing = Self::default();
        #[cfg(windows)]
        {
            let playing = playing.clone();
            std::thread::spawn(move || {
                loop {
                    let song = current().unwrap_or_else(|e| {
                        log::debug!("Couldn't ask Windows for the song: {e}");
                        None
                    });
                    playing.set(song);
                    std::thread::sleep(POLL);
                }
            });
        }
        playing
    }

    pub fn song(&self) -> Option<Song> {
        self.0.lock().ok()?.clone()
    }

    pub fn set(&self, song: Option<Song>) {
        if let Ok(mut playing) = self.0.lock() {
            *playing = song;
        }
    }
}

#[cfg(windows)]
fn current() -> windows::core::Result<Option<Song>> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Sessions,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };

    for session in Sessions::RequestAsync()?.join()?.GetSessions()? {
        let app = session.SourceAppUserModelId()?.to_string();
        if session.GetPlaybackInfo()?.PlaybackStatus()? != Status::Playing || is_browser(&app) {
            continue;
        }
        let song = session.TryGetMediaPropertiesAsync()?.join()?;
        let (title, artist) = (song.Title()?.to_string(), song.Artist()?.to_string());
        // Adverts have no artist.
        if !title.is_empty() && !artist.is_empty() {
            return Ok(Some(Song { title, artist }));
        }
    }
    Ok(None)
}

/// Browsers report every video, also in private windows: that stays private.
fn is_browser(app: &str) -> bool {
    const BROWSERS: [&str; 8] =
        ["chrome", "msedge", "firefox", "308046b0af4a39cb", "opera", "brave", "vivaldi", "chromium"];
    let app = app.to_lowercase();
    BROWSERS.iter().any(|browser| app.contains(browser)) || app.contains("microsoftedge")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn videos_in_browsers_stay_private() {
        assert!(is_browser("Chrome") && is_browser("MSEdge") && is_browser("308046B0AF4A39CB"));
        assert!(!is_browser("Spotify.exe") && !is_browser("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"));
    }
}
