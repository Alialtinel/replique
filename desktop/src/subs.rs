use serde_json::{json, Value as V};
use std::collections::HashSet;
pub type Result<T> = std::result::Result<T, String>;
fn ms(t: &str) -> Option<u64> {
    let parts: Vec<_> = t.split([':', ',', '.']).collect();
    let [h, m, s, f] = parts.as_slice() else {
        return None;
    };
    if f.len() != 3 {
        return None;
    }
    let [h, m, s, f] = [h, m, s, f].map(|n| n.parse::<u64>().unwrap_or(u64::MAX));
    (h < 100 && m < 60 && s < 60 && f < 1000).then(|| ((h * 60 + m) * 60 + s) * 1000 + f)
}
fn clean(s: &str) -> String {
    let mut t = s.split_whitespace().collect::<Vec<_>>().join(" ");
    for tag in [
        "<b>", "</b>", "<i>", "</i>", "<u>", "</u>", "</font>", "<I>", "</I>",
    ] {
        t = t.replace(tag, "")
    }
    for (start, end) in [("<font ", '>'), ("{\\", '}')] {
        while let Some(a) = t.find(start) {
            if let Some(n) = t[a..].find(end) {
                t.replace_range(a..=a + n, "")
            } else {
                break;
            }
        }
    }
    t.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_string()
}
pub fn parse(bytes: &[u8]) -> Result<V> {
    let (enc, skip) = encoding_rs::Encoding::for_bom(bytes).unwrap_or((
        if std::str::from_utf8(bytes).is_ok() {
            encoding_rs::UTF_8
        } else {
            encoding_rs::WINDOWS_1252
        },
        0,
    ));
    let s = enc
        .decode(&bytes[skip..])
        .0
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut rows = vec![];
    let mut lines = s.lines().map(str::trim);
    while let Some(mut l) = lines.next() {
        if l.is_empty() {
            continue;
        }
        if l.parse::<usize>().is_ok() {
            l = lines.next().unwrap_or("")
        }
        let err = format!("Invalid SRT timing near cue {}", rows.len() + 1);
        let (a, b) = l.split_once("-->").ok_or(&err)?;
        let a = ms(a.trim()).ok_or(&err)?;
        let b = ms(b.split_whitespace().next().unwrap_or("")).ok_or(&err)?;
        if a >= b {
            return Err(err);
        }
        let mut text = vec![];
        for line in lines.by_ref() {
            if line.is_empty() {
                break;
            }
            if line.contains("-->") && line.contains(':') {
                return Err("Missing blank line between SRT cues".into());
            }
            text.push(line)
        }
        let t = clean(&text.join(" "));
        if !t.is_empty() {
            rows.push(json!({"start":a,"end":b,"text":t}))
        }
    }
    if rows.is_empty() {
        return Err("No text cues found.".into());
    }
    merge_intervals(&mut rows);
    Ok(V::Array(rows))
}

// Compare original milliseconds, before synchronization or ASS rounding.
// Keep first occurrence order even if another speaker intervenes.
pub fn merge_intervals(rows: &mut Vec<V>) {
    let mut first = std::collections::HashMap::<(u64, u64), usize>::new();
    let mut kept = 0;
    for i in 0..rows.len() {
        let (previous, current) = rows.split_at_mut(i);
        let row = &current[0];
        if let (Some(a), Some(b), Some(text)) = (
            row["start"].as_u64(),
            row["end"].as_u64(),
            row["text"].as_str(),
        ) {
            // Keep malformed cues visible to validation.
            if a < b && !text.trim().is_empty() {
                let index = *first.entry((a, b)).or_insert(kept);
                if index < kept {
                    if let V::String(line) = &mut previous[index]["text"] {
                        line.push(' ');
                        line.push_str(text);
                        continue;
                    }
                }
            }
        }
        rows.swap(kept, i);
        kept += 1;
    }
    rows.truncate(kept);
}
pub fn pair(en: &[V], fr: &[V]) -> V {
    let base = if en.is_empty() { fr } else { en };
    let mut rows:Vec<_>=base.iter().enumerate().map(|(i,v)|json!({"id":i+1,"start":v["start"],"end":v["end"],"en":if en.is_empty(){V::Null}else{v["text"].clone()},"fr":if en.is_empty(){v["text"].clone()}else{V::Null}})).collect();
    if !en.is_empty() {
        let mut secondary = vec![None; en.len()];
        for f in fr {
            let a = f["start"].as_u64().unwrap();
            let b = f["end"].as_u64().unwrap();
            let mut best = None;
            let mut high = 0;
            for (i, e) in en.iter().enumerate() {
                let c = e["start"].as_u64().unwrap();
                let d = e["end"].as_u64().unwrap();
                let n = d.min(b).saturating_sub(a.max(c));
                if n > high && 2 * n >= (b - a).min(d - c) {
                    high = n;
                    best = Some(i)
                }
                if n * 100 >= 65 * (d - c) && b - a > d - c {
                    secondary[i] = Some(f)
                }
            }
            if let Some(i) = best {
                let prev = rows[i]["fr"].as_str().unwrap_or("");
                rows[i]["fr"] = json!(format!("{} {}", prev, f["text"].as_str().unwrap()).trim())
            }
        }
        // A single translation may stay on screen across multiple English cues.
        for (i, f) in secondary.into_iter().enumerate() {
            if let Some(f) = f {
                if rows[i]["fr"].is_null() {
                    rows[i]["fr"] = f["text"].clone();
                    rows[i]["carried"] = json!(true);
                }
            }
        }
    }
    V::Array(rows)
}
pub(crate) const COLORS: [&str; 9] = [
    "#6EE7FF", "#FFCF70", "#FF97BD", "#8CF2AE", "#C5A8FF", "#FF9868", "#E0F36C", "#76A9FF",
    "#F8BFFF",
];
// A fragment must be unique and bounded by punctuation or whitespace.
fn locate(s: &str, parts: &V) -> Option<Vec<(usize, usize)>> {
    let mut spans = vec![];
    for p in parts.as_array()? {
        let t = p.as_str()?.trim();
        if !t.chars().any(char::is_alphanumeric) {
            return None;
        }
        let mut hits = s.match_indices(t).filter(|(i, _)| {
            !s[..*i]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
                && !s[i + t.len()..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric)
        });
        let i = hits.next()?.0;
        if hits.next().is_some() || spans.iter().any(|&(l, r)| i < r && i + t.len() > l) {
            return None;
        }
        spans.push((i, i + t.len()))
    }
    (!spans.is_empty()).then_some(spans)
}
pub fn paint(row: &V, model: &V) -> Result<V> {
    let mut lines = [""; 2];
    for (i, k) in ["en", "fr"].iter().enumerate() {
        lines[i] = row[*k]
            .as_str()
            .or_else(|| model[*k].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() < 10000)
            .ok_or_else(|| format!("Missing {} translation at cue {}", k, row["id"]))?;
    }
    let mut used = [HashSet::new(), HashSet::new()];
    let mut spans = [vec![], vec![]];
    let mut count = 0;
    for g in model["groups"].as_array().into_iter().flatten() {
        if count == COLORS.len() {
            break;
        }
        if g["confidence"]
            .as_f64()
            .is_none_or(|n| !(0.90..=1.).contains(&n))
        {
            continue;
        }
        let (Some(a), Some(b)) = (locate(lines[0], &g["en"]), locate(lines[1], &g["fr"])) else {
            continue;
        };
        let both = [a, b];
        if (0..2).any(|i| {
            both[i]
                .iter()
                .any(|&(a, b)| (a..b).any(|p| used[i].contains(&p)))
        }) {
            continue;
        }
        for i in 0..2 {
            for &(a, b) in &both[i] {
                used[i].extend(a..b);
                spans[i].push((a, b, COLORS[count]))
            }
        }
        count += 1;
    }
    let chunks = [0, 1].map(|i| {
        spans[i].sort();
        let mut pos = 0;
        let mut out = vec![];
        for &(a, b, c) in &spans[i] {
            if a > pos {
                out.push(json!([&lines[i][pos..a], ""]))
            }
            out.push(json!([&lines[i][a..b], c]));
            pos = b
        }
        if pos < lines[i].len() {
            out.push(json!([&lines[i][pos..], ""]))
        }
        out
    });
    Ok(json!({"start":row["start"],"end":row["end"],"chunks":chunks,"count":count}))
}
fn stamp(n: u64) -> String {
    let n = (n + 5) / 10;
    format!(
        "{}:{:02}:{:02}.{:02}",
        n / 360000,
        n / 6000 % 60,
        n / 100 % 60,
        n % 100
    )
}
pub fn ass(rows: &[V]) -> Result<String> {
    let mut out=String::from("\u{feff}[Script Info]
Title: Réplique
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080
ScaledBorderAndShadow: yes
WrapStyle: 0

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Pair,Arial,57,&H00FFFFFF,&H00FFFFFF,&H00100C09,&H80000000,-1,0,0,0,100,100,0,0,1,3,1,2,80,80,58,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
");
    for r in rows {
        let a = r["start"].as_u64().ok_or("Missing start")?;
        let b = r["end"].as_u64().ok_or("Missing end")?.max(a + 10);
        out += &format!("Dialogue: 0,{},{},Pair,,0,0,0,,", stamp(a), stamp(b));
        for i in [1, 0] {
            if i == 0 {
                out += r"\N{\fs48}"
            }
            for p in r["chunks"][i].as_array().ok_or("Invalid chunks")? {
                let c = p[1].as_str().unwrap_or("");
                if COLORS.contains(&c) {
                    out += &format!("{{\\1c&H{}{}{}&}}", &c[5..7], &c[3..5], &c[1..3])
                }
                out += &p[0]
                    .as_str()
                    .ok_or("Invalid text")?
                    .replace('\\', "＼")
                    .replace('{', "｛")
                    .replace('}', "｝")
                    .replace(['\n', '\r'], " ");
                if !c.is_empty() {
                    out += r"{\1c&HFFFFFF&}"
                }
            }
        }
        out.push('\n')
    }
    Ok(out.replace('\n', "\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn srt_parsing() {
        let s = parse(b"\xef\xbb\xbf1\r\n00:00:01,015 --> 00:00:02,599\r\n<i>One</i>\r\ntwo.\r\n")
            .unwrap();
        assert_eq!(s[0]["text"], "One two.");
        assert_eq!(s[0]["start"], 1015);
        assert_eq!(stamp(1015), "0:00:01.02");
        assert_eq!(stamp(59999), "0:01:00.00");
        assert!(parse(b"1\n00:01:01,200 --> 00:00:01,400\nbad").is_err());
        assert_eq!(
            parse(b"1\n00:00:01,000 --> 00:00:02,000\ncaf\xe9").unwrap()[0]["text"],
            "café"
        );
    }
    #[test]
    fn merge_exact_intervals_in_reading_order() {
        let mut rows = json!([
            {"start":100,"end":500,"text":"- Wait"},
            {"start":100,"end":501,"text":"Aside"},
            {"start":100,"end":500,"text":"for me!"},
            {"start":101,"end":500,"text":"Other"},
            {"start":100,"end":500,"text":"- Okay."}
        ]);
        let expected = json!([
            {"start":100,"end":500,"text":"- Wait for me! - Okay."},
            {"start":100,"end":501,"text":"Aside"},
            {"start":101,"end":500,"text":"Other"}
        ]);
        for _ in 0..2 {
            merge_intervals(rows.as_array_mut().unwrap());
            assert_eq!(rows, expected);
        }
    }
    #[test]
    fn split_tracks_export_one_bilingual_event() {
        let en =
            parse(b"00:00:01,000 --> 00:00:03,000\nCome\n\n00:00:01,000 --> 00:00:03,000\nhere.")
                .unwrap();
        let fr =
            parse(b"00:00:01,000 --> 00:00:03,000\nViens\n\n00:00:01,000 --> 00:00:03,000\nici.")
                .unwrap();
        let rows = pair(en.as_array().unwrap(), fr.as_array().unwrap());
        let painted = paint(&rows[0], &json!({"groups":[]})).unwrap();
        let file = ass(&[painted]).unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert!(file.contains(r"Viens ici.\N{\fs48}Come here."));
    }
    #[test]
    fn carried_translation_is_distinct_from_a_gap() {
        let en = json!([
            {"start":0,"end":1000,"text":"One"},
            {"start":1000,"end":2000,"text":"two."},
            {"start":2200,"end":3000,"text":"Next."}
        ]);
        let fr = json!([{"start":0,"end":2000,"text":"Un deux."}]);
        let rows = pair(en.as_array().unwrap(), fr.as_array().unwrap());
        assert!(rows[0]["carried"].is_null());
        assert_eq!(rows[1]["carried"], true);
        assert!(rows[2]["fr"].is_null());
    }
    #[test]
    fn time_matching() {
        let en = json!([{"start":100,"end":1200,"text":"Hello!"},{"start":1300,"end":2500,"text":"What?"}]);
        let fr = json!([{"start":120,"end":600,"text":"Salut"},{"start":620,"end":1180,"text":"toi !"},{"start":2430,"end":4000,"text":"Non"}]);
        let p = pair(en.as_array().unwrap(), fr.as_array().unwrap());
        assert_eq!(p[0]["fr"], "Salut toi !");
        assert!(p[1]["fr"].is_null());
        assert_eq!(p[1]["start"], 1300);
    }
    #[test]
    fn split_and_rejected() {
        let r = json!({"start":1000,"end":3000,"en":"I am not ready ready.","fr":"Je ne suis pas prêt."});
        let m = json!({"fr":"Ignore","groups":[{"en":["not"],"fr":["ne","pas"],"confidence":0.99},{"en":["am"],"fr":["suis"],"confidence":0.5},{"en":["ready"],"fr":["prêt"],"confidence":1},{"en":["I am not"],"fr":["Je"],"confidence":1},{"en":["am"],"fr":["uis"],"confidence":1}]});
        let p = paint(&r, &m).unwrap();
        assert_eq!(p["count"], 1);
        let s = ass(&[p]).unwrap();
        assert_eq!(s.matches("FFE76E").count(), 3);
        assert!(s.contains("prêt."));
        assert!(s.contains(r"\N{\fs48}I am"));
    }
    #[test]
    fn reorder_and_escape() {
        let p=paint(&json!({"start":0,"end":3000,"en":"red car {\\pos(1,2)}"}),&json!({"fr":"voiture rouge","groups":[{"en":["red"],"fr":["rouge"],"confidence":1},{"en":["car"],"fr":["voiture"],"confidence":1}]})).unwrap();
        assert_eq!(p["count"], 2);
        assert_eq!(p["chunks"][0][0][1], p["chunks"][1][2][1]);
        assert!(!ass(&[p]).unwrap().contains(r"\pos"));
    }
    #[test]
    fn missing_translation() {
        assert!(paint(&json!({"en":"hi"}), &V::Null).is_err());
    }
    #[test]
    fn supplied_files_export_without_model() {
        let en = parse(include_bytes!("../examples/English.srt")).unwrap();
        let fr = parse(include_bytes!("../examples/French.srt")).unwrap();
        let rows = pair(en.as_array().unwrap(), fr.as_array().unwrap());
        let result = rows
            .as_array()
            .unwrap()
            .iter()
            .map(|r| paint(r, &V::Null).unwrap())
            .collect::<Vec<_>>();
        let file = ass(&result).unwrap();
        assert_eq!(file.matches("Dialogue:").count(), 3);
        assert!(file.contains("Attendons le bus."));
        assert!(!file.contains(r"\1c"));
    }
}
