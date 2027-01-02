# Security

Only the newest release gets fixes.

Report a vulnerability privately through [GitHub's report form](https://github.com/gabrielemantovani/DDLC-AfterDesk/security/advisories/new). Please do not open a public issue or post it on Discord.

AfterDesk has had no third-party security audit.

## Threat model

### What leaves your computer

| To | What | When |
|---|---|---|
| The model service you chose (OpenRouter, OpenAI or your own server) | Your message, the character's instructions, your name, pronouns and language, recent history, remembered facts, and the song playing if **Songs** is on | When a reply is written, including when a character speaks first |
| Groq or Google, if you added that backup key | The same, possibly with less history | When a free OpenRouter model is selected and a backup is asked |
| OpenRouter or OpenAI | Your API key, to check it works | When you enter or check a key |
| GitHub | A request for the latest version | On start, unless turned off under **Settings > Updates** |
| GitHub | The new version's download, installed at the next start | When there is one, unless **Silent updates** is off |
| Discord (the app on your PC) | That AfterDesk is running | While **Discord status** is on |
| GitHub | Downloads of the chess networks and outfits | During installation |

Connections to these services use HTTPS. A custom server given as `http://` is not encrypted on the way.

In **Custom** mode a saved API key is sent to the address you entered. Only enter servers you trust, or remove the key first.

### Private mode

On by default (**Settings > Character > Extras**). It:

- replaces email addresses, key-like codes and card, account and phone numbers before sending;
- asks OpenRouter for providers that do not collect or train on your messages;
- asks OpenAI not to store the request.

It does **not** hide the rest of your message. Names, addresses, health or anything else you type is read by the model service. The filter works on patterns and can miss things. What Groq and Google keep is decided by their own terms. A local model is the only way to keep messages on your computer.

In 4.1.0 the default model, `prime-intellect/intellect-4:free`, is exempt from the no-collection request: its provider may train on free messages.

### What is stored on your computer

- Chats, remembered facts and settings are files in `%APPDATA%\AfterDesk` (`%APPDATA%\DDLCDesktop` in 4.1.0), plain text by default.
- From 5.0.0, **Settings > User > Encrypt chats** (off by default) seals the chat history and its journal, memories, keepsakes and their `.bak` copies to your Windows account with Windows' own data protection (DPAPI). Other accounts and copied files cannot read them; if the account is lost or reset, they are gone. It does **not** cover `log.txt`, `config.json`, saved chess games, copies you made yourself, or the old `DDLCDesktop` folder left from 4.x, which keeps readable chats. A program running as you can still open them.
- API keys are kept in the Windows Credential Manager. This keeps them out of the files, but a program running as you can still ask Windows for them.
- `log.txt` holds errors and technical details. Read it before sharing. 4.1.0 also logs replies it could not read.

### If a key leaks

1. Revoke it where you made it: [OpenRouter](https://openrouter.ai/settings/keys), [OpenAI](https://platform.openai.com/api-keys), [Groq](https://console.groq.com/keys) or [Google](https://aistudio.google.com/apikey).
2. Make a new one and enter it in the app.
3. Check the service's usage page for requests you did not make. With a paid key, set a spending limit.

A leaked key lets someone use your quota or your credit. It does not give access to the chats on your computer.

### Downloads

The releases are not code-signed. Download only from [this repository's releases](https://github.com/gabrielemantovani/DDLC-AfterDesk/releases). From 5.0.0, compare the file's SHA-256 with `SHA256SUMS.txt` on the release.

## Silent updates

Release builds download the next stable version and install it at the following start. The download must match the SHA-256 that GitHub publishes for it, and the old version comes back if the new one crashes while starting. The files are not code-signed, so this does not protect you from a release published by someone who has taken over the GitHub account. Turn **Settings > Updates > Silent updates** off to choose each update yourself.
