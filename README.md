<div align="center">
  <img src="./assets/readme-banner.png" alt="DDLC AfterDesk logo" width="320" />
  <h1>DDLC AfterDesk</h1>
  <p><b>A DDLC fangame that lives on your desktop.</b></p>
</div>

> [!IMPORTANT]
> DDLC AfterDesk is an unofficial fan project. It is not affiliated with or endorsed by Team Salvato.
> *Doki Doki Literature Club* and its characters and assets are © Team Salvato.
> The downloads contain no game files. The installer reads them from your own copy.
> Please finish the game before you use DDLC AfterDesk. It is free at [ddlc.moe](https://ddlc.moe/) and contains spoilers and disturbing content.

Monika, Sayori, Natsuki or Yuri sits on your desktop with the game's textbox, fonts, sounds and music. Talk to her, play something, study, or leave her there for company.

<p align="center"><a href="#install"><b>Install</b></a> · <a href="https://github.com/gabrielemantovani/DDLC-AfterDesk/releases/latest"><b>Download</b></a> · <a href="https://discord.gg/9fGzjwsUR7"><b>Discord</b></a> · <a href="docs/GUIDE.md"><b>Guide</b></a></p>

## What AfterDesk adds

- **The whole club:** group chats with all four, and NOU with everyone.
- **Chess:** four opponents at different Maia levels, named openings, a championship, watched games and PGN export.
- **Games and study:** NOU, hangman, Pong, piano, the poem game and a study timer.
- **Memory and privacy:** facts that survive a reset, and private mode on by default.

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

Type your own messages or pick from the game-style choices. An AI model that you choose writes the replies; there are free ones, and you can run one on your own computer.

| Played by the program, no AI model | Written with the AI model |
|---|---|
| Chess, NOU, hangman, Pong, piano | Conversations and group chats |
| Study timer | 20 Questions, Truth or Dare, storytelling |
| | The poem game's poem, and scenes such as a movie night |

There is also "I'm off to...", so they know where you went. Right-click Monika or Yuri to pat her head, boop her nose or hold her hand; Sayori and Natsuki have no touch reactions yet. They blink and breathe, have small habits, and pick what to wear if you [add outfits](docs/GUIDE.md#outfits). There are [more things to find](docs/GUIDE.md#easy-to-miss).

![All four club members talking](docs/screenshots/group.png)

<details>
<summary>More screenshots</summary>

![The list of games](docs/screenshots/games.png)

![A game of NOU with all four](docs/screenshots/nou.png)

| Poem game | Settings |
|---|---|
| ![Picking words for a poem](docs/screenshots/poem.png) | ![The settings row](docs/screenshots/settings.png) |

</details>

## What you need

- Windows 10 or 11
- Your own copy of Doki Doki Literature Club, from [ddlc.moe](https://ddlc.moe/) or Steam
- A free [OpenRouter](https://openrouter.ai/) key, an OpenAI key, or a local OpenAI-compatible server such as LM Studio or Ollama

## Install

The stable version is [4.1.0](https://github.com/gabrielemantovani/DDLC-AfterDesk/releases/latest). Version 5.0.0 is in [early alpha](https://github.com/gabrielemantovani/DDLC-AfterDesk/releases/tag/v5.0.0-alpha.1): the steps and notes below describe 5.0.0.

1. Download `DDLC-AfterDesk-Installer-v<version>-win-x64.exe` from the [releases page](https://github.com/gabrielemantovani/DDLC-AfterDesk/releases).
2. Run it. The installer is not code-signed, so Windows or your antivirus may warn you. Check that the file came from the page above, and compare its SHA-256 with the one in the release notes (`Get-FileHash <file>` in PowerShell).
3. It finds DDLC in Steam or your Downloads folder, or links to the free download at ddlc.moe and picks it up. It also downloads the [chess networks](docs/GUIDE.md#chess-networks) from GitHub.
4. Follow the setup in the textbox.

Your settings and chats are stored in `%APPDATA%\AfterDesk` and survive a reinstall.

**Coming from 4.x?** Updating from inside the app works. For a fresh start, or to get the outfits, run the installer. Your settings, chats and keys are copied over and the old files are left as they were. The installer puts the app in an `AfterDesk` folder, so then copy your outfit folders and `Chess games` from the old one if you want them.

## Models

The default is OpenRouter's free models (about 50 replies a day without credit). A Groq key adds a free backup, and [Ollama](https://ollama.com) keeps everything on your PC. See [Models and API keys](docs/MODELS.md). Windows only: see [Platforms](docs/PLATFORMS.md).

## Privacy

With an online model, your messages, your name and pronouns, recent history and remembered facts go to that service. With a local model they stay on your computer. Private mode is on by default and removes email addresses, keys and account or phone numbers before sending. It does not make a message secret. The [guide](docs/GUIDE.md#privacy) has the details.

## Documentation

- [Guide](docs/GUIDE.md): controls, models, games, outfits, privacy and troubleshooting
- [Development](docs/DEVELOPING.md): building, testing and releasing
- [Changelog](CHANGELOG.md)
- [Credits and licences](docs/CREDITS.md)

## Credits

Fan outfits by the artists listed in [Credits](docs/CREDITS.md#fan-outfits), from the [DokiModding Archive](https://sites.google.com/view/dokimodding-archive/outfits).

The code is under the [MIT licence](LICENSE.txt). See also [Contributing](CONTRIBUTING.md), [Security](SECURITY.md) and [Accessibility](ACCESSIBILITY.md).
