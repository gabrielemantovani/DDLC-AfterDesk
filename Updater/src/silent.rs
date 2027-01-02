//! Silent updates. `stage` downloads the next stable release while AfterDesk runs;
//! `apply-staged` swaps it in at the following start, and puts the old version back if the
//! new one crashes before its window is up. AfterDesk reads these names too
//! (services/updater.rs).
//!
//! The checksum is the one GitHub publishes for the asset. It catches a broken or altered
//! download, not a release published from a taken-over account: releases aren't signed.

use std::fs;
use std::path::Path;
use std::process::Child;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::download;
use crate::github::{Asset, GitHub};
use crate::install::{Install, SILENT_LAST, SILENT_PENDING, SILENT_SKIP, SILENT_STARTED};
use crate::package;
use crate::version::Version;

const ZIP: &str = "package.zip";
/// `<version> <sha256>`, written last: without it nothing is staged.
const META: &str = "meta";
const TRIAL_FLAG: &str = "--update-trial";

/// `false` when there is a newer version that can't be installed quietly (the folder needs
/// administrator rights, or the release has no checksum), so the app should offer it.
pub fn stage(install: &Install, github: &GitHub) -> Result<bool> {
    let latest = github.latest(false)?;
    let current = install.current_version();
    let skipped = fs::read_to_string(install.dir().join(SILENT_SKIP)).unwrap_or_default();
    if current.as_ref().is_some_and(|c| &latest.version <= c)
        || skipped.trim() == latest.version.to_string()
    {
        return Ok(true);
    }
    let Some(asset) = latest.package() else {
        return Ok(true);
    };
    let Some(sha256) = asset.sha256.as_deref() else {
        return Ok(false);
    };
    if !install.can_write() {
        return Ok(false);
    }

    let pending = install.dir().join(SILENT_PENDING);
    let meta = format!("{} {sha256}", latest.version);
    if fs::read_to_string(pending.join(META)).is_ok_and(|m| m == meta) {
        return Ok(true);
    }
    let _ = fs::remove_dir_all(&pending);
    fs::create_dir_all(&pending)?;
    download::download(github.client(), asset, &pending.join(ZIP), &mut |_, _| {})?;
    fs::write(pending.join(META), meta)?;
    Ok(true)
}

/// Installs what `stage` left, starts AfterDesk and watches it come up. AfterDesk is
/// started again whatever happens.
pub fn apply(install: &Install, github: &GitHub) -> Result<()> {
    let pending = install.dir().join(SILENT_PENDING);
    let meta = fs::read_to_string(pending.join(META)).context("No update is waiting");
    // Taken first, so a failure can't make the app hand over again at every start.
    let _ = fs::remove_file(pending.join(META));

    let result = meta.and_then(|meta| swap_and_watch(install, github, &meta));
    let _ = fs::remove_dir_all(&pending);
    if result.is_err() {
        let _ = install.launch_app(&[TRIAL_FLAG]);
    }
    result
}

fn swap_and_watch(install: &Install, github: &GitHub, meta: &str) -> Result<()> {
    let (version, sha256) = meta
        .split_once(' ')
        .context("The waiting update is damaged")?;
    let version = Version::parse(version)?;
    if install.current_version().is_some_and(|c| version <= c) {
        bail!("AfterDesk {version} isn't newer than what is installed.");
    }

    // Read again through the checksum: the file has been lying on disk since.
    let pending = install.dir().join(SILENT_PENDING);
    let zip = pending.join(ZIP);
    let asset = Asset {
        name: ZIP.into(),
        url: format!("file:{}", zip.display()),
        size: fs::metadata(&zip)?.len(),
        sha256: Some(sha256.to_string()),
    };
    let checked = pending.join("checked.zip");
    download::download(github.client(), &asset, &checked, &mut |_, _| {})?;
    let package = package::extract(&checked, &pending.join("files"))?;

    install.wait_for_app_exit(Duration::from_secs(60), || {})?;
    install.recover()?;
    let started = install.dir().join(SILENT_STARTED);
    let _ = fs::remove_file(&started);
    let trial = install.apply_on_trial(&package, &version)?;

    let came_up = install
        .launch_app(&[TRIAL_FLAG])
        .map_err(anyhow::Error::from)
        .and_then(|child| watch(child, &started));
    match came_up {
        Ok(()) => {
            trial.keep()?;
            let _ = install.refresh_old_exe();
            let _ = fs::remove_file(&started);
            // The file's own date says when.
            let _ = fs::write(install.dir().join(SILENT_LAST), version.to_string());
            Ok(())
        }
        Err(e) => {
            let _ = fs::write(install.dir().join(SILENT_SKIP), version.to_string());
            trial.undo()?;
            Err(e.context(format!(
                "AfterDesk {version} didn't start, so it was undone"
            )))
        }
    }
}

/// Waits until AfterDesk says its window is up, however long that takes. Only a crash
/// counts as failure: closing it, or finding another copy running, exits cleanly.
fn watch(mut child: Child, started: &Path) -> Result<()> {
    loop {
        if started.is_file() {
            return Ok(());
        }
        if let Some(status) = child.try_wait()? {
            if status.success() || started.is_file() {
                return Ok(());
            }
            bail!("It stopped with {status}.");
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// Against made-up folders, with tiny stand-ins for AfterDesk.
#[cfg(all(test, windows))]
mod tests {
    use std::io::Write;
    use std::process::Command;

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::install::APP_EXE;

    fn program(dir: &Path, name: &str, body: &str) -> Vec<u8> {
        let source = dir.join(format!("{name}.rs"));
        fs::write(&source, format!("fn main() {{ {body} }}")).unwrap();
        let exe = dir.join(format!("{name}.exe"));
        let built = Command::new("rustc")
            .arg(&source)
            .arg("-o")
            .arg(&exe)
            .status();
        assert!(built.unwrap().success());
        fs::read(exe).unwrap()
    }

    /// Puts a release of `app` in `releases`, with `checksum` or else the right one.
    fn publish(releases: &Path, version: &str, app: &[u8], checksum: Option<&str>) {
        let _ = fs::remove_dir_all(releases);
        fs::create_dir_all(releases).unwrap();
        let path = releases.join(format!("AfterDesk-v{version}.zip"));
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        zip.start_file(APP_EXE, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(app).unwrap();
        zip.finish().unwrap();
        let right = Sha256::digest(fs::read(&path).unwrap())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        fs::write(
            path.with_extension("zip.sha256"),
            checksum.unwrap_or(&right),
        )
        .unwrap();
    }

    #[test]
    fn a_quiet_update_installs_or_leaves_the_old_version() {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, releases) = (tmp.path().join("app"), tmp.path().join("releases"));
        fs::create_dir_all(&dir).unwrap();
        let old = program(tmp.path(), "old", "");
        let good = program(
            tmp.path(),
            "good",
            r#"std::fs::write(".update-started", "").unwrap()"#,
        );
        let crashes = program(tmp.path(), "crashes", "std::process::exit(3)");
        fs::write(dir.join(APP_EXE), &old).unwrap();
        fs::write(dir.join("manifest.json"), r#"{"version":"1.0.0"}"#).unwrap();
        let install = Install::new(dir.clone());
        let github = GitHub::new("made/up", Some(&releases)).unwrap();
        let installed = || {
            (
                install.current_version().unwrap().to_string(),
                fs::read(dir.join(APP_EXE)).unwrap(),
            )
        };
        let staged = || dir.join(SILENT_PENDING).join(META).is_file();

        // A download that doesn't match its checksum is never staged.
        publish(&releases, "1.1.0", &good, Some(&"0".repeat(64)));
        assert!(stage(&install, &github).is_err());
        assert!(!staged());

        // A staged file damaged afterwards is not installed.
        publish(&releases, "1.1.0", &good, None);
        assert!(stage(&install, &github).unwrap());
        fs::write(dir.join(SILENT_PENDING).join(ZIP), b"damaged").unwrap();
        assert!(apply(&install, &github).is_err());
        assert_eq!(installed(), ("1.0.0".into(), old.clone()));
        assert!(!staged());

        // A version that crashes at start is undone, and not tried again.
        publish(&releases, "1.1.0", &crashes, None);
        assert!(stage(&install, &github).unwrap());
        assert!(apply(&install, &github).is_err());
        assert_eq!(installed(), ("1.0.0".into(), old.clone()));
        assert!(!install.was_interrupted());
        assert!(stage(&install, &github).unwrap());
        assert!(!staged());

        // The next one installs, and settings beside it are left alone.
        fs::write(dir.join("config.json"), "mine").unwrap();
        publish(&releases, "1.2.0", &good, None);
        assert!(stage(&install, &github).unwrap());
        assert!(staged());
        assert_eq!(installed().0, "1.0.0");
        apply(&install, &github).unwrap();
        assert_eq!(installed(), ("1.2.0".into(), good));
        assert_eq!(fs::read_to_string(dir.join("config.json")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(dir.join(SILENT_LAST)).unwrap(), "1.2.0");
        assert!(!staged() && !install.was_interrupted());
    }
}
