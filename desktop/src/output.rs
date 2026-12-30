use crate::Result;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

// The old title alone should not cause a second export. Do not ignore any cue,
// style, timing, or user edit elsewhere in the file.
fn same_export(file: &Path, data: &str) -> bool {
    let Ok(meta) = fs::symlink_metadata(file) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    if meta.len() == data.len() as u64 {
        return fs::read(file).is_ok_and(|bytes| bytes == data.as_bytes());
    }
    const LEGACY: &str = "\u{feff}[Script Info]\r\nTitle: Duoline\r\n";
    let Some(rest) = data.strip_prefix("\u{feff}[Script Info]\r\nTitle: Réplique\r\n") else {
        return false;
    };
    meta.len() == (LEGACY.len() + rest.len()) as u64
        && fs::read(file)
            .is_ok_and(|bytes| bytes.strip_prefix(LEGACY.as_bytes()) == Some(rest.as_bytes()))
}

/// Only create a new ASS next to an existing video. An equivalent export can be reused.
pub fn beside_video(video: &Path, data: &str) -> Result<PathBuf> {
    if !video.is_absolute() || !video.is_file() {
        return Err("The video is no longer available.".into());
    }
    let stem = video.file_stem().ok_or("Missing video name.")?;
    for n in 1..=100 {
        let mut name = stem.to_os_string();
        name.push(".en-fr");
        if n > 1 {
            name.push(format!(" ({n})"));
        }
        name.push(".ass");
        let file = video.with_file_name(name);
        match fs::File::create_new(&file) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(data.as_bytes()).and_then(|_| f.flush()) {
                    drop(f);
                    // This invocation exclusively created the incomplete file.
                    let _ = fs::remove_file(&file);
                    return Err(format!("Could not finish the subtitle file. {e}"));
                }
                return Ok(file);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                if same_export(&file, data) {
                    return Ok(file);
                }
            }
            Err(e) => return Err(format!("Cannot save beside the video. {e}")),
        }
    }
    Err("There are already 100 subtitle versions. Choose another filename.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_existing_files_and_reuses_equal_exports() {
        let dir = std::env::temp_dir().join(format!("replique-export-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let video = dir.join("L'été.S01E03.mp4");
        assert!(beside_video(&video, "A").is_err());
        fs::write(&video, b"untouched").unwrap();
        let a = beside_video(&video, "A").unwrap();
        let b = beside_video(&video, "B").unwrap();
        assert_eq!(a, dir.join("L'été.S01E03.en-fr.ass"));
        assert_eq!(b, dir.join("L'été.S01E03.en-fr (2).ass"));
        assert_eq!(beside_video(&video, "B").unwrap(), b);
        assert_eq!(fs::read(&a).unwrap(), b"A");
        let current = crate::subs::ass(&[]).unwrap();
        let legacy = current.replacen("Title: Réplique", "Title: Duoline", 1);
        assert_ne!(current, legacy);
        fs::write(&a, &legacy).unwrap();
        assert_eq!(beside_video(&video, &current).unwrap(), a);
        assert_eq!(fs::read_to_string(&a).unwrap(), legacy);
        assert!(!same_export(&a, &current.replace("1920", "1280")));
        assert_eq!(fs::read(&video).unwrap(), b"untouched");
        for file in [a, b, video] {
            fs::remove_file(file).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
}
