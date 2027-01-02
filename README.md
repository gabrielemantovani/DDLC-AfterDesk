<div align="center">
  <img src="./assets/readme-banner.png" alt="DDLC AfterDesk logo" width="320" />
  <h1>DDLC AfterDesk</h1>
  <p><b>The Literature Club, on your desktop.</b></p>
  <p>Talk with Monika, Sayori, Natsuki or Yuri. Play chess with them, study, or just keep one of them company.</p>
  <p>
    <a href="https://github.com/gabrielemantovani/DDLC-AfterDesk/releases/download/v4.1.0/DDLC-AfterDesk-Installer-v4.1.0-win-x64.exe"><b>Download 4.1.0 for Windows</b></a>
    · <a href="#quick-start">Quick start</a>
    · <a href="docs/GUIDE.md">Guide</a>
    · <a href="https://discord.gg/9fGzjwsUR7">Discord</a>
  </p>
  <img src="./docs/screenshots/group.png" alt="All four club members on the desktop, Monika asking who brought a poem" width="820" />
</div>

> [!IMPORTANT]
> An unofficial fan project, not affiliated with or endorsed by Team Salvato. *Doki Doki Literature Club* and its characters and assets are © Team Salvato. The installer reads the art from your own copy.
> Finish the game first. It is free at [ddlc.moe](https://ddlc.moe/) and contains spoilers and disturbing content.

## Quick start

You need Windows 10 or 11 and your own copy of DDLC ([ddlc.moe](https://ddlc.moe/) or Steam).

1. Run the [4.1.0 installer](https://github.com/gabrielemantovani/DDLC-AfterDesk/releases/download/v4.1.0/DDLC-AfterDesk-Installer-v4.1.0-win-x64.exe) and point it at your DDLC folder. Keep the install out of Program Files and OneDrive.
2. Pick who answers: a free [OpenRouter](https://openrouter.ai/) key, an OpenAI key, or a model on your own PC. [How to add a key](docs/MODELS.md).
3. Say hello.

The installer is not code-signed, so Windows or your antivirus may warn you. Download it only from this repository's [releases page](https://github.com/gabrielemantovani/DDLC-AfterDesk/releases).

## Your desk, with company

| Talk | Choose a reply |
|---|---|
| ![Monika saying she knew you would pass](docs/screenshots/textbox.png) | ![Yuri offering three things to do](docs/screenshots/choices.png) |

Type what you want to say or pick a reply, as in the game. An AI model that you choose writes the answers, and they remember facts about you. Say **I'm off to...** and they ask how it went when you are back.

## Beat the club at chess

| The board | Eight games and more |
|---|---|
| ![A new game of chess against Monika](docs/screenshots/chess.png) | ![The list of games](docs/screenshots/games.png) |

Each of the four plays in her own way. Beat Sayori, Natsuki and Yuri in the club championship, then play Monika for the title. The [Maia](https://github.com/CSSLab/maia-chess) networks learnt from games between people, so the mistakes look human. [Chess rules](docs/GUIDE.md#chess).

| NOU with everyone | Write a poem |
|---|---|
| ![A hand of NOU against Natsuki](docs/screenshots/nou.png) | ![Picking words for a poem](docs/screenshots/poem.png) |

There is also Pong, hangman, piano, 20 Questions, Truth or Dare, storytelling and a study timer. [Things that are easy to miss](docs/GUIDE.md#easy-to-miss).

## What's new in 4.1.0

The installer downloads the chess networks for you and checks them. [Changelog](CHANGELOG.md).

## Coming in 5.0.0

These are on the way and are not in the download above:

- An installer that finds DDLC by itself and adds 34 fan outfits, credited to their artists.
- Right-click reactions for all four (4.1.0 has them for Monika and Yuri).
- An outfit browser and a system check.
- An option to encrypt saved chats and memories.
- Upgrades that [keep your settings, chats, outfits and chess games](docs/GUIDE.md#updating-and-reinstalling).

Testers can try an [alpha](https://github.com/gabrielemantovani/DDLC-AfterDesk/releases). The [guide](docs/GUIDE.md) already describes 5.0.0.

## Privacy

With an online model, your messages, name, pronouns, recent history and remembered facts go to that service. With a local model they stay on your PC. Private mode is on by default and removes email addresses, keys and account or phone numbers before sending; it does not make a message secret. Details in the [guide](docs/GUIDE.md#privacy) and [Security](SECURITY.md).

## More

[Models and API keys](docs/MODELS.md) · [Platforms](docs/PLATFORMS.md) (Windows only) · [Development](docs/DEVELOPING.md) · [Contributing](CONTRIBUTING.md) · [Accessibility](ACCESSIBILITY.md) · [Credits](docs/CREDITS.md) · [MIT licence](LICENSE.txt)

<sub>Screenshots are from the 5.0.0 development build with made-up lines. Fan outfits by the artists in <a href="docs/CREDITS.md#fan-outfits">Credits</a>, from the <a href="https://sites.google.com/view/dokimodding-archive/outfits">DokiModding Archive</a>.</sub>
