use serde_json::{json, Value as V};
use std::{env, fs, io::Write, path::Path};
type Result<T> = std::result::Result<T, String>;
mod fast;
#[allow(dead_code)]
mod subs;
mod validate;
fn run() -> Result<()> {
    let a: Vec<_> = env::args_os().collect();
    let min_score = match a.len() {
        6 if a[4] == "--min-score" => a[5]
            .to_str()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|s| (0.0..=1.0).contains(s))
            .ok_or("--min-score must be a number between 0 and 1.")?,
        // An explicit score always takes precedence over the environment.
        4 if env::var_os("REPLIQUE_MORE").is_some() => 0.70,
        4 => 0.80,
        _ => return Err("Usage: replique-align English.srt French.srt output.ass [--min-score 0.80]".into()),
    };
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
        .map(|r| fast::align(r, cut, min_score))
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
            &json!({"input":input,"output":rows,"validation":stats,"minScore":min_score}),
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
