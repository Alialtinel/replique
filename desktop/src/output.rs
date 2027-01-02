use crate::{subs, Result, V};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Ass,
    Srt,
    ColorSrt,
    WebVtt,
}

impl Format {
    pub fn parse(value: &V) -> Result<Self> {
        match value.as_str() {
            None if value.is_null() => Ok(Self::Ass), // Original ASS export request.
            Some("ass") => Ok(Self::Ass),
            Some("srt") => Ok(Self::Srt),
            Some("srt-color") => Ok(Self::ColorSrt),
            Some("vtt") => Ok(Self::WebVtt),
            _ => Err("Choose ASS, SRT or WebVTT.".into()),
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Ass => "ass",
            Self::Srt | Self::ColorSrt => "srt",
            Self::WebVtt => "vtt",
        }
    }

    #[cfg(test)]
    pub fn render(self, rows: &[V]) -> Result<String> {
        self.render_styled(rows, &V::Null)
    }

    pub fn render_styled(self, rows: &[V], appearance: &V) -> Result<String> {
        if rows.is_empty() {
            return Err("Generate subtitles first.".into());
        }
        // A preview contains the validated timing of its base track, up to 100 hours.
        let mut cues = Vec::new();
        for row in rows {
            let start = row["start"].as_u64().ok_or("Missing cue start.")?;
            let end = row["end"].as_u64().ok_or("Missing cue end.")?;
            if start >= end || end > 360_000_000 {
                return Err("Invalid cue times.".into());
            }
            if self != Self::Ass {
                cues.push((start, end, &row["chunks"]));
            }
        }
        if self == Self::Ass {
            if !appearance.is_null() {
                return crate::appearance::ass(rows, appearance);
            }
            return subs::ass(rows);
        }
        let vtt = self == Self::WebVtt;
        let mut out = String::new();
        let separator = if vtt { '.' } else { ',' };
        if vtt {
            // Imported SRT can be out of order. WebVTT requires nondecreasing start times.
            cues.sort_by_key(|cue| cue.0);
            out.push_str("WEBVTT\n\n");
        }
        for (i, (start, end, chunks)) in cues.into_iter().enumerate() {
            if !vtt {
                out.push_str(&format!("{}\n", i + 1));
            }
            let start = stamp(start, separator);
            let end = stamp(end, separator);
            out.push_str(&format!("{start} --> {end}\n"));
            // The preview already chose the top and bottom lines. A missing line
            // must not introduce a blank line, which would end the cue.
            let mut has_text = false;
            for k in [1, 0] {
                let line = render_line(&chunks[k], self == Self::ColorSrt)?;
                if !line.trim().is_empty() {
                    out.push_str(&line);
                    out.push('\n');
                    has_text = true;
                }
            }
            if !has_text {
                return Err("Missing cue text.".into());
            }
            out.push('\n');
        }
        Ok(if vtt { out } else { out.replace('\n', "\r\n") })
    }

    pub fn save_copy(self, file: &Path, data: &str) -> Result<()> {
        if !file.is_absolute() || !has_extension(file, self.extension()) {
            return Err(format!("Use the .{} extension.", self.extension()));
        }
        let f = fs::File::create_new(file).map_err(|e| match e.kind() {
            ErrorKind::AlreadyExists => "File already exists. Choose a new name.",
            _ => "Cannot create the file. Choose a different name or folder.",
        })?;
        write_created(f, file, data)
    }
}

fn render_line(chunks: &V, colors: bool) -> Result<String> {
    let mut line = String::new();
    for chunk in chunks.as_array().ok_or("Invalid cue lines.")? {
        let text = chunk[0].as_str().ok_or("Invalid subtitle text.")?;
        let color = chunk[1].as_str().unwrap_or("");
        let colored = colors && crate::appearance::highlight(color) && !text.trim().is_empty();
        if colored {
            line.push_str(&format!("<font color=\"{color}\">"));
        }
        // Only the renderer may insert markup or cue boundaries.
        for c in text.chars() {
            match c {
                '&' => line.push_str("&amp;"),
                '<' => line.push_str("&lt;"),
                '>' => line.push_str("&gt;"),
                '\r' | '\n' | '\0' => line.push(' '),
                _ => line.push(c),
            }
        }
        if colored {
            line.push_str("</font>");
        }
    }
    Ok(line)
}

fn stamp(ms: u64, separator: char) -> String {
    format!(
        "{:02}:{:02}:{:02}{separator}{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1_000 % 60,
        ms % 1_000
    )
}

fn has_extension(file: &Path, ext: &str) -> bool {
    file.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
}

pub fn saved_subtitle(file: &Path) -> bool {
    file.is_absolute()
        && ["ass", "srt", "vtt"]
            .iter()
            .any(|ext| has_extension(file, ext))
        && file.is_file()
}

// Only called with a handle obtained by create_new, never an existing file.
fn write_created(mut f: fs::File, file: &Path, data: &str) -> Result<()> {
    if let Err(e) = f.write_all(data.as_bytes()).and_then(|_| f.flush()) {
        drop(f);
        let _ = fs::remove_file(file);
        return Err(format!("Could not finish the subtitle file. {e}"));
    }
    Ok(())
}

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
            Ok(f) => {
                write_created(f, &file, data)?;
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
    use crate::json;

    #[test]
    fn saves_reviewed_dialogue_in_display_order_with_millisecond_timing() {
        let edited = json!({
            "en":"Not yet.", "fr":"Pas encore, Zoé.", "start":59999, "end":60003,
            "groups":[{"en":["Not"],"fr":["Pas"],"confidence":1}]
        });
        let rows = [
            crate::api(0, "/review", edited).unwrap(),
            json!({"start":3601005,"end":3602123,"chunks":[[["Wait.",""]],[]],"missing":true}),
        ];
        let srt = Format::Srt.render(&rows).unwrap();
        assert_eq!(
            srt,
            "1\r\n00:00:59,999 --> 00:01:00,003\r\nPas encore, Zoé.\r\nNot yet.\r\n\r\n\
                         2\r\n01:00:01,005 --> 01:00:02,123\r\nWait.\r\n\r\n"
        );
        let vtt = Format::WebVtt.render(&rows).unwrap();
        assert_eq!(
            vtt,
            "WEBVTT\n\n00:00:59.999 --> 00:01:00.003\nPas encore, Zoé.\nNot yet.\n\n\
                         01:00:01.005 --> 01:00:02.123\nWait.\n\n"
        );
        let styled = Format::ColorSrt.render(&rows).unwrap();
        assert!(styled.contains(
            "<font color=\"#6EE7FF\">Pas</font> encore, Zoé.\r\n\
                                 <font color=\"#6EE7FF\">Not</font> yet."
        ));
        assert_eq!(
            subs::parse(styled.as_bytes()).unwrap(),
            subs::parse(srt.as_bytes()).unwrap()
        );
        assert_eq!(
            Format::Ass.render(&rows).unwrap(),
            subs::ass(&rows).unwrap()
        );
    }

    #[test]
    fn webvtt_keeps_equal_starts_in_order_and_preserves_overlaps() {
        let cue = |start, text| json!({"start":start,"end":10,"chunks":[[[text,""]],[]]});
        let rows = [cue(3, "C"), cue(1, "A"), cue(1, "B")];
        let text = Format::WebVtt.render(&rows).unwrap();
        assert_eq!(
            text,
            "WEBVTT\n\n00:00:00.001 --> 00:00:00.010\nA\n\n\
                          00:00:00.001 --> 00:00:00.010\nB\n\n\
                          00:00:00.003 --> 00:00:00.010\nC\n\n"
        );
    }

    #[test]
    fn text_cannot_add_markup_or_extra_cues() {
        let rows = [json!({"start":0,"end":10,
            "chunks":[[["A & B --> C",""]],[["<b>\r\n\nD","red\">oops"]]],
            "source":"private metadata"
        })];
        for format in [Format::Srt, Format::ColorSrt, Format::WebVtt] {
            let text = format.render(&rows).unwrap().replace('\r', "");
            assert!(text.contains("&lt;b&gt;   D\nA &amp; B --&gt; C\n\n"));
            assert_eq!(text.matches("-->").count(), 1);
            assert!(!text.contains('<'));
            assert!(!text.contains("private metadata"));
        }
    }

    #[test]
    fn rejects_invalid_formats_and_malformed_cues() {
        assert!(Format::parse(&json!("html")).is_err());
        assert!(Format::parse(&V::Null).unwrap() == Format::Ass);
        assert!(Format::WebVtt.render(&[]).is_err());
        assert!(Format::Srt
            .render(&[json!({"start":100,"end":10})])
            .is_err());
        assert!(Format::Srt
            .render(&[json!({"start":1,"end":10,"chunks":[[],[]]})])
            .is_err());
        assert!(Format::WebVtt
            .render(&[json!({"start":1,"end":10,"chunks":[[[]],[]]})])
            .is_err());
        assert!(crate::api(0, "/export", json!({"path":"Example.mp4","format":"srt"})).is_err());
    }

    #[test]
    fn save_as_requires_a_fresh_file_with_the_right_extension() {
        let dir = std::env::temp_dir().join(format!("replique-copy-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for (name, ext) in [
            ("srt", "srt"),
            ("srt-color", "srt"),
            ("vtt", "vtt"),
            ("ass", "ass"),
        ] {
            let format = Format::parse(&json!(name)).unwrap();
            assert_eq!(format.extension(), ext);
            let file = dir.join(format!("Étude.{}", ext.to_uppercase()));
            assert!(!saved_subtitle(&file));
            format.save_copy(&file, "Première").unwrap();
            assert!(saved_subtitle(&file));
            assert!(format.save_copy(&file, "Overwrite").is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), "Première");
            fs::remove_file(file).unwrap();
        }
        let wrong = dir.join("test.ass");
        assert!(Format::Srt.save_copy(&wrong, "Mismatch").is_err());
        assert!(!wrong.exists());
        fs::remove_dir(dir).unwrap();
    }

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
