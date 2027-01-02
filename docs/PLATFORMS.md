# Platforms

AfterDesk runs on **Windows 10 and 11 only**. There is no Linux or macOS build, and no date for one.

Most of the app is portable Rust (window, drawing, sound, tray, key storage libraries), and it already has a basic fallback for the window on other systems. A port still needs:

| Area | Today | To do |
|---|---|---|
| Transparent, click-through character window | Windows calls | Write and test it for Linux (X11 and Wayland differ) and macOS |
| Saved keys | Windows Credential Manager | Keychain on macOS, Secret Service on Linux |
| Song detection | Windows media controls | MPRIS on Linux, another route on macOS |
| Installer, uninstaller | .NET for Windows | Replace with packages for each system |
| Updater | Windows-specific | Adapt, or leave updates to the package |
| Game files | Found in Windows folders | Find them in each system's folders |

Help with a port is welcome: open an issue first.
