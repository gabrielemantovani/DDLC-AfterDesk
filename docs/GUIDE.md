# DDLC AfterDesk guide

- [Controls](#controls)
- [Choosing a model](#choosing-a-model)
- [Characters](#characters)
- [Things to do](#things-to-do)
- [Chess](#chess)
- [Easy to miss](#easy-to-miss)
- [When they speak first](#when-they-speak-first)
- [Memory and history](#memory-and-history)
- [Outfits](#outfits)
- [Updating and reinstalling](#updating-and-reinstalling)
- [Chess networks](#chess-networks)
- [Privacy](#privacy)
- [Troubleshooting](#troubleshooting)

## Controls

| Do this | To get this |
|---|---|
| Click the character | The next line, or a new conversation |
| Right-click the head, nose, hand or shoulder | A reaction |
| Drag | Move the window |
| **Input Mode** | Switch between typing and choices |
| **Auto** | Lines move on by themselves |
| **•••** | Games, Poem, Study, Group, History, Music, "I'm off to...", Quiet |
| **Settings** | Everything else |
| **Reset** | Clear the conversation, after a confirmation |

## Choosing a model

Set it under **Settings > API**. [Models and API keys](MODELS.md) lists the free models and shows how to add a key.

| API mode | Cost | Notes |
|---|---|---|
| OpenRouter (default) | Free with `:free` models | If a free model is busy, others are asked |
| OpenAI | Paid per use | The model you pick is the only one used |
| Custom | Free if you run it yourself | Give the full URL, for example `http://localhost:1234/v1/responses` |

Free models come and go and are often full, so a reply can take a while. For a backup, add a free Groq key under **Settings > Character > Extras**. Backups are used only while a `:free` OpenRouter model is selected.

## Characters

Switch under **Settings > Character**. Each keeps a separate history. **Preset** changes how they behave:

| Character | Presets besides `postgame` |
|---|---|
| Monika | `romantic`, `confident`, `obsessive`, `shy` |
| Sayori | `depressed`, `happy`, `romantic`, `obsessive` |
| Natsuki | `romantic`, `hurt`, `playful` |
| Yuri | `romantic`, `obsessive`, `shy` |

Under **Settings > User** you can set your name, pronouns and language. To bring others into a chat, open **••• > Group**.

## Things to do

**Games** (**••• > Games**): chess, Pong, hangman, NOU, piano, 20 Questions, Truth or Dare and a shared story. In a group you choose who plays.

**Poem:** pick words, or write it yourself.

**Study:** 25 or 50 minutes during which the character stays quiet.

**Scenes** (**••• > Group > Scenes**): club meeting, poem sharing, movie night, and an argument if Yuri and Natsuki are both there.

**Music:** the soundtrack from your copy of the game, with play, skip, shuffle and volume.

## Chess

**••• > Games > Chess** offers three things: play, the championship, or watching two of them. Click a piece, then the square it goes to.

| Opponent | Plays like Maia | Style |
|---|---|---|
| Monika | 1900 | The most careful |
| Yuri | 1500 | Takes her time |
| Natsuki | 1300 | Quick, and would rather lose than give in |
| Sayori | 1100 | Overlooks the most, and keeps hoping |

The numbers are the ratings of the people each network learnt from. They also overlook things on purpose, so do not read them as your opponent's real rating.

- **Take back** works in a normal game, not in the championship.
- **Offer draw** works on your turn. After a refusal, wait five moves.
- A club member can offer you a draw, or resign a lost position.
- In a group you choose whom to play.

**Championship.** You play Sayori, then Natsuki, then Yuri. Each of these matches goes to whoever is ahead with at least 1½ points. The title match against Monika needs 2½ points from you; 2 are enough for her. Lose a match and you start again. As champion you defend the title against Monika, and 2 points keep it. Colours change every game. A game you leave is adjourned and goes on next time. **Scores** shows the table.

Games are saved as PGN in the `Chess games` folder next to the app. **PGN** copies the current one, ready to paste into a chess site, and opens the folder.

## Easy to miss

- **Settings > Application > System check** looks over the game files, chess networks and API key. It changes nothing.
- Right-click any of the four on the head, nose, hand or shoulder. Yuri gets used to it the more you do it.
- Monika and Yuri have small habits that follow your clock: coffee, tea, reading, a candle late at night.
- The piano plays from the keyboard: `A S D F G H J K L ;` are the white keys and `W E T Y U O P` the black ones.
- With Monika, the piano also has **Play for me** and, if the soundtrack was installed, **Your Reality**.
- Number keys pick a choice. The mouse wheel scrolls the history and the buttons.
- In Pong the pointer stays on the board. Click or press Esc to pause.
- They know New Year's Day, Valentine's Day, 22 September, Halloween, Christmas and New Year's Eve.
- Tell them your birthday and they remember it. They also mark 7, 30, 100, 200 and 500 days since you first talked, every 1000 days, and each year.
- Use **I'm off to...** and they ask how it went when you are back.
- Each of them picks an outfit once a day. You can ask for another.
- With both Yuri and Natsuki in the group, the scenes include an argument.

## When they speak first

A character may start a conversation after 20 to 60 quiet minutes, and another member may visit every 30 to 60 minutes. The wait grows, up to eight times, while you don't answer. Nothing happens during full-screen apps or while you are away from the computer.

Each of these uses a request. If your model costs money, turn on **••• > Quiet**.

## Memory and history

- **History** is the conversation, kept per character. **Reset** clears it.
- **Memory** is a short list of facts about you that a character chose to keep. Reset does not clear it. Use **Settings > User > Forget memories**.

## Outfits

The installer downloads the fan outfits listed in [Credits](CREDITS.md#fan-outfits), so there is nothing to do. To add one yourself:

**Settings > Character > Outfits** shows what is installed and who drew it, lets you try one on and opens the folder for a new one.

1. Get an outfit, for example from the [DokiModding Archive](https://sites.google.com/view/dokimodding-archive/outfits). Terms belong to each artist, so read them.
2. Make a folder `assets\images\<character>\<outfit>\` in the install folder, such as `AfterDesk\assets\images\monika\summer\`. The character is `monika`, `yuri`, `natsuki` or `sayori`.
3. Put the sprites in it as 960 x 960 transparent PNGs, with the names below.
4. Restart the app, then ask her to change.

Only outfit names the app knows are shown; **Add outfit** lists the missing ones.

| File | What it is |
|---|---|
| `1l.png`, `1r.png` | Left and right half of the body, arms down |
| `2l.png`, `2r.png` | The same with the arm raised |
| `3a.png`, `3b.png` and so on | Monika leaning forward, Sayori tapping her fingers (optional) |
| `3.png` | Yuri turned, Natsuki with arms crossed (optional) |
| `clip.png` | Something worn on the head, such as a hair clip (optional) |

Downloads often use other file names or one image for the whole body, so you may have to rename or cut them. A file that is missing is replaced by the uniform's.

See [Updating and reinstalling](#updating-and-reinstalling).

## Updating and reinstalling

Updating in the app, or running a newer installer over the old one, keeps your settings, chats, memories, keepsakes, preset, API keys, added outfits, saved chess games and start-with-Windows choice.

- **From DDLC Desktop (3.1 or 4.x):** quit it first. Settings, chats and the API key are copied the first time AfterDesk starts, and the installer brings added outfits and chess games over from the old folder, which stays as it was. It finds that folder in Documents, or through the old shortcut or start-with-Windows entry. Open AfterDesk once before uninstalling the old version.
- **Uninstalling:** unless you choose to delete your data, outfits and chess games are set aside in `%APPDATA%\AfterDesk-kept` and come back with the next install. This needs the 5.0.0 uninstaller. Older uninstallers delete them, so copy them first.
- **Not kept:** changes you made to the game's own art, music or fonts inside the app's folder, which are unpacked afresh from your copy of DDLC. API keys and encrypted chats stay with your Windows account, so neither moves to another PC or account, and versions without **Encrypt chats** cannot read encrypted ones.

## Chess networks

The installer downloads four [Maia Chess](https://github.com/CSSLab/maia-chess) networks (GPL-3.0) and their licence from GitHub into `assets\chess`, and checks each file. If that fails, the rest still installs and chess uses the built-in engine.

To add them by hand, for example after updating from an older version:

1. Download `maia-1100.pb.gz`, `maia-1300.pb.gz`, `maia-1500.pb.gz` and `maia-1900.pb.gz` from the [maia_weights folder](https://github.com/CSSLab/maia-chess/tree/master/maia_weights).
2. Unpack each one (7-Zip can do it) so that you have `maia-1100.pb` and so on.
3. Put the four `.pb` files in `assets\chess` in the install folder and restart the app.

## Privacy

**Sent to the AI service:** your message, the character's instructions, your name and pronouns, recent history and remembered facts. With backup keys, Gemini or Groq receive the same when asked. A local model receives it on your own computer.

**Private mode** (**Settings > Character > Extras**, on by default) removes email addresses, keys and card, account and phone numbers. It asks OpenRouter to use only providers that do not collect data or train on it, and tells OpenAI not to store the request. If the default model's provider does not qualify, another free model answers. Private mode does not change what Gemini or Groq do with your messages.

**Songs** (on by default) lets the character know what your music player is playing. **Discord Rich Presence** (on by default) shows on your profile that the app is running.

**On your computer**, in `%APPDATA%\AfterDesk`:

| File | Contents |
|---|---|
| `config.json` | Settings |
| `data\chat_sessions.json` | Conversations |
| `data\memories.json` | Remembered facts |
| `data\keepsakes.json` | When you first met, chess results, where you said you went |
| `log.txt` | Errors and technical details |

These files are plain text unless you turn on **Settings > User > Encrypt chats**.

API keys are kept in the Windows Credential Manager. Replies are not written to `log.txt`, but read it before you share it.

## Troubleshooting

| Problem | Try this |
|---|---|
| The character says they lost their train of thought | No model could answer. Your text is still there, so send it again in a minute |
| This happens all day | The free daily limit may be used up. Add a backup key |
| "User not found" | The OpenRouter key is wrong. Enter it again |
| Nobody speaks first | Check that **Quiet** is off and nothing is full screen |
| Settings or chats are gone | Quit, then look for a `.bak` file next to the original |
| Starting the app does nothing | It is already running; check the tray |

Report bugs in [Issues](https://github.com/gabrielemantovani/DDLC-AfterDesk/issues) or on [Discord](https://discord.gg/9fGzjwsUR7).
