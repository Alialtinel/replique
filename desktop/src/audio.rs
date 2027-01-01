//! Estimate a single reversible timing change. A subtitle/speech overlap by
//! itself rewards long cues, so score the agreement during silence as well.
use crate::{cmd, json, V};
use std::{
    io::Read,
    path::Path,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};
use webrtc_vad::{SampleRate, Vad, VadMode};

type Span = (i64, i64);
const SAMPLES: usize = 8;
const STEP_MS: i64 = 10;
const SEARCH: i64 = 30_000 / STEP_MS;
const WIDTH: usize = (2 * SEARCH + 1) as usize;

// Source/player frame rate. These names also populate the manual sync controls.
const RATES: [(&str, i64, i64); 7] = [
    ("same", 1, 1),
    ("pal-film", 25, 24),
    ("film-pal", 24, 25),
    ("ntsc-film", 1000, 1001),
    ("film-ntsc", 1001, 1000),
    ("pal-ntsc", 25025, 24000),
    ("ntsc-pal", 24000, 25025),
];

fn scaled(ms: i64, rate: usize) -> i64 {
    let (_, num, den) = RATES[rate];
    (ms * num + den / 2) / den
}

// Keep FFmpeg local, bound its output and kill a stalled decoder. The pipe
// must be drained during the wait because one PCM sample exceeds its buffer.
fn speech(path: &Path, at_ms: i64, seconds: i64, deadline: Instant) -> Option<Vec<i32>> {
    let mut child = cmd("ffmpeg")
        .args([
            "-hide_banner",
            "-nostdin",
            "-loglevel",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-ss",
            &format!("{:.3}", at_ms as f64 / 1000.),
            "-i",
        ])
        .arg(path)
        .args([
            "-map",
            "0:a:0",
            "-vn",
            "-sn",
            "-dn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-af",
            "aresample=async=1:first_pts=0",
            "-t",
            &seconds.to_string(),
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let limit = seconds as usize * 32_000;
    let reader = thread::spawn(move || {
        let mut pcm = Vec::with_capacity(limit);
        stdout.take(limit as u64 + 1).read_to_end(&mut pcm).ok()?;
        Some(pcm)
    });
    let ok = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let pcm = reader.join().ok()??;
    if !ok || pcm.len() > limit || pcm.len() < limit - 3200 {
        return None;
    }
    let mut vad = Vad::new_with_rate_and_mode(SampleRate::Rate16kHz, VadMode::VeryAggressive);
    let mut frame = [0i16; 160];
    let mut voice = Vec::with_capacity(pcm.len() / 320);
    for bytes in pcm.chunks_exact(320) {
        for (value, pair) in frame.iter_mut().zip(bytes.chunks_exact(2)) {
            *value = i16::from_le_bytes([pair[0], pair[1]]);
        }
        voice.push(i32::from(vad.is_voice_segment(&frame).ok()?));
    }
    Some(voice)
}

// Merge overlaps once. During a shift search, speech inside a cue takes two
// prefix lookups instead of a scan of all 4,500 frames in a 45-second sample.
fn merge(mut cues: Vec<Span>) -> Vec<Span> {
    cues.sort_unstable();
    let mut spans: Vec<Span> = Vec::new();
    for (a, b) in cues {
        if let Some(last) = spans.last_mut().filter(|s| s.1 >= a) {
            last.1 = last.1.max(b);
        } else {
            spans.push((a, b));
        }
    }
    spans
}

fn accumulate(scores: &mut [f64], spans: &[Span], at_ms: i64, voice: &[i32]) -> bool {
    let len = voice.len() as i64;
    let mut prefix = vec![0];
    for &v in voice {
        prefix.push(prefix.last().unwrap() + v);
    }
    let n = len as f64;
    let speech = *prefix.last().unwrap() as f64;
    if !(0.04..=0.96).contains(&(speech / n)) {
        return false;
    }
    for (rate, band) in scores.chunks_exact_mut(WIDTH).enumerate() {
        let frame = |t| (scaled(t, rate) + STEP_MS / 2) / STEP_MS - at_ms / STEP_MS;
        let visible: Vec<_> = spans
            .iter()
            .map(|&(a, b)| (frame(a), frame(b)))
            .filter(|&(a, b)| a < len + SEARCH && b > -SEARCH)
            .collect();
        for (shift, score) in (-SEARCH..=SEARCH).zip(band) {
            let (mut shown, mut both) = (0, 0);
            for &(a, b) in &visible {
                let start = (a + shift).max(0);
                let end = (b + shift).min(len);
                if end > start {
                    shown += end - start;
                    both += prefix[end as usize] - prefix[start as usize];
                }
            }
            let sub = shown as f64;
            if sub > 0. && sub < n {
                // Pearson correlation between binary speech and subtitle masks.
                *score += (n * both as f64 - speech * sub)
                    / (speech * (n - speech) * sub * (n - sub)).sqrt();
            }
        }
    }
    true
}

struct Fit {
    rate: usize,
    offset: i64,
    score: f64,
}

fn peak(scores: &[f64]) -> Fit {
    let mut best = 0;
    for i in 1..scores.len() {
        if scores[i] > scores[best] {
            best = i;
        }
    }
    Fit {
        rate: best / WIDTH,
        offset: (best as i64 % WIDTH as i64 - SEARCH) * STEP_MS,
        score: scores[best],
    }
}

fn estimate(
    cues: &[Span],
    duration: i64,
    mut sample: impl FnMut(i64, i64) -> Option<Vec<i32>>,
) -> V {
    if duration < 120_000 || cues.len() < 24 {
        return json!({"status":"short"});
    }
    let spans = merge(cues.to_vec());
    let seconds = (duration / 1000 / SAMPLES as i64).min(45);
    let mut halves = [vec![0.; WIDTH * RATES.len()], vec![0.; WIDTH * RATES.len()]];
    let mut usable = [0; 2];
    for i in 0..SAMPLES {
        let center = duration * (2 * i + 1) as i64 / (2 * SAMPLES) as i64;
        let at = (center - seconds * 500) / STEP_MS * STEP_MS;
        let Some(voice) = sample(at, seconds) else {
            return json!({"status":"unavailable"});
        };
        let half = i / (SAMPLES / 2);
        if accumulate(&mut halves[half], &spans, at, &voice) {
            usable[half] += 1;
        }
    }
    let all: Vec<_> = halves[0]
        .iter()
        .zip(&halves[1])
        .map(|(a, b)| (a + b) / SAMPLES as f64)
        .collect();
    let best = peak(&all);
    if usable.iter().any(|n| *n < 2) || usable.iter().sum::<i32>() < 5 || best.score < 0.15 {
        return json!({"status":"weak"});
    }
    for half in &halves {
        let fit = peak(half);
        if fit.score < 0.10 * (SAMPLES / 2) as f64 {
            return json!({"status":"weak"});
        }
        if fit.rate != best.rate || (fit.offset - best.offset).abs() > 500 {
            return json!({"status":"inconsistent"});
        }
    }
    // Do not move subtitles for small VAD boundary errors or ambiguous peaks.
    if best.rate == 0 && best.offset.abs() <= 200 {
        return json!({"status":"aligned"});
    }
    let competing = all.iter().enumerate().any(|(i, &s)| {
        let delay = (i as i64 % WIDTH as i64 - SEARCH) * STEP_MS;
        (i / WIDTH != best.rate || (delay - best.offset).abs() > 1000) && best.score - s < 0.025
    });
    if competing
        || best.offset.abs() == SEARCH * STEP_MS
        || best.score - all[SEARCH as usize] < 0.04
    {
        return json!({"status":"weak"});
    }
    let apply = |t| scaled(t, best.rate) + best.offset;
    if cues
        .iter()
        .any(|&(a, b)| apply(a) < 0 || apply(b) > duration || apply(a) >= apply(b))
    {
        return json!({"status":"range"});
    }
    json!({"status":"adjusted","offset":best.offset,"rate":RATES[best.rate].0})
}

pub fn check(path: &str, duration: Option<u64>, rows: &[V]) -> V {
    let Some(ms @ 1..=360_000_000) = duration else {
        return json!({"status":"unavailable"});
    };
    let cues: Option<Vec<Span>> = rows
        .iter()
        .map(|r| {
            let (a, b) = (r["start"].as_i64()?, r["end"].as_i64()?);
            (a >= 0 && b > a && b <= 360_000_000).then_some((a, b))
        })
        .collect();
    let Some(cues) = cues else {
        return json!({"status":"range"});
    };
    let path = Path::new(path);
    if !path.is_file() {
        return json!({"status":"unavailable"});
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    estimate(&cues, ms as i64, |at, seconds| {
        speech(path, at, seconds, deadline)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Deterministic, uneven speech and pauses. The estimator only receives
    // sampled speech masks and the deliberately distorted subtitle clock.
    const LENGTH: i64 = 3_600_000;
    fn reference() -> Vec<Span> {
        let mut t = 20_000;
        let mut seed = 37u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            i64::from(seed >> 16) % 170 * STEP_MS
        };
        let mut spans = vec![];
        while t < LENGTH - 20_000 {
            let end = t + 600 + next();
            spans.push((t, end));
            t = end + 300 + next();
        }
        spans
    }
    fn simulate(cues: &[Span]) -> V {
        let truth = reference();
        estimate(cues, LENGTH, |at, seconds| {
            let n = (seconds * 100) as usize;
            let mut voice = vec![0; n];
            for &(a, b) in &truth {
                let frame = |t: i64| ((t - at) / STEP_MS).clamp(0, n as i64) as usize;
                voice[frame(a)..frame(b)].fill(1);
            }
            Some(voice)
        })
    }

    #[test]
    fn keeps_correct_timing_and_skips_minor_jitter() {
        assert_eq!(simulate(&reference())["status"], "aligned");
        let cues: Vec<_> = reference()
            .iter()
            .map(|(a, b)| (a + 100, b + 100))
            .collect();
        assert_eq!(simulate(&cues)["status"], "aligned");
    }
    #[test]
    fn delay_rate_and_overlapping_cues() {
        let mut cues: Vec<_> = reference()
            .iter()
            .map(|(a, b)| (a + 12000, b + 12000))
            .collect();
        cues.extend_from_within(..10);
        assert_eq!(
            simulate(&cues),
            json!({"status":"adjusted","rate":"same","offset":-12000})
        );
        let drift: Vec<_> = reference()
            .iter()
            .map(|&(a, b)| (scaled(a, 2), scaled(b, 2)))
            .collect();
        assert_eq!(
            simulate(&drift),
            json!({"status":"adjusted","rate":"pal-film","offset":0})
        );
        // A title card before the speech would start before time zero.
        cues.push((0, 1500));
        assert_eq!(simulate(&cues)["status"], "range");
    }
    #[test]
    fn refuses_one_shift_across_an_edit() {
        let cut: Vec<_> = reference()
            .into_iter()
            .map(|(a, b)| {
                if a < LENGTH / 2 {
                    (a, b)
                } else {
                    (a + 8000, b + 8000)
                }
            })
            .collect();
        assert_eq!(simulate(&cut)["status"], "inconsistent");
    }
    #[test]
    fn missing_audio_silence_and_sparse_tracks_never_shift() {
        let cues = reference();
        assert_eq!(
            estimate(&cues, LENGTH, |_, _| None)["status"],
            "unavailable"
        );
        assert_eq!(
            estimate(&cues, LENGTH, |_, _| Some(vec![0; 4500]))["status"],
            "weak"
        );
        assert_eq!(
            estimate(&cues[..8], LENGTH, |_, _| unreachable!())["status"],
            "short"
        );
        assert_eq!(
            estimate(&cues, 60000, |_, _| unreachable!())["status"],
            "short"
        );
        assert_eq!(
            check("", Some(500000), &[json!({"start":3000,"end":10})])["status"],
            "range"
        );
    }
}
