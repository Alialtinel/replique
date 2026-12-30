//! Candidate scoring for parallel English/French cues.
use super::*;
use std::collections::BTreeMap;
type Table = HashMap<&'static str, HashMap<&'static str, (u8, u8)>>;
struct Extra {
    table: Table,
    alt: Lex,
    phrases: Phrases,
}
fn extra() -> &'static Extra {
    static DATA: OnceLock<Extra> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut table = Table::new();
        let mut alt = Lex::new();
        let mut phrases = Phrases::new();
        for l in include_str!("../ranks.tsv").lines() {
            let mut p = l.split('\t');
            let (x, y) = (p.next().unwrap(), p.next().unwrap());
            table.entry(x).or_default().insert(
                y,
                (
                    p.next().unwrap().parse().unwrap(),
                    p.next().unwrap().parse().unwrap(),
                ),
            );
        }
        for (multi, t) in [
            (false, include_str!("../alternatives.txt")),
            (true, include_str!("../more.txt")),
        ] {
            for l in t
                .trim_start_matches('\u{feff}')
                .lines()
                .map(str::trim)
                .filter(|s| !s.starts_with('#') && !s.is_empty())
            {
                let (a, b) = l.split_once('=').unwrap();
                for x in a.split('/') {
                    for y in b.split('/') {
                        if multi {
                            let v: Vec<_> = x.split_whitespace().map(str::to_owned).collect();
                            phrases
                                .entry(v[0].clone())
                                .or_default()
                                .push((v, y.split_whitespace().map(str::to_owned).collect()));
                        } else {
                            alt.entry(x.into()).or_default().push(y.into());
                        }
                    }
                }
            }
        }
        Extra {
            table,
            alt,
            phrases,
        }
    })
}
fn b(v: bool) -> f32 {
    if v {
        1.
    } else {
        0.
    }
}
fn mean(v: &[usize], n: usize) -> f32 {
    (v[0] + v[v.len() - 1] + 1) as f32 / (2 * n) as f32
}
fn intersects(p: &Group, q: &Group) -> bool {
    (0..2).any(|l| p[l].iter().any(|k| q[l].contains(k)))
}
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'à' | 'â' => 'a',
            'ù' | 'û' => 'u',
            'ô' => 'o',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}
fn similarity(x: &str, y: &str) -> f32 {
    if x == y {
        return 1.;
    }
    if x.len().min(y.len()) < 3 {
        return 0.;
    }
    let (x, y) = (fold(x), fold(y));
    let l = x.chars().zip(y.chars()).take_while(|(a, b)| a == b).count();
    l as f32 / x.chars().count().max(y.chars().count()) as f32
}
fn cat(w: &str) -> u8 {
    match w {
        "i" | "you" | "she" | "he" | "they" | "it" | "we" | "them" | "me" | "him" | "her"
        | "us" => 1,
        "your" | "his" | "our" | "their" | "my" | "a" | "an" | "the" | "this" | "that"
        | "those" | "these" | "some" | "any" => 2,
        "on" | "for" | "of" | "at" | "from" | "in" | "to" | "with" | "as" | "by" | "about"
        | "into" | "over" | "out" => 3,
        "is" | "am" | "are" | "s" | "were" | "was" | "has" | "have" | "had" | "ve" | "re" | "m"
        | "can" | "t" | "will" | "did" | "be" | "been" | "ll" | "being" | "do" => 4,
        "and" | "or" | "but" | "if" | "what" | "who" | "which" | "how" | "why" | "when"
        | "where" => 5,
        _ => 0,
    }
}
fn past(w: &str) -> bool {
    w.ends_with("ed")
        || matches!(
            w,
            "took"
                | "saw"
                | "said"
                | "told"
                | "heard"
                | "spent"
                | "put"
                | "found"
                | "gave"
                | "lost"
                | "made"
                | "thought"
                | "knew"
                | "felt"
                | "went"
                | "forgot"
                | "read"
                | "had"
                | "got"
                | "caught"
                | "brought"
                | "did"
                | "came"
                | "left"
                | "sent"
                | "became"
                | "sold"
                | "met"
                | "ate"
                | "bought"
                | "wrote"
                | "won"
                | "slept"
                | "fell"
                | "ran"
                | "paid"
                | "stood"
                | "chose"
                | "kept"
        )
}
fn part(w: &str) -> bool {
    [
        "é", "i", "u", "is", "it", "ert", "ée", "és", "ues", "us", "ue", "ées", "ise", "ite",
    ]
    .iter()
    .any(|s| w.ends_with(s))
}
fn aux(w: &str) -> bool {
    matches!(
        w,
        "ai" | "as"
            | "a"
            | "avons"
            | "avez"
            | "ont"
            | "avais"
            | "avait"
            | "avaient"
            | "avoir"
            | "était"
            | "est"
            | "suis"
            | "sommes"
            | "sont"
            | "êtes"
    )
}
#[derive(Default, Clone)]
struct Item {
    base: bool,
    idiom: bool,
    compound: bool,
    split: bool,
    alt: bool,
    uni: f32,
    sim: f32,
    prior: f32,
    freq: f32,
    back: f32,
}
fn extend(out: &mut BTreeMap<Group, Item>, a: &[String], f: &[String], i: usize, ph: &Phrases) {
    if let Some(v) = ph.get(&a[i]) {
        for (x, y) in v {
            // English separable phrasal verbs can straddle a short object.
            if x.len() == 2
                && matches!(
                    x[1].as_str(),
                    "up" | "off" | "on" | "around" | "out" | "back" | "down" | "away"
                )
                && matches!(
                    x[0].as_str(),
                    "pick"
                        | "give"
                        | "take"
                        | "turn"
                        | "call"
                        | "bring"
                        | "put"
                        | "send"
                        | "get"
                        | "figure"
                        | "wake"
                        | "let"
                        | "look"
                        | "set"
                )
            {
                for k in i + 2..(i + 5).min(a.len()) {
                    if x[1] == a[k]
                        && matches!(
                            a[i + 1].as_str(),
                            "me" | "him"
                                | "her"
                                | "us"
                                | "them"
                                | "it"
                                | "a"
                                | "the"
                                | "my"
                                | "your"
                                | "this"
                                | "that"
                        )
                    {
                        for (j, w) in f.windows(y.len()).enumerate() {
                            if w == y {
                                out.entry([vec![i, k], (j..j + y.len()).collect()])
                                    .or_default()
                                    .idiom = true;
                            }
                        }
                    }
                }
            }
            if a[i..].starts_with(x) {
                // Inversions, clitic pronouns and split negations may intervene.
                if y.len() == 2
                    && matches!(
                        y[0].as_str(),
                        "je" | "il"
                            | "nous"
                            | "on"
                            | "n"
                            | "ne"
                            | "ce"
                            | "elle"
                            | "tu"
                            | "ils"
                            | "vous"
                            | "ai"
                            | "as"
                            | "a"
                            | "avez"
                            | "ont"
                            | "avons"
                            | "elles"
                    )
                {
                    for j in 0..f.len() {
                        if f[j] != y[0] {
                            continue;
                        }
                        for k in j + 2..(j + 4).min(f.len()) {
                            if f[k] == y[1]
                                && f[j + 1..k].iter().all(|w| {
                                    matches!(
                                        w.as_str(),
                                        "le" | "la"
                                            | "l"
                                            | "les"
                                            | "me"
                                            | "m"
                                            | "ne"
                                            | "n"
                                            | "en"
                                            | "lui"
                                            | "y"
                                            | "tu"
                                            | "vous"
                                            | "t"
                                            | "nous"
                                            | "te"
                                            | "déjà"
                                            | "toujours"
                                            | "jamais"
                                    ) || y[0] == "ne"
                                        || y[0] == "n"
                                })
                            {
                                out.entry([(i..i + x.len()).collect(), vec![j, k]])
                                    .or_default()
                                    .idiom = true;
                            }
                        }
                    }
                }
                for (j, w) in f.windows(y.len()).enumerate() {
                    if w == y {
                        out.entry([(i..i + x.len()).collect(), (j..j + y.len()).collect()])
                            .or_default()
                            .idiom = true;
                    }
                }
            }
        }
    }
}
pub(super) fn candidates(a: &[String], f: &[String], base: &[Group]) -> Vec<(Group, Vec<f32>)> {
    candidates_with_extra(a, f, base, &[])
}

pub(super) fn candidates_with_extra(
    a: &[String],
    f: &[String],
    base: &[Group],
    extra_groups: &[Group],
) -> Vec<(Group, Vec<f32>)> {
    let (n, m) = (a.len(), f.len());
    if n == 0 || m == 0 || n.max(m) > 100 {
        return vec![];
    }
    let mut out = BTreeMap::<Group, Item>::new();
    for p in base {
        out.entry(p.clone()).or_default().base = true;
    }
    let ex = extra();
    let std = model();
    for (i, x) in a.iter().enumerate() {
        extend(&mut out, a, f, i, &std.phrases);
        extend(&mut out, a, f, i, &ex.phrases);
        let stem = if x.ends_with("ies") {
            format!("{}y", &x[..x.len() - 3])
        } else if x.len() > 3 {
            x.strip_suffix('s').unwrap_or(x).to_string()
        } else {
            x.clone()
        };
        let mut roots = vec![stem.as_str()];
        if x.len() > 4 {
            for ending in ["es", "ed", "ing", "d"] {
                if let Some(root) = x.strip_suffix(ending) {
                    roots.push(root);
                }
            }
        }
        let negative = x.ends_with('n') && a.get(i + 1).is_some_and(|t| t == "t");
        for (j, y) in f.iter().enumerate() {
            if out.len() > 384 {
                return vec![];
            }
            if (negative || x == "not" || x == "never")
                && y == if x == "never" { "jamais" } else { "pas" }
            {
                let neg = if negative { vec![i, i + 1] } else { vec![i] };
                if let Some(k) = (j.saturating_sub(6)..j)
                    .rev()
                    .find(|&k| matches!(f[k].as_str(), "ne" | "n"))
                {
                    out.entry([neg, vec![k, j]]).or_default().split = true;
                } else if negative {
                    out.entry([neg, vec![j]]).or_default().split = true;
                }
            }
            let sim = similarity(x, y);
            let r = std
                .ratings
                .get(x)
                .and_then(|z| z.get(y))
                .copied()
                .unwrap_or(0.);
            let (freq, back) = ex
                .table
                .get(x.as_str())
                .and_then(|v| v.get(y.as_str()))
                .copied()
                .unwrap_or((0, 0));
            let alt = roots.iter().any(|&root| {
                ex.alt.get(root).is_some_and(|v| v.contains(y))
                    || (root != x
                        && std
                            .ratings
                            .get(root)
                            .is_some_and(|v| v.get(y).is_some_and(|r| *r >= 0.15)))
            }) || (stem != *x
                && std.ratings.get(&stem).is_some_and(|v| v.contains_key(y)));
            if sim < 0.44 && r == 0. && freq + back == 0 && !alt {
                continue;
            }
            let key = [vec![i], vec![j]];
            let u = out.entry(key).or_default();
            u.uni = r.min(2.);
            u.alt = alt;
            u.freq = freq as f32;
            u.back = back as f32;
            u.sim = sim;
            if j > 0
                && (past(x)
                    || x.ends_with("ing")
                    || (i >= 2 && a[i - 1] == "t" && a[i - 2] == "didn"))
                && part(y)
            {
                if let Some(k) = (j.saturating_sub(3)..j).rev().find(|&k| {
                    aux(&f[k])
                        && f[k + 1..j].iter().all(|w| {
                            matches!(
                                w.as_str(),
                                "pas"
                                    | "jamais"
                                    | "déjà"
                                    | "bien"
                                    | "toujours"
                                    | "tout"
                                    | "même"
                                    | "vraiment"
                            )
                        })
                }) {
                    let mut v = u.clone();
                    v.base = false;
                    v.compound = true;
                    let key = [vec![i], vec![k, j]];
                    v.base = base.contains(&key);
                    out.insert(key, v);
                }
            }
        }
    }
    for (p, u) in out.clone() {
        if p[0].len() != 1 || p[1].len() != 1 || (u.uni < 0.05 && !u.alt && u.freq + u.back < 12.0)
        {
            continue;
        }
        let i = p[0][0];
        let j = p[1][0];
        if i >= 1
            && a[i].ends_with("ing")
            && matches!(a[i - 1].as_str(), "was" | "were")
            && ["ait", "ais", "aient", "ions", "iez"]
                .iter()
                .any(|s| f[j].ends_with(s))
        {
            out.entry([vec![i - 1, i], vec![j]]).or_default().idiom = true;
        }
        if j >= 1
            && matches!(f[j - 1].as_str(), "se" | "s" | "m" | "t")
            && (f[j].ends_with("er") || f[j].ends_with("ir") || f[j].ends_with("re"))
            && a[i].len() > 3
        {
            out.entry([vec![i], vec![j - 1, j]]).or_default().compound = true;
        }
    }
    // Merge before computing priors and competition. Preserve any existing evidence.
    for group in extra_groups {
        out.entry(group.clone()).or_default();
    }
    for (p, u) in &mut out {
        let d = (mean(&p[0], n) - mean(&p[1], m)).abs();
        let w2 = (u.freq + u.back) / 20.;
        u.prior = if u.idiom || u.split || u.compound || u.sim == 1. {
            1.
        } else if u.uni >= 1. {
            0.9
        } else if u.alt {
            0.73
        } else {
            (u.uni * 2.7).max(w2 * 0.88).max(u.sim * 0.82).min(1.)
        };
        u.prior = (u.prior + 0.07 * b(u.base) - d * 0.26).max(0.01);
    }
    let mut cand = vec![];
    for (p, u) in &out {
        let (i, j) = (p[0][0], p[1][0]);
        let x = &a[i];
        let y = &f[j];
        let (s, t) = (mean(&p[0], n), mean(&p[1], m));
        let mut other = [0f32; 2];
        let mut neighbors = [0f32; 4];
        let mut evidence = 0f32;
        let mut overlap = 0f32;
        let mut cross = 0f32;
        let mut competition = 0f32;
        let mut offsets = vec![];
        for (q, v) in &out {
            if q == p {
                continue;
            }
            if intersects(p, q) {
                for l in 0..2 {
                    if p[l].iter().any(|k| q[l].contains(k)) {
                        other[l] = other[l].max(v.prior);
                    }
                }
                if v.idiom || v.split || v.compound {
                    overlap = overlap.max((q[0].len() + q[1].len()) as f32);
                }
                if v.base {
                    competition = 1.;
                }
                continue;
            }
            if v.prior < 0.48 {
                continue;
            }
            let (ds, dt) = (mean(&q[0], n) - s, mean(&q[1], m) - t);
            let e = (ds - dt).abs();
            let k = if ds < 0. { 0 } else { 1 };
            let close = 1. / (1. + e * 5.);
            if ds * dt > 0. {
                neighbors[k] = neighbors[k].max(v.prior * close);
                if (ds * n as f32).abs() < 2.1 && (dt * m as f32).abs() < 2.1 {
                    neighbors[2 + k] = neighbors[2 + k].max(v.prior);
                }
                evidence += v.prior * close;
            } else {
                cross = cross.max(v.prior * ds.abs().min(dt.abs()));
            }
            if v.prior > 0.77 {
                offsets.push(ds - dt);
            }
        }
        offsets.sort_by(f32::total_cmp);
        let off = if offsets.is_empty() {
            (s - t).abs()
        } else {
            offsets[offsets.len() / 2].abs()
        };
        let nr = a.iter().filter(|v| *v == x).count();
        let mr = f.iter().filter(|v| *v == y).count();
        let repeat = nr == mr
            && a[..i].iter().filter(|v| *v == x).count()
                == f[..j].iter().filter(|v| *v == y).count();
        let mut feat = vec![
            b(u.base),
            b(u.idiom),
            b(u.compound),
            b(u.split),
            u.uni,
            b(u.alt),
            u.freq,
            u.back,
            u.freq + u.back,
            u.sim,
            b(u.sim == 1.),
            (s - t).abs(),
            n as f32,
            m as f32,
            (n.min(m) as f32) / (n.max(m) as f32),
            p[0].len() as f32,
            p[1].len() as f32,
            x.chars().count() as f32,
            y.chars().count() as f32,
            nr as f32,
            mr as f32,
            b(repeat),
            u.prior,
            overlap,
            competition,
            cross,
            evidence,
            off,
            other[0],
            other[1],
            u.prior - other[0],
            u.prior - other[1],
            b(past(x)),
            b(aux(y)),
            b(i == 0 && j == 0),
            b(i == n - 1 && j == m - 1),
        ];
        feat.extend(neighbors);
        for c in 0..6 {
            feat.push(b(cat(x) == c));
        }
        let fx = cat(x);
        feat.extend([
            b(p[0].len() > 1 || p[1].len() > 1),
            b(nr == mr),
            b(nr > 1 || mr > 1),
            b(fx == 1
                && matches!(
                    y.as_str(),
                    "je" | "tu"
                        | "vous"
                        | "il"
                        | "elle"
                        | "nous"
                        | "ils"
                        | "elles"
                        | "m"
                        | "j"
                        | "te"
                        | "t"
                        | "me"
                        | "on"
                        | "toi"
                        | "moi"
                        | "lui"
                )),
            b(fx == 2
                && matches!(
                    y.as_str(),
                    "le" | "la"
                        | "les"
                        | "l"
                        | "un"
                        | "une"
                        | "des"
                        | "ce"
                        | "ma"
                        | "mon"
                        | "ta"
                        | "ton"
                        | "votre"
                )),
            b(x.len() < 3
                && !matches!(
                    x.as_str(),
                    "i" | "an"
                        | "we"
                        | "or"
                        | "if"
                        | "me"
                        | "he"
                        | "oh"
                        | "my"
                        | "no"
                        | "us"
                        | "to"
                        | "in"
                        | "on"
                        | "as"
                        | "it"
                )),
            b(matches!(
                x.as_str(),
                "t" | "s" | "ll" | "re" | "ve" | "m" | "d"
            )),
            b(matches!(
                y.as_str(),
                "d" | "s" | "l" | "n" | "y" | "c" | "est"
            )),
            b(a.get(i + 1).is_some_and(|w| {
                matches!(
                    w.as_str(),
                    "t" | "s" | "ll" | "re" | "ve" | "m" | "d" | "to"
                )
            })),
            b(i > 0
                && matches!(
                    a[i - 1].as_str(),
                    "s" | "d" | "m" | "ll" | "have" | "was" | "going" | "am" | "are" | "had" | "ve"
                )),
            b(j > 0 && aux(&f[j - 1])),
            b(part(y)),
            b(x.ends_with("ing")),
            b(i == 0),
            b(j == 0),
            b(i == n - 1),
            b(j == m - 1),
            ((n - i) as f32 - (m - j) as f32).abs(),
            i.abs_diff(j) as f32,
            (u.freq.min(u.back)),
            b(u.freq > 0. && u.back > 0.),
            neighbors[0] + neighbors[1],
            neighbors[2] + neighbors[3],
            (u.prior.max(0.01)) / (1. + other[0] + other[1]),
        ]);
        cand.push((p.clone(), feat));
    }
    cand
}

enum Tree {
    End(f64),
    Branch(usize, f64, Box<Tree>, Box<Tree>),
}
impl Tree {
    fn load(v: &V) -> Self {
        let x = v.as_array().unwrap();
        if x.len() == 1 {
            return Self::End(x[0].as_f64().unwrap());
        }
        Self::Branch(
            x[0].as_u64().unwrap() as usize,
            x[1].as_f64().unwrap(),
            Box::new(Self::load(&x[2])),
            Box::new(Self::load(&x[3])),
        )
    }
    fn score(&self, v: &[f32]) -> f64 {
        match self {
            Self::End(q) => *q,
            Self::Branch(j, t, l, r) => {
                if v[*j] as f64 <= *t {
                    l.score(v)
                } else {
                    r.score(v)
                }
            }
        }
    }
}
fn confidence(v: &[f32]) -> f64 {
    static TREES: OnceLock<Vec<Tree>> = OnceLock::new();
    let trees = TREES.get_or_init(|| {
        let model: V = serde_json::from_str(include_str!("../ranker.json")).unwrap();
        model.as_array().unwrap().iter().map(Tree::load).collect()
    });
    let total = trees.iter().map(|t| t.score(v)).sum::<f64>();
    1. / (1. + (-total).exp())
}
pub(super) fn pick(choices: &[(Group, Vec<f32>)], fallback: Vec<Group>, min_score: f64) -> Vec<Group> {
    if choices.is_empty() {
        return fallback;
    }
    let mut sorted = choices
        .iter()
        .map(|(p, v)| (confidence(v), p))
        .filter(|(s, _)| *s >= min_score)
        .collect::<Vec<_>>();
    sorted.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut g: Vec<Group> = vec![];
    for (_, p) in sorted {
        if !g.iter().any(|q| intersects(p, q)) {
            g.push(p.clone());
        }
        if g.len() >= crate::subs::COLORS.len() {
            break;
        }
    }
    g.sort_by_key(|p| p[0][0]);
    g
}
