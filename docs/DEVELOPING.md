# Development

## Layout

| Path | What |
|---|---|
| `DDLCDesktop/` | The app (Rust) |
| `Updater/` | The updater (Rust) |
| `Installer/`, `Uninstaller/` | Windows installer and uninstaller (.NET) |
| `scripts/build.ps1` | Builds the release zip and offline installer |

Inside `DDLCDesktop/src`:

| Path | What |
|---|---|
| `ai/` | Requests, model order, replies, private mode |
| `character/` | Prompts, expressions, poses, outfits |
| `controller/` | Conversation, menus, activities, idle behaviour |
| `games/` | Rules and opponents |
| `history/` | Conversations, memories and keepsakes on disk |
| `render/`, `ui/`, `platform/` | Drawing, layout and the window |
| `story.rs` | Lines that need no model |

## Run

You need Rust (MSVC toolchain) and an installed copy of the app, which provides the game's assets. They are not in this repository.

```powershell
cd DDLCDesktop
$env:DDLC_DESKTOP_ROOT = "C:\path\to\installed\app"
$env:DDLC_DESKTOP_DATA = "$env:TEMP\afterdesk-dev"
$env:DDLC_DESKTOP_ISOLATED = "1"
cargo run
```

The last two lines keep your own chats, settings and keys out of the test copy.

## Test

```powershell
cd DDLCDesktop
cargo test
```

## Release

1. Set the same version in `DDLCDesktop/Cargo.toml` and `Updater/Cargo.toml`.
2. Update `CHANGELOG.md`.
3. Push a tag such as `v4.0.0`. GitHub Actions builds the files and creates a draft release.
4. Install the draft on a clean Windows user account, then publish it.

`scripts/build.ps1` also builds locally and needs the .NET 10 SDK.

## Rules for game files

Never commit game files or sprite sheets. Screenshots of the running app, like those in `docs/screenshots`, are fine. Do not add fan art or networks to a release without checking their licence.
