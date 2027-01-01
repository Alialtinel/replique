use crate::{json, V};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
type Lex = HashMap<String, Vec<String>>;
type Ratings = HashMap<String, HashMap<String, f32>>;
type Phrases = HashMap<String, Vec<(Vec<String>, Vec<String>)>>;
struct Model {
    lex: Lex,
    ratings: Ratings,
    phrases: Phrases,
}
#[allow(dead_code)]
pub fn dictionary() -> &'static Lex {
    &model().lex
}
fn model() -> &'static Model {
    static DATA: OnceLock<Model> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut ratings = Ratings::new();
        let mut lex = Lex::new();
        let mut phrases = Phrases::new();
        for s in include_str!("../lex.tsv").lines() {
            let row: Vec<_> = s
                .trim_start_matches('\u{feff}')
                .split_whitespace()
                .collect();
            let (x, y) = (row[0], row[1]);
            let (p, q, c) = (
                row[2].parse::<f32>().unwrap(),
                row[3].parse::<f32>().unwrap(),
                row[4].parse::<f32>().unwrap(),
            );
            let r = (p * q).sqrt() * (c / (c + 5.)).sqrt();
            if r >= 0.09 {
                lex.entry(x.to_string()).or_default().push(y.to_string());
            }
            ratings
                .entry(x.to_string())
                .or_default()
                .insert(y.to_string(), r);
        }
        for (multi, file) in [
            (false, include_str!("../words.txt")),
            (true, include_str!("../expressions.txt")),
        ] {
            for l in file
                .trim_start_matches('\u{feff}')
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.starts_with('#'))
            {
                let (en, fr) = l.split_once('=').unwrap();
                for e in en.split('/').map(str::trim) {
                    for f in fr.split('/').map(str::trim) {
                        if multi {
                            let a: Vec<_> = e.split_whitespace().map(String::from).collect();
                            let b: Vec<_> = f.split_whitespace().map(String::from).collect();
                            phrases.entry(a[0].clone()).or_default().push((a, b));
                        } else {
                            let val = ratings
                                .entry(e.to_owned())
                                .or_default()
                                .entry(f.to_owned())
                                .or_default();
                            *val = 1. + *val;
                            lex.entry(e.to_owned()).or_default().push(f.to_owned());
                        }
                    }
                }
            }
        }
        Model {
            lex,
            ratings,
            phrases,
        }
    })
}
#[derive(Debug)]
struct Line {
    words: Vec<String>,
    bounds: Vec<(usize, usize)>,
}
fn split(text: &str) -> Line {
    let mut line = Line {
        words: vec![],
        bounds: vec![],
    };
    let mut prev = 0;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if !c.is_alphanumeric() {
            if prev < i {
                line.words.push(text[prev..i].to_lowercase());
                line.bounds.push((prev, i));
            }
            prev = i + c.len_utf8();
        }
    }
    line
}
type Group = [Vec<usize>; 2];
fn matches(a: &[String], b: &[String], cut: f32) -> Vec<Group> {
    let data = model();
    let mut candidates = Vec::<(f32, Group)>::new();
    let dist = |i: usize, j: usize| {
        ((i as f32 + 0.5) / a.len() as f32 - (j as f32 + 0.5) / b.len() as f32).abs()
    };
    if a.len().max(b.len()) > 180 {
        return vec![];
    }
    for (i, x) in a.iter().enumerate() {
        if let Some(phrases) = data.phrases.get(x) {
            for (u, v) in phrases {
                if a[i..].starts_with(u) {
                    for (j, w) in b.windows(v.len()).enumerate() {
                        if w == v {
                            // Short grammatical expressions are unreliable when only one
                            // side repeats, or when a match crosses a speaker boundary.
                            let count_en = a.windows(u.len()).filter(|x| *x == u).count();
                            let count_fr = b.windows(v.len()).filter(|x| *x == v).count();
                            if count_en != count_fr {
                                continue;
                            }
                            if count_en > 1
                                && a[..i].windows(u.len()).filter(|x| *x == u).count()
                                    != b[..j].windows(v.len()).filter(|x| *x == v).count()
                            {
                                continue;
                            }
                            if u.len() <= 2
                                && matches!(
                                    x.as_str(),
                                    "that"
                                        | "it"
                                        | "this"
                                        | "there"
                                        | "at"
                                        | "you"
                                        | "we"
                                        | "she"
                                        | "he"
                                        | "what"
                                        | "going"
                                        | "gonna"
                                        | "i"
                                        | "they"
                                )
                                && dist(i, j) > 0.39
                            {
                                continue;
                            }
                            if x == "going"
                                && a.get(i + 2).is_some_and(|s| {
                                    matches!(
                                        s.as_str(),
                                        "the"
                                            | "my"
                                            | "your"
                                            | "our"
                                            | "his"
                                            | "her"
                                            | "a"
                                            | "their"
                                            | "an"
                                    )
                                })
                            {
                                continue;
                            }
                            if x == "what"
                                && v.last().is_some_and(|s| s == "ce")
                                && b.get(j + v.len()).is_some_and(|s| s == "qu")
                            {
                                continue;
                            }
                            if u.first().is_some_and(|s| s == "want")
                                && b.get(j + v.len()).is_some_and(|s| s == "que")
                            {
                                continue;
                            }
                            if u.len() == 1 && v.len() == 1 && dist(i, j) > 0.4 {
                                continue;
                            }
                            candidates.push((
                                10. + (u.len() + v.len()) as f32 - dist(i, j),
                                [(i..i + u.len()).collect(), (j..j + v.len()).collect()],
                            ));
                        }
                    }
                }
            }
        }
        // English contracted negative and French split negation.
        let neg = if x == "not" || x == "never" {
            1
        } else if x.ends_with('n') && a.get(i + 1).is_some_and(|t| t == "t") {
            2
        } else {
            0
        };
        // Modal verbs need the modal meaning in French too. Only an explicit
        // phrase rule can pair "can't" or "shouldn't" with a French expression.
        if neg == 1 || (neg == 2 && matches!(x.as_str(), "don" | "doesn" | "didn")) {
            for (j, y) in b.iter().enumerate() {
                if y == if x == "never" { "jamais" } else { "pas" } {
                    let mut f = vec![j];
                    if let Some(k) = (j.saturating_sub(6)..j)
                        .rev()
                        .find(|&k| matches!(b[k].as_str(), "ne" | "n"))
                    {
                        f.insert(0, k);
                    }
                    if neg == 2
                        && (f.len() < 2
                            || dist(i, j) > 0.44
                            || a.get(i + 2).is_some_and(|w| {
                                matches!(w.as_str(), "you" | "he" | "she" | "we" | "they")
                            }))
                    {
                        continue;
                    }
                    candidates.push((15. - dist(i, j), [(i..i + neg).collect(), f]));
                }
            }
        }
        if neg == 2 || x == "t" {
            continue;
        }
        // Avoid aligning a single token cut from a lexicalized compound.
        if matches!(
            x.as_str(),
            "grandfather"
                | "grandmother"
                | "grandparents"
                | "grandchildren"
                | "grandma"
                | "grandpa"
                | "somebody"
                | "anyone"
                | "anybody"
                | "over"
                | "somehow"
                | "somewhere"
                | "however"
                | "something"
                | "whatever"
                | "might"
                | "let"
                | "may"
                | "else"
                | "cannot"
                | "alone"
                | "someone"
                | "mr"
                | "mrs"
                | "through"
                | "almost"
                | "elsewhere"
        ) {
            continue;
        }
        if (x == "here" || x == "there") && i > 0 && matches!(a[i - 1].as_str(), "over" | "right") {
            continue;
        }
        if x == "be"
            && i > 0
            && matches!(
                a[i - 1].as_str(),
                "might" | "may" | "will" | "would" | "could" | "should"
            )
        {
            continue;
        }
        if x == "i" && a.get(i + 1).is_some_and(|v| v == "mean") {
            continue;
        }
        if x == "me" && i > 0 && a[i - 1] == "do" {
            continue;
        }
        if x == "s" || x == "m" || x == "d" || x == "ve" || x == "ll" || x == "re" {
            continue;
        }
        let options = data.ratings.get(x);
        for (j, y) in b.iter().enumerate() {
            let r = options.and_then(|m| m.get(y)).copied().unwrap_or(0.);
            let same = x == y
                && (x.len() >= 3 || x.parse::<u64>().is_ok())
                && !matches!(
                    x.as_str(),
                    "est"
                        | "son"
                        | "car"
                        | "are"
                        | "the"
                        | "que"
                        | "for"
                        | "don"
                        | "une"
                        | "les"
                        | "sur"
                        | "pas"
                        | "non"
                        | "ton"
                        | "but"
                        | "out"
                        | "you"
                        | "des"
                        | "can"
                );
            let cognate =
                x.len().min(y.len()) >= 5 && x.trim_end_matches('s') == y.trim_end_matches('s');
            let common = matches!(
                x.as_str(),
                "you"
                    | "i"
                    | "he"
                    | "she"
                    | "me"
                    | "my"
                    | "your"
                    | "his"
                    | "her"
                    | "our"
                    | "they"
                    | "we"
                    | "us"
                    | "an"
                    | "the"
                    | "a"
                    | "of"
                    | "on"
                    | "for"
                    | "from"
                    | "to"
                    | "in"
                    | "and"
                    | "but"
                    | "or"
                    | "if"
                    | "am"
                    | "is"
                    | "was"
                    | "were"
                    | "be"
                    | "are"
                    | "that"
                    | "this"
                    | "it"
                    | "not"
            );
            let d = dist(i, j);
            if y == "grand"
                && b.get(j + 1)
                    .is_some_and(|w| matches!(w.as_str(), "père" | "mère" | "papa" | "maman"))
            {
                continue;
            }
            if j > 0
                && matches!(b[j - 1].as_str(), "grand" | "beau" | "belle" | "grands")
                && matches!(
                    y.as_str(),
                    "père" | "mère" | "papa" | "maman" | "parents" | "frère" | "sœur"
                )
            {
                continue;
            }
            if y == "être" && j > 0 && b[j - 1] == "peut" {
                continue;
            }
            if y == "là" && b.get(j + 1).is_some_and(|s| s == "bas") {
                continue;
            }
            if matches!(
                y.as_str(),
                "je" | "j"
                    | "tu"
                    | "nous"
                    | "vous"
                    | "on"
                    | "il"
                    | "elle"
                    | "te"
                    | "t"
                    | "me"
                    | "m"
                    | "toi"
                    | "moi"
            ) && d > 0.21
            {
                continue;
            }
            if matches!(
                x.as_str(),
                "that"
                    | "this"
                    | "is"
                    | "it"
                    | "are"
                    | "on"
                    | "in"
                    | "for"
                    | "was"
                    | "were"
                    | "about"
                    | "like"
                    | "as"
            ) && d > 0.19
            {
                continue;
            }

            if matches!(
                x.as_str(),
                "through" | "trust" | "matter" | "going" | "more" | "about"
            ) && r < 1.
            {
                continue;
            }
            if x == "what"
                && a.iter().filter(|e| *e == x).count() != b.iter().filter(|f| *f == y).count()
            {
                continue;
            }

            // Abstain on isolated fragments and on competing grammatical tokens.
            let weak = matches!(
                x.as_str(),
                "that"
                    | "just"
                    | "what"
                    | "it"
                    | "and"
                    | "is"
                    | "in"
                    | "on"
                    | "have"
                    | "are"
                    | "the"
                    | "a"
                    | "you"
                    | "i"
                    | "he"
                    | "she"
                    | "we"
                    | "me"
                    | "us"
                    | "they"
                    | "his"
                    | "my"
                    | "as"
                    | "to"
                    | "of"
                    | "for"
                    | "when"
                    | "your"
                    | "or"
                    | "this"
                    | "them"
                    | "him"
                    | "about"
                    | "all"
                    | "her"
            );
            if weak
                && (a.iter().filter(|e| *e == x).count() > 1
                    || b.iter()
                        .filter(|f| options.is_some_and(|o| o.get(*f).is_some_and(|&v| v >= 1.)))
                        .count()
                        > 1)
            {
                continue;
            }
            if x == "all" && y == "tout" && b.get(j + 1).is_some_and(|w| w == "le") {
                continue;
            }
            if x == "in"
                && y == "en"
                && !a.get(i + 1).is_some_and(|v| {
                    b.get(j + 1).is_some_and(|w| {
                        data.ratings.get(v).is_some_and(|m| m.contains_key(w)) || v == w
                    })
                })
            {
                continue;
            }
            if matches!(
                x.as_str(),
                "anything"
                    | "looks"
                    | "downtown"
                    | "twice"
                    | "santa"
                    | "once"
                    | "breakfast"
                    | "home"
                    | "somebody"
                    | "today"
            ) && r < 1.
            {
                continue;
            }
            if x == "want"
                && a.get(i + 1).is_some_and(|s| s == "to")
                && b.get(j + 1).is_some_and(|s| s == "que")
            {
                continue;
            }
            if matches!(x.as_str(), "you" | "i" | "he" | "she" | "we" | "they") && d > 0.26 {
                continue;
            }

            if x == "that"
                && matches!(y.as_str(), "ce" | "cet" | "cette")
                && a.get(i + 1).is_some_and(|w| w == "s")
            {
                continue;
            }
            if x == "cause" && y == "cause" && b.get(j + 1).is_some_and(|w| w == "de") {
                continue;
            }
            if x == "yeah" && a.get(i + 1).is_some_and(|w| w == "right") {
                continue;
            }
            if matches!(
                x.as_str(),
                "you"
                    | "i"
                    | "me"
                    | "them"
                    | "he"
                    | "she"
                    | "we"
                    | "they"
                    | "your"
                    | "our"
                    | "his"
                    | "my"
                    | "it"
                    | "that"
                    | "this"
                    | "but"
                    | "for"
                    | "us"
                    | "in"
            ) && d > 0.32
            {
                continue;
            }
            if matches!(
                x.as_str(),
                "a" | "an"
                    | "the"
                    | "of"
                    | "to"
                    | "on"
                    | "is"
                    | "or"
                    | "are"
                    | "was"
                    | "that"
                    | "there"
            ) && d > 0.24
            {
                continue;
            }
            if x == "that"
                && i > 0
                && matches!(
                    a[i - 1].as_str(),
                    "said" | "know" | "say" | "knew" | "think" | "thought" | "sure"
                )
            {
                continue;
            }
            let score = if same || cognate {
                5.
            } else if r >= 1. {
                if common && d > 0.46 {
                    continue;
                }
                if matches!(x.as_str(), "of" | "to" | "the" | "a" | "an") {
                    0.65
                } else if common {
                    1. + (r - 1.) * 0.45
                } else {
                    3. + (r - 1.) * 0.45
                }
            } else {
                if r < cut
                    || (r < 0.17 && d > 0.22)
                    || (r < 0.13 && (x.len() < 5 || y.len() < 5))
                    || matches!(x.as_str(), "there" | "just" | "okay")
                    || common
                    || x.len() < 3
                    || y.len() < 3
                    || d > 0.43
                    || matches!(
                        x.as_str(),
                        "has"
                            | "have"
                            | "had"
                            | "did"
                            | "would"
                            | "could"
                            | "will"
                            | "should"
                            | "there"
                            | "all"
                            | "some"
                            | "any"
                            | "what"
                            | "about"
                            | "out"
                            | "got"
                            | "one"
                            | "like"
                            | "get"
                            | "how"
                            | "them"
                            | "than"
                            | "these"
                            | "those"
                            | "being"
                            | "been"
                            | "can"
                            | "more"
                            | "into"
                            | "why"
                            | "just"
                            | "which"
                            | "who"
                            | "much"
                            | "him"
                    )
                {
                    continue;
                }
                2. + r
            };
            // Keep a French compound past tense together when the English side
            // has a simple past and the immediately preceding token is an auxiliary.
            let past = x.ends_with("ed")
                || matches!(
                    x.as_str(),
                    "said"
                        | "told"
                        | "saw"
                        | "heard"
                        | "thought"
                        | "had"
                        | "got"
                        | "did"
                        | "gave"
                        | "knew"
                        | "took"
                        | "made"
                        | "found"
                        | "bought"
                        | "met"
                        | "put"
                        | "read"
                        | "ate"
                        | "wrote"
                        | "lost"
                        | "went"
                        | "came"
                        | "forgot"
                        | "felt"
                        | "left"
                        | "spent"
                        | "sent"
                        | "brought"
                        | "won"
                        | "understood"
                );
            let compound = past
                && r > 0.
                && j >= 1
                && matches!(
                    b[j - 1].as_str(),
                    "ai" | "as" | "a" | "avons" | "avez" | "ont"
                )
                && [
                    "é", "i", "u", "is", "it", "ert", "ée", "és", "ues", "ue", "ées",
                ]
                .iter()
                .any(|end| y.ends_with(end))
                && !(i > 0
                    && matches!(
                        a[i - 1].as_str(),
                        "have" | "had" | "has" | "ve" | "s" | "was" | "were" | "is" | "be"
                    ));
            let fr = if compound { vec![j - 1, j] } else { vec![j] };
            candidates.push((score - 0.74 * d, [vec![i], fr]));
        }
    }
    // Order repeated identical pairs consistently, even when one subtitle spans several others.
    candidates.retain(|(_, p)| {
        if p[0].len() != 1 || p[1].len() != 1 {
            return true;
        }
        let i = p[0][0];
        let j = p[1][0];
        let count = |w: &[String], v: &String| w.iter().filter(|s| *s == v).count();
        let n = count(a, &a[i]);
        n == 1 || n != count(b, &b[j]) || count(&a[..i], &a[i]) == count(&b[..j], &b[j])
    });
    candidates.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut used = [HashSet::<usize>::new(), HashSet::new()];
    let mut g = Vec::new();
    for (_, pair) in candidates {
        if pair[0].len() == 1 && pair[1].len() == 1 {
            let (i, j) = (pair[0][0], pair[1][0]);
            let x = a[i].as_str();
            let near = |di: isize, dj: isize, range: usize| {
                g.iter().any(|p: &Group| {
                    p[0].iter()
                        .any(|&e| (e as isize - i as isize - di).unsigned_abs() <= range)
                        && p[1]
                            .iter()
                            .any(|&f| (f as isize - j as isize - dj).unsigned_abs() <= range)
                })
            };
            if matches!(
                x,
                "the"
                    | "an"
                    | "a"
                    | "his"
                    | "my"
                    | "our"
                    | "your"
                    | "their"
                    | "this"
                    | "these"
                    | "those"
            ) && !near(2, 2, 1)
            {
                continue;
            }
            if matches!(
                x,
                "of" | "to"
                    | "are"
                    | "is"
                    | "was"
                    | "were"
                    | "am"
                    | "in"
                    | "on"
                    | "from"
                    | "for"
                    | "that"
                    | "it"
            ) && !near(0, 0, 2)
                && a.len().max(b.len()) > 3
            {
                continue;
            }
        }
        if (0..2).any(|l| pair[l].iter().any(|i| used[l].contains(i))) {
            continue;
        }
        for l in 0..2 {
            used[l].extend(&pair[l]);
        }
        g.push(pair);
        if g.len() == 6 {
            break;
        }
    }
    // Avoid coloring an isolated connective in mismatched dialogue.
    if g.len() == 1
        && a.len().max(b.len()) > 4
        && g[0][0].len() == 1
        && matches!(
            a[g[0][0][0]].as_str(),
            "i" | "you"
                | "they"
                | "we"
                | "he"
                | "she"
                | "it"
                | "is"
                | "his"
                | "the"
                | "a"
                | "and"
                | "or"
                | "so"
                | "that"
                | "in"
                | "but"
                | "on"
                | "for"
                | "this"
                | "are"
                | "my"
                | "your"
        )
    {
        g.clear();
    }
    g.sort_by_key(|p| p[0][0]);
    g
}
#[path = "grouping.rs"]
mod grouping;
#[path = "rescore.rs"]
mod rescore;
// Only the two token lists determine the candidate features. Keep one preview
// in memory, never a full movie. Timing, punctuation, selection and grouping
// always come from the current request, just as in a regular batch.
struct PreviewCandidates {
    words: [Vec<String>; 2],
    base: Vec<Group>,
    choices: Vec<(Group, Vec<f32>)>,
}

fn align(r: &V, min_score: f64, mode: grouping::Mode, preview: bool) -> V {
    let text = [r["en"].as_str().unwrap(), r["fr"].as_str().unwrap_or("")];
    let lines = text.map(split);
    let prepare = || {
        let base = matches(&lines[0].words, &lines[1].words, 0.07);
        let choices = rescore::candidates(&lines[0].words, &lines[1].words, &base);
        (base, choices)
    };
    let g = if preview && text.iter().all(|s| s.len() < 10000) {
        static CACHE: std::sync::Mutex<Option<PreviewCandidates>> = std::sync::Mutex::new(None);
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = cache.as_ref() {
            if (0..2).any(|i| old.words[i] != lines[i].words) {
                *cache = None;
            }
        }
        let cached = cache.get_or_insert_with(|| {
            let (base, choices) = prepare();
            PreviewCandidates {
                words: lines.each_ref().map(|l| l.words.clone()),
                base,
                choices,
            }
        });
        rescore::pick(&cached.choices, cached.base.clone(), min_score)
    } else {
        let (base, choices) = prepare();
        rescore::pick(&choices, base, min_score)
    };
    let (g, chunks) = grouping::render(mode, &lines, text, g);
    json!({"start":r["start"],"end":r["end"],"chunks":chunks,"count":g.len(),"flagged":g.is_empty(),"missing":text[1].is_empty()})
}
pub fn batch(v: &V) -> crate::Result<V> {
    let mode = match v.get("grouping") {
        None => grouping::Mode::Model,
        Some(value) => grouping::Mode::parse(value.as_str().ok_or("Invalid grouping")?)?,
    };
    let min_score = match v.get("minScore") {
        None => 0.80,
        Some(value) => value
            .as_f64()
            .filter(|s| (0.0..=1.0).contains(s))
            .ok_or("Minimum match score must be a number between 0 and 1.")?,
    };
    let rows = v["rows"].as_array().ok_or("Missing cues")?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        if r["en"].as_str().is_none_or(|t| t.trim().is_empty()) {
            return Err("Missing English text".into());
        }
        out.push(align(
            r,
            min_score,
            mode,
            rows.len() == 1 && v["preview"] == true,
        ))
    }
    Ok(V::Array(out))
}
#[test]
fn phrase_pair() {
    let r = json!({"en":"Thank you.","fr":"Merci."});
    for min_score in [0.70, 0.75, 0.80] {
        let result = align(&r, min_score, grouping::Mode::Model, false);
        assert_eq!(result["count"], 1);
        assert_eq!(result["chunks"][0][0][1], result["chunks"][1][0][1]);
    }
}

#[test]
fn preview_reuses_only_compatible_candidates_and_matches_ass() {
    for (i, (en, fr)) in [
        (
            "I don't feel like going out tonight.",
            "Je n'ai pas envie de sortir ce soir.",
        ),
        (
            "I don’t feel like going out tonight!",
            "Je n’ai pas envie de sortir ce soir !",
        ),
        ("I miss you.", "Tu me manques."),
        ("I miss you.", "Vous me manquez."),
        ("Thank you.", "Merci."),
    ]
    .into_iter()
    .enumerate()
    {
        for mode in ["model", "grammar", "expressions"] {
            for cutoff in [0.80, 0.70, 0.64, 1.0] {
                let mut v = json!({"minScore":cutoff, "grouping":mode,
                    "rows":[{"start":i*1000,"end":i*1000+950,"en":en,"fr":fr}]});
                let regular = batch(&v).unwrap();
                v["preview"] = json!(true);
                let preview = batch(&v).unwrap();
                assert_eq!(preview, regular);
                assert_eq!(
                    crate::subs::ass(preview.as_array().unwrap()).unwrap(),
                    crate::subs::ass(regular.as_array().unwrap()).unwrap()
                );
            }
        }
    }
}

#[test]
fn validate_model_score_and_apply_it_to_every_row() {
    let rows = json!([{"en":"Thank you.", "fr":"Merci."}, {"en":"Thank you.", "fr":"Merci."}]);
    let default = batch(&json!({"rows":rows})).unwrap();
    let scored = |score: V| batch(&json!({"rows":rows,"minScore":score}));
    assert_eq!(default, scored(json!(0.80)).unwrap());
    for row in scored(json!(1.0)).unwrap().as_array().unwrap() {
        assert_eq!(row["count"], 0);
    }
    for invalid in [json!(-0.1), json!(1.1), json!(null), json!("0.8")] {
        assert!(scored(invalid).is_err());
    }
}

#[test]
fn learning_preferences_roundtrip_preview_review_and_ass() {
    // Each reading has its own hand-written reference, including disjoint fragments.
    let row = json!({"start":1000,"end":3000,"en":"I don’t feel like going out tonight.","fr":"Je n'ai pas envie de sortir ce soir."});
    let run = |mode: V| batch(&json!({"rows":[row],"grouping":mode,"minScore":0.75}));
    assert!(run(json!("unknown")).is_err());
    assert!(run(json!(null)).is_err());
    assert_eq!(
        run(json!("model")).unwrap(),
        batch(&json!({"rows":[row],"minScore":0.75})).unwrap()
    );
    for (mode, pairs) in [
        (
            "grammar",
            vec![
                ("I", "Je"),
                ("don’t", "n|pas"),
                ("feel like", "ai|envie de"),
                ("going out", "sortir"),
                ("tonight", "ce soir"),
            ],
        ),
        (
            "expressions",
            vec![
                ("I don’t feel like", "Je n'ai pas envie de"),
                ("going out", "sortir"),
                ("tonight", "ce soir"),
            ],
        ),
    ] {
        let groups: Vec<_> = pairs.iter().map(|(en,fr)| {
            json!({"en":en.split('|').collect::<Vec<_>>(), "fr":fr.split('|').collect::<Vec<_>>(), "confidence":1})
        }).collect();
        let reviewed = crate::subs::paint(&row, &json!({"groups":groups})).unwrap();
        assert_eq!(reviewed["count"], pairs.len());
        let preview = run(json!(mode)).unwrap();
        assert_eq!(preview[0]["chunks"], reviewed["chunks"]);
        let ass = crate::subs::ass(preview.as_array().unwrap()).unwrap();
        assert_eq!(ass, crate::subs::ass(&[reviewed]).unwrap());
        assert!(ass.contains("0:00:01.00,0:00:03.00"));
        assert!(ass.contains(if mode == "grammar" {
            r"{\1c&H70CFFF&}don’t{\1c&HFFFFFF&}"
        } else {
            r"{\1c&HFFE76E&}I don’t feel like{\1c&HFFFFFF&}"
        }));
    }
}
