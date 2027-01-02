#![cfg_attr(not(test), windows_subsystem = "windows")]
mod acquire;
mod appearance;
mod audio;
mod identify;
mod fast;
mod expanded;
mod local;
mod output;
mod pipeline;
mod provider;
mod subs;
mod upgrade;
mod validate;
mod vault;
use output::Format;
use serde_json::{json, Value as V};
use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};
use subs::Result;
use tauri::{Emitter, Manager};
use windows_sys::Win32::UI::Controls::Dialogs::*;
fn home() -> PathBuf {
    std::env::current_exe().unwrap().parent().unwrap().into()
}
fn cmd(name: &str) -> Command {
    let local = home().join(format!("{name}.exe"));
    let mut c = if name == "curl" {
        Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/curl.exe"),
        )
    } else if local.exists() {
        Command::new(local)
    } else if name == "vlc" && Path::new(r"C:\Program Files\VideoLAN\VLC\vlc.exe").exists() {
        Command::new(r"C:\Program Files\VideoLAN\VLC\vlc.exe")
    } else {
        if name == "vlc" && home().join("VLC/vlc.exe").exists() {
            Command::new(home().join("VLC/vlc.exe"))
        } else {
            Command::new(name)
        }
    };
    c.creation_flags(0x08000000);
    c
}
fn pick(owner: isize, kind: &str, save: Option<Format>) -> String {
    let mut file = [0u16; 32768];
    let filter: Vec<u16> = match save {
        Some(Format::Ass) => "ASS subtitles\0*.ass\0\0",
        Some(Format::WebVtt) => "WebVTT subtitles\0*.vtt\0\0",
        None if kind == "video" => {
            "Video\0*.mp4;*.mkv;*.avi;*.mov;*.webm;*.m4v;*.ts\0All files\0*.*\0\0"
        }
        _ => "SubRip subtitles\0*.srt\0\0",
    }
    .encode_utf16()
    .collect();
    unsafe {
        let mut p: OPENFILENAMEW = std::mem::zeroed();
        p.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as _;
        p.hwndOwner = owner as _;
        p.lpstrFile = file.as_mut_ptr();
        p.nMaxFile = file.len() as _;
        p.lpstrFilter = filter.as_ptr();
        p.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
        let ok = if let Some(format) = save {
            let suffix = format.extension();
            let ext: Vec<_> = format!("{suffix}\0").encode_utf16().collect();
            p.lpstrDefExt = ext.as_ptr();
            for (i, c) in format!("Replique.en-fr.{suffix}").encode_utf16().enumerate() {
                file[i] = c
            }
            GetSaveFileNameW(&mut p)
        } else {
            p.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut p)
        };
        if ok == 0 {
            return String::new();
        }
    }
    String::from_utf16_lossy(&file[..file.iter().position(|x| *x == 0).unwrap()])
}
fn media(path: &str, track: Option<u64>) -> Result<V> {
    let mut c = cmd("ffmpeg");
    c.args([
        "-nostdin",
        "-hide_banner",
        "-protocol_whitelist",
        "file,pipe",
        "-i",
        path,
    ]);
    if let Some(id) = track {
        c.args(["-map", &format!("0:{id}"), "-f", "srt", "pipe:1"]);
    }
    let o = c
        .output()
        .map_err(|_| "Place ffmpeg.exe beside Réplique to read embedded subtitles.")?;
    if track.is_some() {
        if !o.status.success() {
            return Err("Cannot extract this track. Choose a text track or import SRT.".into());
        }
        return subs::parse(&o.stdout);
    }
    let mut tracks = vec![];
    for line in String::from_utf8_lossy(&o.stderr).lines() {
        if let Some(t) = line
            .trim()
            .strip_prefix("Stream #0:")
            .filter(|s| s.contains("Subtitle:"))
        {
            if let Ok(id) = t
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .unwrap()
                .parse::<u64>()
            {
                tracks.push(json!({"id":id,"label":t}))
            }
        }
    }
    Ok(V::Array(tracks))
}
fn api(owner: isize, route: &str, mut v: V) -> Result<V> {
    if route == "/pair" {
        for lang in ["en", "fr"] {
            if let Some(rows) = v.get_mut(lang).and_then(V::as_array_mut) {
                subs::merge_intervals(rows);
            }
        }
    }
    let path = v["path"].as_str().unwrap_or("");
    let arr = |k: &str| v[k].as_array().map(Vec::as_slice).unwrap_or(&[]);
    match route {
        "/pick" => Ok(json!(pick(owner, v["kind"].as_str().unwrap_or(""), None))),
        "/srt" => {
            if !path.to_lowercase().ends_with(".srt") {
                return Err("Select an SRT file.".into());
            }
            subs::parse(&std::fs::read(path).map_err(|e| e.to_string())?)
        }
        "/media" => media(path, v["track"].as_u64()),
        "/audio_sync" => Ok(audio::check(path, v["duration"].as_u64(), arr("rows"))),
        "/review" => subs::paint(&v, &v),
        "/pair" => {
            let (en, fr) = (arr("en"), arr("fr"));
            let ms = v["duration"].as_u64();
            for (lang, rows) in [("English", en), ("French", fr)] {
                if !rows.is_empty() {
                    validate::length(rows, ms).map_err(|e| format!("{lang} track. {e}"))?
                }
            }
            if !en.is_empty() && !fr.is_empty() {
                let (adjusted, stats) = validate::synchronize(en, fr)?;
                return Ok(json!({"rows":subs::pair(en,&adjusted),"validation":stats}));
            }
            Ok(json!({"rows":subs::pair(en,fr)}))
        }

        "/account" => vault::manage(&v),
        "/auto" => acquire::obtain(&v),
        "/titles" => identify::find(v["query"].as_str().unwrap_or(""), &vault::account()?),
        "/match_local" => match v["method"].as_str() {
            Some("model") => expanded::batch(&v),
            Some("dictionary") => fast::batch(&v),
            _ => Err("Choose a local matching method.".into()),
        },
        "/search" => {
            let mut a = vault::account()?;
            for k in ["file", "query", "lang", "choice"] {
                a[k] = v[k].clone()
            }
            if a["file"].is_u64() {
                provider::login(&mut a)?;
            }
            provider::opensubs(&a)
        }
        "/export" => {
            let format = Format::parse(&v["format"])?;
            if !path.is_empty() && format != Format::Ass {
                return Err("Only ASS can be saved automatically beside the video.".into());
            }
            let data = format.render_styled(arr("rows"), &v["appearance"])?;
            if !path.is_empty() {
                return output::beside_video(Path::new(path), &data).map(|file| json!(file));
            }
            let dest = pick(owner, "", Some(format));
            if dest.is_empty() {
                return Ok(V::Null);
            }
            format.save_copy(Path::new(&dest), &data)?;
            Ok(json!(dest))
        }
        "/open_subtitle" => {
            if !output::saved_subtitle(Path::new(path)) {
                return Err("File moved or missing. Choose the video or import the tracks again.".into());
            }
            Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/notepad.exe"))
                .arg(path)
                .spawn()
                .map_err(|_| "Cannot open Notepad. Use Show in folder instead.")?;
            Ok(V::Null)
        }
        "/reveal" => {
            let file = Path::new(path);
            if !output::saved_subtitle(file) {
                return Err("The subtitle file is missing. Save a copy first.".into());
            }
            Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("explorer.exe"))
                .arg("/select,")
                .arg(file)
                .spawn()
                .map_err(|e| format!("Cannot open File Explorer. {e}"))?;
            Ok(V::Null)
        }
        "/play" => {
            if !Path::new(path).is_file()
                || !v["sub"]
                    .as_str()
                    .is_some_and(|s| output::saved_subtitle(Path::new(s)))
            {
                return Err("Select a video and export subtitles first.".into());
            }
            cmd("vlc")
                .arg("--sub-file")
                .arg(v["sub"].as_str().unwrap())
                .arg(path)
                .spawn()
                .map_err(|_| {
                    "VLC was not found. Open the saved file through VLC’s Subtitle menu."
                })?;
            Ok(V::Null)
        }

        _ => Err("Unknown operation".into()),
    }
}

type Engine = Mutex<local::Engine>;

#[tauri::command]
async fn run(window: tauri::WebviewWindow, op: String, data: V) -> Result<V> {
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || {
        let mut v = data;
        if matches!(op.as_str(), "translate" | "check" | "align" | "verify") {
            if v["mode"] == "local" {
                window
                    .state::<Engine>()
                    .lock()
                    .map_err(|_| "Local engine unavailable")?
                    .prepare(&mut v)?;
            }
            pipeline::execute(&op, &v)
        } else {
            api(owner, &format!("/{op}"), v)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
fn main() {
    let context = tauri::generate_context!();
    upgrade::before_webview(&context.config().identifier);
    let app = tauri::Builder::default()
        .manage(Engine::default())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                if let Some(path) = paths.first() {
                    let _ = window.emit("replique-drop", path);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![run])
        .build(context)
        .expect("Unable to start Réplique");
    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event {
            if let Ok(mut engine) = app.state::<Engine>().lock() {
                *engine = local::Engine::default();
            }
        }
    });
}
