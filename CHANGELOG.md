# Changelog

## 5.0.0 (2027-01-02)

**If you have 4.x, run the installer.** Its updater cannot install this version.

- The old name is gone from the app: `AfterDesk.exe`, data in `%APPDATA%\AfterDesk`, new names for saved keys, startup entry and shortcuts. Settings, chats and keys are copied over the first time, and the old folder is left as it was.
- The app installs into an `AfterDesk` folder. Copy outfit folders and `Chess games` from the old one if you want them.
- A Discord button in the settings and on the installer's last page.
- Releases come with `SHA256SUMS.txt`.
- A rule above every mood: talk of suicide or self-harm is taken seriously and pointed to real help.
- Setup says that the default free model may train on messages.
- Replies are no longer written to `log.txt`.
- The installer works on copies of the game's archives, and reinstalling keeps added outfits.
- The uninstaller says that chess games and outfits go with the folder.

## 4.1.0 (2026-12-29)

- The installer downloads the Maia chess networks from their authors and checks them. If that fails, it installs without them.
- The README and guide say more about chess, outfits and things that are easy to miss.

## 4.0.1 (2026-12-29)

The installer banner now says DDLC AfterDesk.

## 4.0.0 (2026-12-29): first DDLC AfterDesk release

The app is now called DDLC AfterDesk. Your settings, chats and saved keys carry over. The updater now checks this repository, and the Discord button is gone.

### Together
- Group conversations, visits from other members, and characters who speak first.
- Scenes: club meeting, poem sharing, movie night and more.
- Study timer, and "I'm off to..." so they know where you went.

### Games
- Chess with a built-in engine, optional Maia networks, openings by name, draws, resigning, PGN, a championship and watched games.
- NOU, hangman, Pong, piano, the poem game, 20 Questions, Truth or Dare and storytelling.

### Character
- Long-term memory that survives a reset, and recall of older conversations.
- Blinking, breathing, soft expression changes and small habits.
- Right-click to touch (Monika and Yuri).
- New poses and expressions, and support for fan outfits you add yourself.

### Models
- Replies appear as they are written.
- Busy free models are replaced by others; optional Gemini and Groq backups.
- Private mode, on by default.

### Fixed
- Unreadable history, memory or settings files are kept instead of overwritten.
- Running setup again no longer deletes conversations.
- A message is no longer lost after an error.
- The window stays on screen and on its monitor, and only one copy runs.

## Before the fork

Versions 0.2.0 to 3.1.0 were released as [DDLC Desktop](https://github.com/swzldev/DDLCDesktop) by swzldev.
