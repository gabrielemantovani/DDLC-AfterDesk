# DDLC AfterDesk guide

- [Controls](#controls)
- [Choosing a model](#choosing-a-model)
- [Characters](#characters)
- [Things to do](#things-to-do)
- [When they speak first](#when-they-speak-first)
- [Memory and history](#memory-and-history)
- [Outfits and chess networks](#outfits-and-chess-networks)
- [Privacy](#privacy)
- [Troubleshooting](#troubleshooting)

## Controls

| Do this | To get this |
|---|---|
| Click the character | The next line, or a new conversation |
| Right-click the head, nose, hand or shoulder | A reaction (Monika and Yuri) |
| Drag | Move the window |
| **Input Mode** | Switch between typing and choices |
| **Auto** | Lines move on by themselves |
| **•••** | Games, Poem, Study, Group, History, Music, "I'm off to...", Quiet |
| **Settings** | Everything else |
| **Reset** | Clear the conversation, after a confirmation |

## Choosing a model

Set it under **Settings > API**.

| API mode | Cost | Notes |
|---|---|---|
| OpenRouter (default) | Free with `:free` models | If a free model is busy, others are asked |
| OpenAI | Paid per use | The model you pick is the only one used |
| Custom | Free if you run it yourself | Give the full URL, for example `http://localhost:1234/v1/responses` |

Free models come and go and are often full, so a reply can take a while. For backups, add a free Gemini or Groq key under **Settings > Character > Extras**. Backups are used only while a `:free` OpenRouter model is selected.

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

**Chess** offers a normal game, the championship (candidates' matches, then a title match) and watching two club members play. **PGN** copies the game and opens the folder with all of them.

**Poem:** pick words, or write it yourself.

**Study:** 25 or 50 minutes during which the character stays quiet.

**Scenes** (**••• > Group > Scenes**): club meeting, poem sharing, movie night, and an argument if Yuri and Natsuki are both there.

**Music:** the soundtrack from your copy of the game, with play, skip, shuffle and volume.

## When they speak first

A character may start a conversation after 20 to 60 quiet minutes, and another member may visit every 30 to 60 minutes. The wait grows, up to eight times, while you don't answer. Nothing happens during full-screen apps or while you are away from the computer.

Each of these uses a request. If your model costs money, turn on **••• > Quiet**.

## Memory and history

- **History** is the conversation, kept per character. **Reset** clears it.
- **Memory** is a short list of facts about you that a character chose to keep. Reset does not clear it. Use **Settings > User > Forget memories**.

## Outfits and chess networks

Releases do not include fan art or third-party networks. DDLC AfterDesk works without them.

**Outfits:** put an outfit's sprites in a folder with its name under `assets\images\<character>\`. Ask the artist what their terms are before you share their work. [Credits](CREDITS.md) lists the names DDLC AfterDesk knows.

**Chess:** to make the opponent play more like a person, put `maia-1100.pb`, `maia-1300.pb`, `maia-1500.pb` and `maia-1900.pb` from [Maia Chess](https://github.com/CSSLab/maia-chess) (GPL-3.0) in `assets\chess`. Without them the built-in engine is used.

## Privacy

**Sent to the AI service:** your message, the character's instructions, your name and pronouns, recent history and remembered facts. With backup keys, Gemini or Groq receive the same when asked. A local model receives it on your own computer.

**Private mode** (**Settings > Character > Extras**, on by default) removes email addresses, keys and card, account and phone numbers. It asks OpenRouter to use providers that do not collect data, and tells OpenAI not to store the request. One exception: the default free model, `prime-intellect/intellect-4:free`, is allowed although its provider may train on free messages. Choose another model if that matters to you.

**Songs** (on by default) lets the character know what your music player is playing. **Discord Rich Presence** (on by default) shows on your profile that the app is running.

**On your computer**, in `%APPDATA%\DDLCDesktop`:

| File | Contents |
|---|---|
| `config.json` | Settings |
| `data\chat_sessions.json` | Conversations, not encrypted |
| `data\memories.json` | Remembered facts, not encrypted |
| `data\keepsakes.json` | When you first met, chess results, where you said you went |
| `log.txt` | Errors and technical details |

API keys are kept in the Windows Credential Manager. Read `log.txt` before you share it: unreadable replies are logged in full.

## Troubleshooting

| Problem | Try this |
|---|---|
| The character says they lost their train of thought | No model could answer. Your text is still there, so send it again in a minute |
| This happens all day | The free daily limit may be used up. Add a backup key |
| "User not found" | The OpenRouter key is wrong. Enter it again |
| Nobody speaks first | Check that **Quiet** is off and nothing is full screen |
| Settings or chats are gone | Quit, then look for a `.bak` file next to the original |
| Starting the app does nothing | It is already running; check the tray |

Report bugs in [Issues](https://github.com/gabrielemantovani/DDLCDesktop/issues).
