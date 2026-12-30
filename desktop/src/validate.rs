use crate::{cmd, fast, json, Result, V};
use std::{collections::HashMap, path::Path};

pub fn duration(path: &Path) -> Option<u64> {
    let out = cmd("ffmpeg")
        .args([
            "-hide_banner",
            "-nostdin",
            "-protocol_whitelist",
            "file,pipe",
            "-i",
        ])
        .arg(path)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stderr);
    let mut parts = text
        .lines()
        .find_map(|s| s.trim().strip_prefix("Duration: "))?
        .split(',')
        .next()?
        .split(':');
    let h = parts.next()?.parse::<u64>().ok()?;
    let m = parts.next()?.parse::<u64>().ok()?;
    let s = parts.next()?.parse::<f64>().ok()?;
    Some((h * 3600 + m * 60) * 1000 + (s * 1000.) as u64)
}
fn time(c: &V, k: &str) -> i64 {
    c[k].as_i64().unwrap_or(0)
}
pub fn length(cues: &[V], video: Option<u64>) -> Result<()> {
    if cues.is_empty()
        || cues.iter().any(|c| {
            time(c, "end") <= time(c, "start")
                || time(c, "start") < 0
                || time(c, "end") > 360000000
                || c["text"].as_str().is_none_or(|s| s.trim().is_empty())
        })
    {
        return Err("Missing dialogue or invalid cue times. Choose a complete track.".into());
    }
    let last = cues.iter().map(|c| time(c, "end") as u64).max().unwrap();
    if let Some(ms) = video.filter(|&n| n >= 90000) {
        if last > ms + 30000.max(ms / 16) || last + 120000.max(ms / 5) < ms {
            return Err(format!(
                "Track ends at {} min, video is {} min. Try a different cut.",
                last / 60000,
                ms / 60000
            ));
        }
    }
    Ok(())
}
fn starts(rows: &[V]) -> Vec<i64> {
    let mut a = rows.iter().map(|r| time(r, "start")).collect::<Vec<_>>();
    a.sort_unstable();
    a
}
// Vote on nearby start-time differences, then compare the strongest peaks across common frame-rate ratios.
fn estimate(e: &[i64], f: &[i64]) -> (f64, i64, f64) {
    let sample = f.iter().step_by((f.len() / 600).max(1)).collect::<Vec<_>>();
    let mut best = (1., 0, 0.);
    for ratio in [
        1.,
        25. / 24.,
        24. / 25.,
        25. * 1001. / 24000.,
        24000. / (25. * 1001.),
        1.001,
        1. / 1.001,
    ] {
        let mut bins = vec![0i32; 3605];
        for &&x in &sample {
            let x = (x as f64 * ratio).round() as i64;
            let i = e.partition_point(|&n| n < x - 180000);
            for &y in &e[i..] {
                if y > x + 180000 {
                    break;
                }
                bins[((y - x + 180050) / 100) as usize + 1] += 1
            }
        }
        let peak = (1..bins.len() - 1)
            .max_by_key(|&i| bins[i - 1] + 2 * bins[i] + bins[i + 1])
            .unwrap();
        let initial = (peak as i64 - 1) * 100 - 180000;
        let mut deltas = vec![];
        for &&x in &sample {
            let x = (x as f64 * ratio).round() as i64;
            let i = e.partition_point(|&n| n < x + initial - 300);
            if let Some(&y) = e[i..]
                .iter()
                .take_while(|&&n| n <= x + initial + 300)
                .min_by_key(|&&n| (n - x - initial).abs())
            {
                deltas.push(y - x)
            }
        }
        if deltas.is_empty() {
            continue;
        }
        deltas.sort_unstable();
        let offset = deltas[deltas.len() / 2];
        let score = deltas
            .iter()
            .map(|d| match (d - offset).abs() {
                0..=100 => 1.,
                101..=220 => 0.7,
                _ => 0.25,
            })
            .sum::<f64>()
            / sample.len() as f64;
        if score > best.2 + 0.012 {
            best = (ratio, offset, score)
        }
    }
    best
}
fn tokens(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3)
}
fn names(rows: &[V]) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    for r in rows {
        for w in tokens(r["text"].as_str().unwrap_or("")) {
            if !w.starts_with(char::is_uppercase) {
                continue;
            }
            let t = w.to_lowercase();
            if " the you and all come what yes yeah well that hey how who why god okay please good this look mom dad let don now bye thank sorry right i’m where wait there but really here just she he have not are can was no our they fine see like great out alors les oui non pas mais une bon est pour avec vous nous que quoi comment merci allez sur tout bien monsieur madame ".contains(&format!(" {t} ")){continue}
            *m.entry(t).or_default() += 1;
        }
    }
    m
}
fn evidence(en: &[V], fr: &[V]) -> (usize, usize, usize, usize, usize, usize) {
    let a = names(en);
    let b = names(fr);
    let recurring = a.iter().filter(|(_, n)| **n >= 3).count();
    let shared = a
        .iter()
        .filter(|(w, n)| **n >= 3 && b.get(*w).copied().unwrap_or(0) >= 2)
        .count();
    let mut ff = fr.iter().collect::<Vec<_>>();
    ff.sort_by_key(|c| time(c, "start"));
    let words = ff
        .iter()
        .map(|r| {
            tokens(r["text"].as_str().unwrap_or(""))
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let mut sampled = 0;
    let mut hits = 0;
    let mut control = 0;
    let mut zones = 0u8;
    let dict = fast::dictionary();
    for (idx, row) in en.iter().enumerate().step_by((en.len() / 400).max(1)) {
        let start = time(row, "start");
        let end = time(row, "end");
        let lo = ff.partition_point(|r| time(r, "start") < start - 5000);
        let hi = ff.partition_point(|r| time(r, "start") < end + 250);
        let src = tokens(row["text"].as_str().unwrap_or(""))
            .map(str::to_lowercase)
            .filter(|x| {
                x.len() >= 4
                    && !matches!(
                        x.as_str(),
                        "with"
                            | "that"
                            | "this"
                            | "your"
                            | "they"
                            | "have"
                            | "what"
                            | "from"
                            | "will"
                            | "were"
                            | "there"
                            | "just"
                            | "would"
                            | "like"
                            | "when"
                            | "about"
                            | "know"
                    )
            })
            .collect::<Vec<_>>();
        if src.is_empty() {
            continue;
        }
        sampled += 1;
        let agrees = |j: usize| {
            src.iter().any(|x| {
                words[j]
                    .iter()
                    .any(|y| x == y || dict.get(x).is_some_and(|d| d.contains(y)))
            })
        };
        let mut good = false;
        let mut other = false;
        for j in lo..hi {
            if time(ff[j], "end") <= start - 250 {
                continue;
            }
            good |= agrees(j);
            other |= agrees((j + ff.len() / 2) % ff.len());
        }
        if good {
            hits += 1;
            zones |= 1 << (idx * 8 / en.len())
        }
        if other {
            control += 1
        }
    }
    (
        recurring,
        shared,
        hits,
        control,
        zones.count_ones() as usize,
        sampled,
    )
}
pub fn synchronize(en: &[V], fr: &[V]) -> Result<(Vec<V>, V)> {
    length(en, None)?;
    length(fr, None)?;
    if en.len().min(fr.len()) < 12 {
        if en.len().max(fr.len()) >= 50 {
            let lang = if en.len() < fr.len() {
                "English"
            } else {
                "French"
            };
            return Err(format!(
                "Missing {lang} dialogue. Choose a full subtitle track."
            ));
        }
        return Ok((fr.to_vec(), json!({"short":true})));
    }
    let (scale, mut offset, score) = estimate(&starts(en), &starts(fr));
    if offset.abs() < 65 {
        offset = 0
    }
    let mut adjusted = fr.to_vec();
    for c in &mut adjusted {
        let x = |k| ((time(c, k) as f64 * scale).round() as i64 + offset).max(0);
        let start = x("start");
        let end = x("end").max(start + 1);
        c["start"] = json!(start);
        c["end"] = json!(end)
    }
    let (recurring, shared, hits, control, zones, samples) = evidence(en, &adjusted);

    let names_bad = recurring >= 5 && shared == 0;
    let meaning = hits >= 3.max(samples / 12) && hits >= 2 * control + 2 && zones >= 3;
    let small = en.len().min(fr.len()) < 50;
    if score < 0.27 {
        return Err(format!(
            "Incompatible timing ({:.0}% agreement after correction). Try a different cut.",
            100. * score
        ));
    }
    if (!small && !meaning && !(shared >= 2 && score >= 0.64 && hits > control + 2))
        || (names_bad && (!meaning || score < 0.5))
        || (small && hits < 2 && shared == 0)
    {
        if samples == 0 {
            return Err(
                "Weak dialogue evidence. No comparable words found. Try a fuller release.".into(),
            );
        }
        if !names_bad && (samples < 12 || (hits > 0 && hits >= control)) {
            return Err(format!(
                "Weak dialogue evidence ({hits}/{samples} samples agree). Try a fuller release."
            ));
        }
        return Err(format!("Dialogue mismatch ({hits}/{samples} samples, {shared} recurring names shared). Check the film or release."));
    }
    Ok((
        adjusted,
        json!({"scale":scale,"offset":offset,"timing":score,"shared":shared,"recurring":recurring,"hits":hits,"samples":samples,"control":control,"zones":zones,"limited":!meaning}),
    ))
}
#[test]
fn drift_and_offset() {
    let a = (0..150)
        .map(|i| i * 2743 + (i * 719 % 1879))
        .collect::<Vec<i64>>();
    let b = a
        .iter()
        .map(|&x| ((x + 3500) as f64 * 25. / 24.).round() as i64)
        .collect::<Vec<_>>();
    let (s, d, q) = estimate(&a, &b);
    assert!(
        (s - 24. / 25.).abs() < 0.0001 && d.abs_diff(-3500) < 10 && q > 0.95,
        "{s} {d} {q}"
    );
}
#[test]
fn rejects_long_track() {
    assert!(length(
        &[json!({"start":1,"end":7721383,"text":"example"})],
        Some(5860150)
    )
    .is_err())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(n: i64, text: &str) -> Vec<V> {
        (0..n)
            .map(|i| {
                let t = 5000 + 4743 * i + (i * 719 % 1879);
                json!({"start":t,"end":t+1000,"text":format!("{text}{}", i % 7)})
            })
            .collect()
    }

    #[test]
    fn corrected_pair_preserves_inputs_and_english_timestamps() {
        let en = lines(120, "Wait for Rowan");
        for scale in [1., 25. / 24.] {
            let mut fr = lines(120, "Voici Rowan");
            for row in &mut fr {
                for key in ["start", "end"] {
                    row[key] = json!(((time(row, key) + 3500) as f64 * scale).round() as i64);
                }
            }
            let original = fr.clone();
            let (adjusted, stats) = synchronize(&en, &fr).unwrap();
            assert_eq!(fr, original);
            assert_eq!(stats["offset"], -3500);
            assert!((stats["scale"].as_f64().unwrap() * scale - 1.).abs() < 1e-6);
            assert_eq!(stats["shared"], 7);
            assert_eq!(stats["hits"], 120);
            let pairs = crate::subs::pair(&en, &adjusted);
            for (row, source) in pairs.as_array().unwrap().iter().zip(&en) {
                assert_eq!(row["start"], source["start"]);
                assert_eq!(row["end"], source["end"]);
                assert!(row["fr"].is_string());
            }
        }
    }

    #[test]
    fn short_sparse_and_incomplete_are_distinct() {
        let short = lines(6, "Hi");
        let (unchanged, stats) = synchronize(&short, &short).unwrap();
        assert_eq!(stats["short"], true);
        assert_eq!(unchanged, short);
        let sparse = lines(60, "Hi");
        assert!(synchronize(&sparse, &sparse)
            .unwrap_err()
            .contains("Weak dialogue"));
        assert!(synchronize(&sparse, &short)
            .unwrap_err()
            .contains("Missing French"));
    }

    #[test]
    fn incompatible_cuts_are_not_silently_retimed() {
        let en = lines(40, "Wait for Rowan");
        let mut fr = lines(40, "Voici Rowan");
        for cue in &mut fr {
            for key in ["start", "end"] {
                cue[key] = json!(time(cue, key) + 600_000);
            }
        }
        assert!(synchronize(&en, &fr)
            .unwrap_err()
            .contains("Incompatible timing"));
    }

    #[test]
    fn unrelated_film_with_identical_timing_is_rejected() {
        let en = lines(120, "Wait for Rowan");
        let fr = lines(120, "Attends Pascal");
        let err = synchronize(&en, &fr).unwrap_err();
        assert!(
            err.contains("Dialogue mismatch") && err.contains("0/120"),
            "{err}"
        );
    }
}
