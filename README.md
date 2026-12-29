<div align="center">
  <img src="./assets/logo-circle.png" alt="DDLC AfterDesk logo" height="180" />
  <h1>DDLC AfterDesk</h1>
  <p><b>A DDLC fangame that lives on your desktop. Talk, play chess, study, or just keep each other company.</b></p>
</div>

> [!IMPORTANT]
> DDLC AfterDesk is an unofficial fan project. It is not affiliated with or endorsed by Team Salvato.
> *Doki Doki Literature Club* and its characters and assets are © Team Salvato.
> Nothing from the game is included: the installer reads the files from your own copy.
> Please finish the game before you use DDLC AfterDesk. It is free at [ddlc.moe](https://ddlc.moe/) and contains spoilers and disturbing content.

## What it does

**Company.** Monika, Sayori, Natsuki or Yuri sits on your desktop, with the game's textbox, fonts, sounds and music. You can call the others in and talk as a group.

**Conversation.** Answer with the game-style choices or type your own. Replies are written by an AI model that you choose, including free ones and models running on your own computer. The characters remember facts about you, even after you reset a chat.

**Games.** These are played by the program itself, not guessed by a chat model:

- Chess, with draws, resigning, PGN files, two club members playing each other, and a club championship
- NOU, hangman, Pong, a piano and the poem game
- 20 Questions, Truth or Dare and storytelling

**Time together.** A study timer (25 or 50 minutes), scenes such as a club meeting or movie night, and a note of where you went when you say you are leaving.

**Small things.** Right-click to pat Monika or Yuri on the head, boop a nose or hold a hand. They blink, breathe, have habits of their own, and choose what to wear if you add outfits.

## What you need

- Windows 10 or 11
- Your own copy of Doki Doki Literature Club
- One of: a free [OpenRouter](https://openrouter.ai/) key, an OpenAI key, or a local OpenAI-compatible server such as LM Studio or Ollama

## Install

1. Download `DDLCDesktop-OfflineInstaller-v<version>-win-x64.exe` from [Releases](https://github.com/gabrielemantovani/DDLCDesktop/releases).
2. Run it. The installer is not code-signed, so Windows or your antivirus may warn you. Check that the file came from the page above before you allow it.
3. Point it at your DDLC folder. Keep the install folder out of Program Files and OneDrive.
4. Follow the setup in the textbox.

Your settings and chats are stored in `%APPDATA%\DDLCDesktop` and survive a reinstall.

## Privacy in short

With an online model, your messages, your name and pronouns, recent history and remembered facts are sent to that service. With a local model they stay on your computer. **Private mode** is on by default and removes email addresses, keys and account or phone numbers before sending. It does not make a message secret. Details are in the [guide](docs/GUIDE.md#privacy).

## Documentation

- [Guide](docs/GUIDE.md): controls, models, games, outfits, privacy and troubleshooting
- [Development](docs/DEVELOPING.md): building, testing and releasing
- [Changelog](CHANGELOG.md)
- [Credits and licences](docs/CREDITS.md)

## Credits

DDLC AfterDesk is a fork of [DDLC Desktop](https://github.com/swzldev/DDLCDesktop) by Max Tasker (swzldev), who made the original app, installer and updater. The code is under the [MIT licence](LICENSE.txt).
