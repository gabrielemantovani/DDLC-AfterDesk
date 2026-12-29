<div align="center">
  <img src="./assets/logo-circle.png" alt="DDLC AfterDesk logo" height="180" />
  <h1>DDLC AfterDesk</h1>
  <p><b>A DDLC fangame that lives on your desktop.</b></p>
</div>

> [!IMPORTANT]
> DDLC AfterDesk is an unofficial fan project. It is not affiliated with or endorsed by Team Salvato.
> *Doki Doki Literature Club* and its characters and assets are © Team Salvato.
> The downloads contain no game files. The installer reads them from your own copy.
> Please finish the game before you use DDLC AfterDesk. It is free at [ddlc.moe](https://ddlc.moe/) and contains spoilers and disturbing content.

Monika, Sayori, Natsuki or Yuri sits on your desktop with the game's textbox, fonts, sounds and music. Talk to her, play something, study, or leave her there for company.

| Talking | Choosing a reply |
|---|---|
| ![Monika and the textbox](docs/screenshots/textbox.png) | ![Three reply choices](docs/screenshots/choices.png) |

## Chess

![A game of chess](docs/screenshots/chess.png)

All four play, each in their own way. Monika is the strongest and Sayori the most likely to hang a piece. The installer downloads the [Maia](https://github.com/CSSLab/maia-chess) networks, which learnt from games between people, so their moves and mistakes look human. Without them a built-in engine plays.

- A normal game, with take back, draw offers and resigning.
- A club championship: beat Sayori, Natsuki and Yuri in short matches, then play Monika for the title.
- Watch any two of them play each other.
- Openings are recognised by name, and they keep score against you.
- **PGN** copies the game and opens the folder where all your games are saved.

The [guide](docs/GUIDE.md#chess) has the rules of the championship.

## What you can do

Type your own messages or pick from the game-style choices. An AI model that you choose writes the replies; there are free ones, and you can run one on your own computer. The characters remember facts about you, even after you reset a chat.

The program plays the games itself, so a chat model never has to guess a chess move:

- chess (above)
- NOU, hangman, Pong, a piano and the poem game
- 20 Questions, Truth or Dare and storytelling

![The list of games](docs/screenshots/games.png)

| Poem game | Settings |
|---|---|
| ![Picking words for a poem](docs/screenshots/poem.png) | ![The settings row](docs/screenshots/settings.png) |

You can call the other members over and talk as a group, or play NOU with all of them.

![All four club members talking](docs/screenshots/group.png)

![A game of NOU with all four](docs/screenshots/nou.png)

There is also a study timer (25 or 50 minutes), scenes such as a club meeting or a movie night, and "I'm off to...", so they know where you went. Right-click Monika or Yuri to pat her head, boop her nose or hold her hand. They blink and breathe, have small habits, and pick what to wear if you [add outfits](docs/GUIDE.md#outfits). There are [more things to find](docs/GUIDE.md#easy-to-miss).

## What you need

- Windows 10 or 11
- Your own copy of Doki Doki Literature Club
- A free [OpenRouter](https://openrouter.ai/) key, an OpenAI key, or a local OpenAI-compatible server such as LM Studio or Ollama

## Install

1. Download `DDLCDesktop-OfflineInstaller-v<version>-win-x64.exe` from [Releases](https://github.com/gabrielemantovani/DDLCDesktop/releases).
2. Run it. The installer is not code-signed, so Windows or your antivirus may warn you. Check that the file came from the page above before you allow it.
3. Point it at your DDLC folder. Keep the install folder out of Program Files and OneDrive. It also downloads the [chess networks](docs/GUIDE.md#chess-networks) from GitHub.
4. Follow the setup in the textbox.

Your settings and chats are stored in `%APPDATA%\DDLCDesktop` and survive a reinstall.

## Privacy

With an online model, your messages, your name and pronouns, recent history and remembered facts go to that service. With a local model they stay on your computer. Private mode is on by default and removes email addresses, keys and account or phone numbers before sending. It does not make a message secret. The [guide](docs/GUIDE.md#privacy) has the details.

## Documentation

- [Guide](docs/GUIDE.md): controls, models, games, outfits, privacy and troubleshooting
- [Development](docs/DEVELOPING.md): building, testing and releasing
- [Changelog](CHANGELOG.md)
- [Credits and licences](docs/CREDITS.md)

## Credits

DDLC AfterDesk is a fork of [DDLC Desktop](https://github.com/swzldev/DDLCDesktop) by Max Tasker (swzldev), who made the original app, installer and updater. The code is under the [MIT licence](LICENSE.txt).
