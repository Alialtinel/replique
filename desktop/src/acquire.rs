use crate::{json, media, provider, subs::parse, vault, Result, V};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    thread,
};

fn title(stem: &str) -> (String, String) {
    let mut words = vec![];
    let mut params = String::new();
    let normalized = stem.replace(['.', '_', '[', ']', '(', ')'], " ");
    for w in normalized.split_whitespace() {
        let x = w.to_lowercase();
        if !words.is_empty() {
            if let Some((s, e)) = x.strip_prefix('s').and_then(|t| t.split_once('e')) {
                if let (Ok(s), Ok(e)) = (s.parse::<u32>(), e.parse::<u32>()) {
                    params = format!("&season_number={s}&episode_number={e}");
                    break;
                }
            }
            if x.len() == 4 && x.parse::<u32>().is_ok_and(|y| (1900..2100).contains(&y)) {
                params = format!("&year={x}");
                break;
            }
            if matches!(
                x.as_str(),
                "wmovies"
                    | "720p"
                    | "1080p"
                    | "2160p"
                    | "480p"
                    | "4k"
                    | "bluray"
                    | "brrip"
                    | "webrip"
                    | "web-dl"
                    | "web"
                    | "hdtv"
                    | "x264"
                    | "x265"
                    | "dvdrip"
                    | "yify"
                    | "yts"
                    | "hdr"
                    | "remux"
                    | "hevc"
            ) {
                break;
            }
        }
        words.push(w);
    }
    (words.join(" ").trim_matches([' ', '-']).into(), params)
}
// OpenSubtitles movie identifier. Only the first and last 64 KiB are read.
fn movie_id(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len < 131072 {
        return None;
    }
    let mut sum = len;
    for pos in [0, len - 65536] {
        let mut buf = vec![0; 65536];
        file.seek(SeekFrom::Start(pos)).ok()?;
        file.read_exact(&mut buf).ok()?;
        for chunk in buf.chunks_exact(8) {
            sum = sum.wrapping_add(u64::from_le_bytes(chunk.try_into().unwrap()))
        }
    }
    Some(format!("{sum:016x}"))
}
fn words(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
#[cfg(test)]
fn best(list: &V, title: &str, stem: &str, lang: &str) -> Option<(u64, String)> {
    ranked(list, title, stem, lang, "").into_iter().next()
}
fn ranked(list: &V, title: &str, stem: &str, lang: &str, reference: &str) -> Vec<(u64, String)> {
    let mut choices = vec![];
    for hit in list.as_array().into_iter().flatten() {
        let a = &hit["attributes"];
        let info = &a["feature_details"];
        if a["language"].as_str() != Some(lang) || a["foreign_parts_only"] == true {
            continue;
        }
        let matched = a["moviehash_match"] == true;
        let exact = [
            "title",
            "movie_name",
            "feature_title",
            "parent_title",
            "original_title",
        ]
        .iter()
        .any(|k| info[*k].as_str().is_some_and(|s| words(s) == words(title)));
        let Some(files) = a["files"].as_array() else {
            continue;
        };
        if files.len() != 1 {
            continue;
        }
        let f = &files[0];
        let Some(id) = f["file_id"].as_u64() else {
            continue;
        };
        let name = f["file_name"]
            .as_str()
            .or_else(|| a["release"].as_str())
            .unwrap_or("Subtitle");
        let same = words(name.trim_end_matches(".srt")) == words(stem);
        if !(matched || exact || same) {
            continue;
        }
        let release = |s: &str| {
            words(s)
                .trim_end_matches("srt")
                .trim_end_matches("en")
                .trim_end_matches("fr")
                .to_owned()
        };
        let matched_release = release(reference).len() > words(title).len() + 4
            && release(reference) == release(name);
        let score = (
            matched,
            same,
            matched_release,
            a["machine_translated"] != true,
            a["ai_translated"] != true,
            a["hearing_impaired"] != true,
            a["fps"].as_f64().unwrap_or(0.) > 0.,
            a["from_trusted"] == true,
            a["download_count"].as_u64().unwrap_or(0),
        );
        choices.push((score, id, name.to_string()))
    }
    choices.sort_by(|a, b| b.0.cmp(&a.0));
    choices
        .into_iter()
        .map(|(_, id, name)| (id, name))
        .collect()
}
fn cache(id: &str, lang: &str) -> Option<PathBuf> {
    if id.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join(crate::upgrade::SUBTITLES)
            .join(format!("{id}.{lang}.json")),
    )
}
fn local(path: &Path, id: &str, lang: &str, tracks: &V) -> Option<V> {
    let stem = path.file_stem()?.to_str()?;
    let codes = if lang == "en" {
        &["en", "eng", "english"][..]
    } else {
        &["fr", "fra", "fre", "french"][..]
    };
    for c in codes {
        for sep in [".", "_", " "] {
            let p = path.with_file_name(format!("{stem}{sep}{c}.srt"));
            if let Some(cues) = fs::read(&p).ok().and_then(|b| parse(&b).ok()) {
                return Some(
                    json!({"cues":cues,"name":p.file_name()?.to_str()?,"source":"Video folder"}),
                );
            }
        }
    }
    if let Some(all) = tracks.as_array() {
        for t in all {
            let label = t["label"].as_str().unwrap_or("").to_lowercase();
            if codes.iter().any(|c| label.contains(&format!("({c})"))) && !label.contains("forced")
            {
                if let Ok(cues) = media(path.to_str()?, t["id"].as_u64()) {
                    return Some(json!({"cues":cues,"name":t["label"],"source":"Embedded"}));
                }
            }
        }
    }
    let mut data: V = serde_json::from_slice(&fs::read(cache(id, lang)?).ok()?).ok()?;
    if !data.is_object() {
        return None;
    }
    data["source"] = json!("OpenSubtitles cache");
    data["cues"]
        .as_array()?
        .iter()
        .all(|r| r["start"].is_u64() && r["end"].is_u64() && r["text"].is_string())
        .then_some(data)
}
fn check(track: &V, ms: Option<u64>, reference: Option<&V>, lang: &str) -> Result<V> {
    let cues = track["cues"].as_array().ok_or("Missing subtitles")?;
    crate::validate::length(cues, ms)?;
    if let Some(other) = reference.and_then(|x| x["cues"].as_array()) {
        let (en, fr) = if lang == "fr" {
            (other, cues)
        } else {
            (cues, other)
        };
        let (_, stats) = crate::validate::synchronize(en, fr)?;
        Ok(stats)
    } else {
        Ok(V::Null)
    }
}
fn store(id: &str, lang: &str, out: &V) {
    if let Some(p) = cache(id, lang) {
        if let Some(parent) = p.parent() {
            if fs::create_dir_all(parent).is_ok() {
                let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
                if fs::write(&tmp, out.to_string()).is_ok() {
                    let _ = fs::rename(tmp, p);
                }
            }
        }
    }
}
pub fn obtain(v: &V) -> Result<V> {
    obtain_with(v, vault::account)
}

const MAX_DOWNLOADS: usize = 3;

// Skip duplicate file IDs and the rejected local release before counting downloads.
fn attempts(
    choices: Vec<(u64, String)>,
    skipped: Option<&V>,
) -> impl Iterator<Item = (u64, String)> + '_ {
    let mut tried = std::collections::HashSet::new();
    choices
        .into_iter()
        .filter(move |(file, name)| {
            !skipped.is_some_and(|track| {
                track["file"] == *file
                    || track["name"]
                        .as_str()
                        .is_some_and(|bad| bad.to_lowercase() == name.to_lowercase())
            }) && tried.insert(*file)
        })
        .take(MAX_DOWNLOADS)
}

fn rejection(k: &str, track: &V, reason: &str) -> V {
    json!({"lang":k,"name":track["name"],"source":track["source"],"reason":reason})
}

fn obtain_with(v: &V, account: impl FnOnce() -> Result<V>) -> Result<V> {
    let path = Path::new(v["path"].as_str().ok_or("Choose a video.")?);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Invalid video name")?;
    let (t, params) = title(stem);
    let id = movie_id(path).unwrap_or_default();
    let ms = crate::validate::duration(path);
    let mut out = json!({"title":t,"duration":ms});
    let mut rejected = vec![];
    let mut missing = vec![];
    let mut skip = std::collections::HashMap::new();
    // A user-selected track is the reference, even if it is French.
    let supplied = |k: &str| v[k].as_array().is_some_and(|a| !a.is_empty());
    let order = if supplied("fr") && !supplied("en") {
        ["fr", "en"]
    } else {
        ["en", "fr"]
    };
    for k in order {
        let track = if supplied(k) {
            Some(json!({"cues":v[k],"name":"Imported","source":"Imported"}))
        } else {
            local(path, &id, k, &v["tracks"])
        };
        if let Some(found) = track {
            let other = if k == "fr" { "en" } else { "fr" };
            match check(&found, ms, Some(&out[other]), k) {
                Ok(stats) => {
                    if !stats.is_null() {
                        out["validation"] = stats
                    }
                    out[k] = found;
                    continue;
                }
                Err(reason) => {
                    if supplied(k) {
                        return Err(format!("Imported {k} track failed validation. {reason}"));
                    }
                    rejected.push(rejection(k, &found, &reason));
                    skip.insert(k, found);
                }
            }
        }
        missing.push(k);
    }
    if !missing.is_empty() {
        let mut opts = match account() {
            Ok(a) => a,
            Err(msg) => {
                out["setup"] = json!(true);
                out["message"] = json!(msg);
                out["rejected"] = json!(rejected);
                return Ok(out);
            }
        };
        opts["query"] = json!(t);
        opts["params"] = json!(params);
        if !id.is_empty() {
            opts["hash"] = json!(id)
        }
        if let Err(e) = provider::login(&mut opts) {
            out["message"] = json!(e);
            out["rejected"] = json!(rejected);
            return Ok(out);
        }
        let lists = thread::scope(|scope| {
            let jobs = missing
                .iter()
                .map(|&k| {
                    let mut arg = opts.clone();
                    arg["lang"] = json!(k);
                    (k, scope.spawn(move || provider::opensubs(&arg)))
                })
                .collect::<Vec<_>>();
            jobs.into_iter()
                .map(|(k, j)| (k, j.join().unwrap_or_else(|_| Err("Search stopped".into()))))
                .collect::<Vec<_>>()
        });
        for (k, result) in lists {
            let other = if k == "en" { "fr" } else { "en" };
            let list = match result {
                Ok(l) => l,
                Err(msg) => {
                    out[k] = json!({"error":msg});
                    continue;
                }
            };
            let reference = out[other]["name"].as_str().unwrap_or("");
            let choices = ranked(&list, &t, stem, k, reference);
            let mut error =
                format!("No verified {k} release. Try another release in OpenSubtitles.");
            for (file, name) in attempts(choices, skip.get(k)) {
                let mut arg = opts.clone();
                arg["file"] = json!(file);
                let mut track = json!({"name":name,"file":file,"source":"OpenSubtitles"});
                track["cues"] = match provider::opensubs(&arg) {
                    Ok(c) => c,
                    Err(e) => {
                        if e.contains("limit")
                            || e.contains("denied")
                            || e.contains("HTTP 429")
                            || e.contains("Network")
                        {
                            error = e;
                            break;
                        }
                        rejected.push(rejection(k, &track, &e));
                        continue;
                    }
                };
                match check(&track, ms, Some(&out[other]), k) {
                    Ok(stats) => {
                        if !stats.is_null() {
                            out["validation"] = stats
                        }
                        store(&id, k, &track);
                        out[k] = track;
                        break;
                    }
                    Err(e) => rejected.push(rejection(k, &track, &e)),
                }
            }
            if !out[k]["cues"].is_array() {
                out[k] = json!({"error":error})
            }
        }
    }
    out["rejected"] = json!(rejected);
    for k in ["en", "fr"] {
        if supplied(k) {
            out[k] = V::Null
        }
    }
    Ok(out)
}

#[test]
fn release_names() {
    assert_eq!(title("Little Fockers WMOVIES").0, "Little Fockers");
    assert_eq!(
        title("My.Show.S02E03.1080p"),
        ("My Show".into(), "&season_number=2&episode_number=3".into())
    );
    assert_eq!(title("Movie (2010) BluRay").1, "&year=2010");
}
#[test]
fn prefer_hash() {
    let a = json!({"attributes":{"language":"en","feature_details":{"title":"Little Fockers"},"files":[{"file_id":1,"file_name":"x"}]}});
    let mut b = a.clone();
    b["attributes"]["moviehash_match"] = json!(true);
    b["attributes"]["files"][0]["file_id"] = json!(2);
    assert_eq!(
        best(&json!([a, b]), "Little Fockers", "release", "en")
            .unwrap()
            .0,
        2
    );
    assert!(best(&json!([a]), "Unrelated", "release", "en").is_none());
}

#[test]
fn retry_budget_counts_only_distinct_eligible_downloads() {
    let skipped = json!({"file":2,"name":"Broken"});
    let list = [
        (1, "broken"),
        (2, "renamed"),
        (3, "a"),
        (3, "a"),
        (4, "b"),
        (5, "c"),
        (6, "d"),
    ];
    let candidates = list
        .into_iter()
        .map(|(id, name)| (id, name.to_string()))
        .collect();
    let downloads = attempts(candidates, Some(&skipped))
        .map(|(id, _)| id)
        .collect::<Vec<_>>();
    assert_eq!(downloads, [3, 4, 5]);
}

#[test]
fn automatic_download_and_cache() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("replique-check-{stamp}"));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("Example Film WMOVIES.mp4");
    let mut video = vec![0u8; 131072];
    video[..16].copy_from_slice(&stamp.to_le_bytes());
    fs::write(&path, &video).unwrap();
    let id = movie_id(&path).unwrap();
    let files = ["en", "fr"].map(|lang| cache(&id, lang).unwrap());
    assert!(files.iter().all(|p| !p.exists()));
    let request = json!({"path":path,"tracks":[]});
    let first = obtain_with(&request, || {
        Ok(json!({"api":"fixture-only","username":"example","password":"dummy"}))
    })
    .unwrap();
    let again = obtain_with(&request, || Err("should use cache".into())).unwrap();
    // Simulate a stale, structurally valid but incomplete cache entry.
    let mut stale = first["fr"].clone();
    stale["cues"] = json!([]);
    store(&id, "fr", &stale);
    let invalid = obtain_with(&request, || Err("offline".into())).unwrap();
    let manual = obtain_with(&json!({"path":path,"fr":first["fr"]["cues"]}), || {
        panic!("manual track should take precedence")
    })
    .unwrap();
    // On retry with manual French, mismatched English must be rejected, not the user's choice.
    let imported: Vec<V> = (0..60)
        .map(|i| json!({"start":i*3000,"end":i*3000+2000,"text":"Voilà"}))
        .collect();
    let retry = obtain_with(
        &json!({"path":path,"fr":imported}),
        || Err("offline".into()),
    )
    .unwrap();
    assert_eq!(fs::read(&path).unwrap(), video);
    for f in files {
        if f.exists() {
            fs::remove_file(f).unwrap()
        }
    }
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
    assert_eq!(first["en"]["cues"][0]["text"], "Hello");
    assert_eq!(first["fr"]["cues"][0]["text"], "Bonjour");
    assert_eq!(first["rejected"].as_array().unwrap().len(), 1);
    assert_eq!(first["rejected"][0]["name"], "Broken");
    for k in ["fr", "en"] {
        assert_eq!(first[k]["source"], "OpenSubtitles");
        assert_eq!(again[k]["source"], "OpenSubtitles cache");
        assert_eq!(again[k]["cues"], first[k]["cues"]);
    }
    assert_eq!(again["rejected"], json!([]));
    assert_eq!(invalid["rejected"][0]["source"], "OpenSubtitles cache");
    assert!(invalid["fr"].is_null());
    assert_eq!(manual["rejected"], json!([]));
    assert_eq!(manual["validation"]["short"], true);
    assert_eq!(retry["rejected"][0]["lang"], "en");
    assert_eq!(retry["fr"]["cues"], json!(imported));
}
