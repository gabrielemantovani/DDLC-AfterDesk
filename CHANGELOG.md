# Changelog

## 5.1.0 (2027-01-02)

- Silent updates: a new stable version downloads in the background and installs at the next start, with no prompt. If it crashes while starting, the old one comes back. On by default, under Settings > Updates. In Program Files, where this needs administrator rights, you are offered the update as before.
- The very first start now writes its log, so a problem there can be looked into.

## 5.0.2 (2027-01-02)

- A running DDLC Desktop 3.1 is now noticed, by the installer and on first start, so nothing it saves afterwards is left behind.

## 5.0.1 (2027-01-02)

- The uninstaller is no longer compressed, which is what got the update zips flagged by Bkav.
- The uninstaller asks for administrator permission only when the folder needs it.
- Every program now names itself and says which permissions it needs.

## 5.0.0 (2027-01-02)

- Coming from 4.x: run the installer. The 4.x updater cannot move to 5.
- A new installer: one screen, Cancel that undoes a first install, and an entry in the installed apps list.
- Moods rewritten to sound like the girls in the game.
- The installer adds the fan outfits, credited to their artists.
- Right-click reactions for all four girls.
- An outfit browser with the artists' names, and a system check.
- An option to encrypt saved chats and memories.
- Upgrading from 4.x brings outfits and chess games along, and moves start-with-Windows to the new app.
- Uninstalling keeps outfits and chess games unless you choose to delete your data.
- Settings > API says why another model answered.

Uninstallers from 4.1.0, 5.0.0-alpha.1 and alpha.2 delete added outfits and chess games: copy them first. API keys and encrypted chats do not move to another PC or Windows account.

## 5.0.0-alpha.1 (2027-01-02)

**If you have 4.x, run the installer.** Its updater cannot install this version.

- The old name is gone from the app: `AfterDesk.exe`, data in `%APPDATA%\AfterDesk`, new names for saved keys, startup entry and shortcuts. Settings, chats and keys are copied over the first time, and the old folder is left as it was.
- The app installs into an `AfterDesk` folder. Copy outfit folders and `Chess games` from the old one if you want them.
- A Discord button in the settings and on the installer's last page.
- Releases come with `SHA256SUMS.txt`.
- In every mood, talk of suicide or self-harm is taken seriously and pointed to real help.
- Private mode asks every OpenRouter model for providers that do not train on messages.
- Long chat histories are no longer rewritten for every message.
- A second free model is asked after 5 seconds, to spend fewer of the daily free requests.
- The download is smaller.
- Replies are no longer written to `log.txt`.
- A simpler installer: it finds DDLC in Steam or Downloads (zip included), or links to the free download at ddlc.moe and picks it up. It only reads your copy.
- The installer unpacks the game itself, in place of the bundled `rpaExtract.exe`.
- Reinstalling keeps added outfits.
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

Versions 0.2.0 to 3.1.0 came from the original project, credited in [Credits](docs/CREDITS.md).
