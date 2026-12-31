//! Turn a user-supplied title into a bounded OpenSubtitles search. Never fetch
//! pasted URLs. The user chooses a feature before spending a download.
use crate::{json, provider, Result, V};
use std::collections::HashSet;

fn number(x: &V) -> Option<u64> {
    x.as_u64().or_else(|| x.as_str()?.parse().ok())
}
fn positive(x: &V) -> Option<u64> {
    number(x).filter(|&n| n > 0)
}
fn imdb(s: &str) -> Option<u64> {
    let n = s.strip_prefix("tt")?;
    ((5..=12).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
        .then(|| n.parse().ok())
        .flatten()
        .filter(|&n| n > 0)
}

fn lookup(text: &str) -> Result<String> {
    let input = text.trim();
    if input.len() > 400 || input.is_empty() {
        return Err("Enter a title, IMDb ID or movie link.".into());
    }
    let lower = input.to_ascii_lowercase();
    if let Some(n) = imdb(&lower) {
        return Ok(format!("imdb_id={n}"));
    }
    let bad = "Use an IMDb title link, a TMDB movie or series link, or type the title.";
    if lower.contains("://") || lower.contains("imdb.com/") || lower.contains("themoviedb.org/") {
        let raw = if lower.contains("://") {
            lower
        } else {
            format!("https://{lower}")
        };
        let url = tauri::Url::parse(&raw).map_err(|_| bad)?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
        {
            return Err(bad.into());
        }
        let mut parts = url.path_segments().ok_or(bad)?;
        let first = parts.next().unwrap_or("");
        let id = parts.next().unwrap_or("");
        return match (url.host_str().unwrap_or(""), first) {
            ("imdb.com" | "www.imdb.com" | "m.imdb.com", "title") => imdb(id)
                .map(|n| format!("imdb_id={n}"))
                .ok_or_else(|| bad.into()),
            ("www.themoviedb.org" | "themoviedb.org", "movie" | "tv") => {
                let n = id
                    .split('-')
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .filter(|&n| n > 0)
                    .ok_or(bad)?;
                let kind = if first == "movie" { "movie" } else { "tvshow" };
                Ok(format!("tmdb_id={n}&type={kind}"))
            }
            _ => Err(bad.into()),
        };
    }
    // Only peel a trailing year off a typed title. Keep numeric titles like 1917.
    let (title, year) = input
        .rsplit_once(' ')
        .and_then(|(name, tail)| {
            let n = tail.trim_matches(['(', ')']).parse::<u16>().ok()?;
            (1900..2100)
                .contains(&n)
                .then(|| (name, format!("&year={n}")))
        })
        .unwrap_or((input, String::new()));
    Ok(format!("query={}{year}", provider::query(title)?))
}

pub fn find(text: &str, account: &V) -> Result<V> {
    let params = lookup(text)?;
    let hits = provider::features(account, &params)?;
    let mut seen = HashSet::new();
    let mut results = vec![];
    for hit in hits.as_array().ok_or("Missing title results.")? {
        let a = &hit["attributes"];
        let kind = match a["feature_type"]
            .as_str()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "movie" => "movie",
            "episode" => "episode",
            "tvshow" | "tv show" => "series",
            _ => continue,
        };
        let Some(id) = positive(&a["feature_id"]).or_else(|| positive(&hit["id"])) else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        let Some(title) = a["title"].as_str().filter(|t| !t.trim().is_empty()) else {
            continue;
        };
        let poster = a["img_url"].as_str().filter(|url| poster_url(url));
        results.push(
            json!({"title":title,"year":positive(&a["year"]),"kind":kind,
            "id":id,"imdb":positive(&a["imdb_id"]),"poster":poster,
            "season":number(&a["season_number"]),"episode":number(&a["episode_number"])}),
        );
    }
    Ok(json!(results))
}
// The webview never needs an API key to show a public thumbnail.
fn poster_url(url: &str) -> bool {
    let Some((server, path)) = url
        .strip_prefix("https://s")
        .and_then(|s| s.split_once(".osdb.link/features/"))
    else {
        return false;
    };
    !server.is_empty()
        && server.bytes().all(|b| b.is_ascii_digit())
        && path
            .strip_suffix(".jpg")
            .is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit() || b == b'/'))
}

// Normalize again on the Rust side. Cache only the small public identity, never
// an arbitrary query, poster URL or provider credentials from the webview.
pub fn choice(v: &V) -> Result<V> {
    let id = positive(&v["id"]).ok_or("Choose a title.")?;
    let title = v["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 1024)
        .ok_or("Missing title.")?;
    let kind = v["kind"].as_str().ok_or("Missing title type.")?;
    let mut result = json!({"id":id,"title":title,"year":positive(&v["year"]),"kind":kind,"imdb":positive(&v["imdb"])});
    match kind {
        "series" => {
            result["season"] = json!(number(&v["season"])
                .filter(|&n| n <= 9999)
                .ok_or("Enter a season.")?);
            result["episode"] = json!(positive(&v["episode"])
                .filter(|&n| n <= 99999)
                .ok_or("Enter an episode.")?);
        }
        "movie" | "episode" => (),
        _ => return Err("Unknown title type.".into()),
    }
    Ok(result)
}
pub fn params(v: &V) -> String {
    let series = v["kind"] == "series";
    let key = if positive(&v["imdb"]).is_some() {
        "imdb_id"
    } else if series {
        "feature_id"
    } else {
        "id"
    };
    let id = positive(&v["imdb"]).unwrap_or_else(|| v["id"].as_u64().unwrap());
    if series {
        format!(
            "episode_number={}&parent_{key}={id}&season_number={}",
            v["episode"], v["season"]
        )
    } else {
        format!("{key}={id}")
    }
}
pub fn matches(info: &V, selected: &V) -> bool {
    let series = selected["kind"] == "series";
    let (feature, imdb) = if series {
        if number(&info["season_number"]) != number(&selected["season"])
            || number(&info["episode_number"]) != number(&selected["episode"])
        {
            return false;
        }
        ("parent_feature_id", "parent_imdb_id")
    } else {
        ("feature_id", "imdb_id")
    };
    // Some releases omit a parent ID. Episode and season still have to match
    // when given. A conflicting identifier always disqualifies a release.
    let feature_match = positive(&info[feature]).map(|id| Some(id) == positive(&selected["id"]));
    let imdb_match = positive(&info[imdb])
        .zip(positive(&selected["imdb"]))
        .map(|(x, y)| x == y);
    feature_match != Some(false)
        && imdb_match != Some(false)
        && (series || feature_match == Some(true) || imdb_match == Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_query_the_catalog() {
        assert_eq!(
            lookup("https://www.imdb.com/title/tt0012345/?ref_=abc").unwrap(),
            "imdb_id=12345"
        );
        assert_eq!(lookup("tt0012345").unwrap(), "imdb_id=12345");
        assert_eq!(
            lookup("https://www.themoviedb.org/movie/123-a-film").unwrap(),
            "tmdb_id=123&type=movie"
        );
        assert_eq!(
            lookup("themoviedb.org/tv/5-show").unwrap(),
            "tmdb_id=5&type=tvshow"
        );
        assert_eq!(lookup("Emma (2020)").unwrap(), "query=emma&year=2020");
        assert_eq!(lookup("1917").unwrap(), "query=1917");
        assert!(lookup("https://imdb.com.invalid/title/tt0012345").is_err());
        assert!(lookup("https://www.imdb.com/name/nm0012345").is_err());
        assert!(poster_url("https://s9.osdb.link/features/1/2/3/123.jpg"));
        assert!(!poster_url(
            "https://s7.bad.osdb.link/features/1/2/3/123.jpg"
        ));
    }
    #[test]
    fn distinguish_episode_from_series() {
        let mut v = json!({"id":8,"title":"Test","imdb":12,"kind":"series","season":0,"episode":2});
        let selected = choice(&v).unwrap();
        assert_eq!(
            params(&selected),
            "episode_number=2&parent_imdb_id=12&season_number=0"
        );
        let mut info = json!({"parent_imdb_id":"12","season_number":0,"episode_number":"2"});
        assert!(matches(&info, &selected));
        info["episode_number"] = json!(3);
        assert!(!matches(&info, &selected));
        v["kind"] = json!("episode");
        assert_eq!(params(&choice(&v).unwrap()), "imdb_id=12");
    }
}
