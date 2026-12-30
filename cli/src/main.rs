use serde_json::{json, Value as V};
use std::{env, fs, io::Write, path::Path};
type Result<T> = std::result::Result<T, String>;
mod fast;
#[allow(dead_code)]
mod subs;
mod validate;
fn run() -> Result<()> {
    let a: Vec<_> = env::args_os().collect();
    const USAGE: &str = "Usage: replique-align English.srt French.srt output.ass [--min-score 0.80] [--grouping model|grammar|expressions]";
    if a.len() < 4 || a.len() % 2 != 0 {
        return Err(USAGE.into());
    }
    let (mut score, mut preference) = (None, None);
    for pair in a[4..].chunks_exact(2) {
        let value = pair[1].to_str().ok_or(USAGE)?;
        match pair[0].to_str() {
            Some("--min-score") if score.is_none() => {
                score = Some(
                    value
                        .parse::<f64>()
                        .ok()
                        .filter(|s| (0.0..=1.0).contains(s))
                        .ok_or("--min-score must be a number between 0 and 1.")?,
                );
            }
            Some("--grouping") if preference.is_none() => preference = Some(value),
            _ => return Err(USAGE.into()),
        }
    }
    let grouping = preference.unwrap_or("model");
    let mode = fast::grouping::Mode::parse(grouping)?;
    let min_score = score.unwrap_or(if env::var_os("REPLIQUE_MORE").is_some() {
        0.70
    } else {
        0.80
    });
    let out = Path::new(&a[3]);
    if !out
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ass"))
    {
        return Err("Choose a new .ass file".into());
    }
    let read = |i: usize| subs::parse(&fs::read(&a[i]).map_err(|e| e.to_string())?);
    let en = read(1)?;
    let fr = read(2)?;
    let en = en.as_array().unwrap();
    let fr = fr.as_array().unwrap();
    let (adj, stats) = validate::synchronize(en, fr)?;
    let input = subs::pair(en, &adj);
    let cut = option_env!("REPLIQUE_THRESHOLD")
        .unwrap_or("0.070")
        .parse()
        .unwrap();
    let rows: Vec<V> = input
        .as_array()
        .unwrap()
        .iter()
        .map(|r| fast::align(r, cut, min_score, mode))
        .collect();
    let ass = subs::ass(&rows)?;
    let mut dest = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(out)
        .map_err(|e| e.to_string())?;
    dest.write_all(ass.as_bytes()).map_err(|e| e.to_string())?;
    eprintln!(
        "{} cues, {} missing French, {} groups.",
        rows.len(),
        rows.iter().filter(|r| r["missing"] == true).count(),
        rows.iter()
            .map(|r| r["count"].as_u64().unwrap())
            .sum::<u64>()
    );
    if env::var_os("REPLIQUE_AUDIT").is_some() {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(out.with_extension("audit.json"))
            .map_err(|e| e.to_string())?;
        let mut file = std::io::BufWriter::new(&mut file);
        serde_json::to_writer(
            &mut file,
            &json!({"input":input,"output":rows,"validation":stats,"minScore":min_score,"grouping":grouping}),
        )
        .map_err(|e| e.to_string())?;
        file.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
