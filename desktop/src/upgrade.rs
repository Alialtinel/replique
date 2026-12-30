use std::{fs, io, path::Path};
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};

pub const SUBTITLES: &str = "Replique/Subtitles";

// Move whole directories before WebView2 opens any files. Never merge browser
// databases, overwrite an existing profile, or follow a redirected legacy path.
fn relocate(source: &Path, dest: &Path) -> io::Result<()> {
    if !source.try_exists()? || dest.try_exists()? {
        return Ok(());
    }
    if !source.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("Unexpected data directory"));
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(source, dest)
}

fn folders(root: &Path, identifier: &str) -> io::Result<()> {
    relocate(&root.join("org.duoline.studio"), &root.join(identifier))?;
    let old = root.join("Duoline");
    if old.try_exists()? && old.symlink_metadata()?.is_dir() {
        relocate(&old.join("Subtitles"), &root.join(SUBTITLES))?;
        // Only succeeds when the previous storage folder is empty.
        let _ = fs::remove_dir(old);
    }
    Ok(())
}

fn warn(message: &str) {
    let body: Vec<_> = message.encode_utf16().chain([0]).collect();
    let title: Vec<_> = "Réplique".encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
}

pub fn before_webview(identifier: &str) {
    if let Some(root) = std::env::var_os("LOCALAPPDATA") {
        if folders(Path::new(&root), identifier).is_err() {
            warn("Réplique could not move the previous app data. Close any earlier version and retry.");
            // Opening a new empty profile here would prevent a safe retry.
            std::process::exit(1);
        }
    }
    if crate::vault::upgrade().is_err() {
        warn("Réplique could not finish updating Windows Credential Manager. Check the OpenSubtitles account in Settings. Local files are still available.");
    }
}

#[test]
fn upgrades_only_owned_folders_and_keeps_existing_profiles() {
    let root = std::env::temp_dir().join(format!("replique-upgrade-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let id = "org.replique.studio";
    let previous = root.join("org.duoline.studio");
    let cache = root.join("Duoline/Subtitles");
    fs::create_dir_all(&cache).unwrap();
    fs::create_dir(&previous).unwrap();
    fs::write(previous.join("profile"), b"original").unwrap();
    fs::write(cache.join("test.json"), b"{}").unwrap();
    fs::write(root.join("Duoline/unrelated"), b"keep").unwrap();
    folders(&root, id).unwrap();
    assert!(!previous.exists() && !cache.exists());
    assert_eq!(
        fs::read(root.join(SUBTITLES).join("test.json")).unwrap(),
        b"{}"
    );
    fs::create_dir(&previous).unwrap();
    fs::write(previous.join("profile"), b"older").unwrap();
    folders(&root, id).unwrap();
    assert_eq!(
        fs::read(root.join(id).join("profile")).unwrap(),
        b"original"
    );
    assert_eq!(fs::read(previous.join("profile")).unwrap(), b"older");
    assert_eq!(fs::read(root.join("Duoline/unrelated")).unwrap(), b"keep");
    fs::remove_dir_all(root).unwrap();
}
