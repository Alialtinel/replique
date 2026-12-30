//! Offline candidate-generation experiment. Built into the CLI test binary only.
use super::{align, grouping, matches, render, rescore, split, Group, V};
use crate::{json, subs, validate};
use std::{collections::BTreeSet, env, fs, time::Instant};

type Choice = (Group, Vec<f32>);
const CUT: f32 = 0.070;
const MIN: f64 = 0.80;

// pick() returns disjoint groups ordered by their first English token.
// A boundary can stand in for one anchor, never for both.
fn gaps(n: [usize; 2], anchors: &[Group], pool: &[Choice]) -> Vec<Group> {
    let mut added = BTreeSet::new();
    if !anchors.is_empty() {
        for i in 0..=anchors.len() {
            let start = [0, 1].map(|k| {
                if i == 0 {
                    0
                } else {
                    anchors[i - 1][k].last().unwrap() + 1
                }
            });
            let end = [0, 1].map(|k| anchors.get(i).map_or(n[k], |g| g[k][0]));
            if (0..2).any(|k| !(1..=3).contains(&end[k].saturating_sub(start[k]))) {
                continue;
            }

            // Check every anchor, including ones outside this adjacent pair.
            // A reordered link may cross the cut without taking a gap token.
            if anchors.iter().any(|g| {
                (0..2).any(|k| g[k].iter().any(|t| (start[k]..end[k]).contains(t)))
                    || (g[0].last().unwrap() < &start[0]) != (g[1].last().unwrap() < &start[1])
            }) {
                continue;
            }
            let proposal = [0, 1].map(|k| (start[k]..end[k]).collect());
            if !pool.iter().any(|(g, _)| g == &proposal) {
                added.insert(proposal);
            }
        }
    }
    added.into_iter().collect()
}

fn run(row: &V, expand: bool) -> (V, Vec<Choice>) {
    let text = [
        row["en"].as_str().unwrap(),
        row["fr"].as_str().unwrap_or(""),
    ];
    let lines = text.map(split);
    let [a, f] = lines.each_ref().map(|l| l.words.as_slice());
    let base = matches(a, f, CUT);
    let mut pool = rescore::candidates(a, f, &base);
    let mut links = rescore::pick(&pool, base.clone(), MIN);
    if expand && !pool.is_empty() {
        let added = gaps([a.len(), f.len()], &links, &pool);
        if !added.is_empty() {
            pool = rescore::candidates_with_extra(a, f, &base, &added);
            links = rescore::pick(&pool, base, MIN);
        }
    }
    (
        render(row, text, lines, &pool, links, grouping::Mode::Model),
        pool,
    )
}

fn link(i: usize, j: usize) -> Group {
    [vec![i], vec![j]]
}

#[test]
fn short_gap_and_repeated_words() {
    // Fix the anchor so changes to the learned scores cannot weaken this geometry test.
    let pair = ["Everything okay?", "Tout va bien ?"].map(split);
    let n = pair.each_ref().map(|l| l.words.len());
    let anchor = [link(0, 0)];
    let phrase = [vec![1], vec![1, 2]];
    assert_eq!(gaps(n, &anchor, &[]), vec![phrase.clone()]);
    assert!(gaps(n, &anchor, &[(phrase, vec![])]).is_empty());

    let repeated = ["Yes yes yes", "Oui oui oui"].map(split);
    let n = repeated.each_ref().map(|l| l.words.len());
    assert_eq!(gaps(n, &[link(0, 0), link(2, 2)], &[]), vec![link(1, 1)]);
    assert_eq!(
        gaps([4, 4], &[link(3, 3)], &[]),
        vec![[vec![0, 1, 2], vec![0, 1, 2]]]
    );
}

#[test]
fn reject_unsupported_gaps() {
    assert!(gaps([2, 2], &[], &[]).is_empty());
    assert!(gaps([2, 1], &[link(0, 0)], &[]).is_empty());
    assert!(gaps([2, 5], &[link(0, 0)], &[]).is_empty());
    assert!(gaps([5, 5], &[link(0, 4), link(1, 1), link(3, 3)], &[]).is_empty());
    assert!(gaps(
        [5, 5],
        &[link(0, 2), link(1, 1), link(3, 3), link(4, 4)],
        &[]
    )
    .is_empty());
}

#[test]
fn rescore_existing_competitors_without_inventing_evidence() {
    let [a, f] = ["zaxxy quux", "zoulou floup"].map(split);
    let base = [link(0, 0)];
    let ordinary = rescore::candidates(&a.words, &f.words, &base);
    let new = [vec![0], vec![0, 1]];
    let pool = rescore::candidates_with_extra(
        &a.words,
        &f.words,
        &base,
        &[base[0].clone(), new.clone(), new.clone()],
    );
    assert_eq!(pool.len(), ordinary.len() + 1);
    let features = |g: &Group| &pool.iter().find(|(p, _)| p == g).unwrap().1;
    // Columns 28 and 29 (zero based) are the strongest overlapping priors.
    assert_eq!(features(&base[0])[28..30], [0.01, 0.01]);
    assert_eq!(ordinary[0].1[28..30], [0., 0.]);
    assert_eq!(features(&new)[..11], [0.; 11]);
    assert!(!rescore::pick(&pool, base.to_vec(), MIN).contains(&new));
}

#[test]
fn do_not_color_an_unsupported_link_between_two_names() {
    let row = json!({"en":"Helena zaxxy Dominic.", "fr":"Helena floup Dominic."});
    let (baseline, pool) = run(&row, false);
    let (expanded, added) = run(&row, true);
    assert_eq!(baseline["links"], json!([link(0, 0), link(2, 2)]));
    assert_eq!(added.len(), pool.len() + 1);
    assert!(added.iter().any(|(g, _)| *g == link(1, 1)));
    assert_eq!(expanded["links"], baseline["links"]);
    assert_eq!(expanded["chunks"], baseline["chunks"]);
}

#[test]
fn baseline_parity_and_sparse_fallback() {
    for row in [
        json!({"en":"Everything okay?", "fr":"Tout va bien ?"}),
        json!({"en":"Yes yes yes", "fr":"Oui oui oui"}),
        json!({"en":"I am ready.", "fr":"Je suis prêt."}),
        json!({"en":"Missing"}),
    ] {
        let baseline = align(&row, CUT, MIN, grouping::Mode::Model);
        assert_eq!(run(&row, false).0, baseline);
        if row["fr"].is_null() {
            assert_eq!(run(&row, true).0, baseline);
        }
    }
}

#[derive(Default)]
struct Counts {
    gold: usize,
    proposed: usize,
    reachable: usize,
    shown: usize,
    exact: usize,
}

impl Counts {
    fn add(&mut self, gold: &[Group], pool: &[Choice], links: &[Group], multi_only: bool) {
        let include = |g: &Group| !multi_only || g.iter().any(|side| side.len() > 1);
        self.gold += gold.iter().filter(|g| include(g)).count();
        for (g, _) in pool.iter().filter(|(g, _)| include(g)) {
            self.proposed += 1;
            self.reachable += usize::from(gold.contains(g));
        }
        for g in links.iter().filter(|g| include(g)) {
            self.shown += 1;
            self.exact += usize::from(gold.contains(g));
        }
    }

    fn print(&self, name: &str) {
        let pct = |n: usize, d: usize| {
            if d == 0 {
                "n/a".into()
            } else {
                format!("{:.2}%", 100. * n as f64 / d as f64)
            }
        };
        println!("{name}: {} proposals, reachable {}/{} ({}), exact {}/{}, {} FP, precision {}, recall {}",
            self.proposed, self.reachable, self.gold, pct(self.reachable, self.gold),
            self.exact, self.shown, self.shown-self.exact, pct(self.exact, self.shown), pct(self.exact, self.gold));
    }
}

#[test]
fn count_whole_groups_and_keep_unreachable_references() {
    let gold = [link(0, 0), [vec![1], vec![1, 2]], link(2, 3)];
    let pool = vec![
        (link(0, 0), vec![]),
        (link(1, 1), vec![]),
        (gold[1].clone(), vec![]),
    ];
    let shown = [link(0, 0), link(1, 1)];
    let mut total = Counts::default();
    total.add(&gold, &pool, &shown, false);
    assert_eq!(
        (total.reachable, total.exact, total.shown, total.gold),
        (2, 1, 2, 3)
    );
    let mut multi = Counts::default();
    multi.add(&gold, &pool, &shown, true);
    assert_eq!(
        (multi.reachable, multi.exact, multi.shown, multi.gold),
        (1, 0, 0, 1)
    );
}

fn read(key: &str) -> Vec<u8> {
    let path = env::var_os(key)
        .unwrap_or_else(|| panic!("Set {key} as described in research/gaps/README.md"));
    fs::read(path).unwrap()
}

fn paired() -> V {
    let en = subs::parse(&read("GAPS_EN")).unwrap();
    let fr = subs::parse(&read("GAPS_FR")).unwrap();
    let en = en.as_array().unwrap();
    let (adj, _) = validate::synchronize(en, fr.as_array().unwrap()).unwrap();
    subs::pair(en, &adj)
}

fn evaluate(input: &[V], labels: &V) {
    let mut counts: [Counts; 4] = Default::default();
    let mut cues = 0;
    let mut affected = 0;
    let mut revised = 0;
    let mut over_threshold = 0;
    let mut changed = 0;
    let mut selected_new = 0;
    for (id, label) in labels
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, l)| l["set"] == "test")
    {
        let row = &input[id.parse::<usize>().unwrap().checked_sub(1).unwrap()];
        let n = ["en", "fr"].map(|k| split(row[k].as_str().unwrap_or("")).words.len());
        let (baseline, pool) = run(row, false);
        assert!(
            baseline == align(row, CUT, MIN, grouping::Mode::Model),
            "Baseline parity failed at cue {id}"
        );
        let proposed: Vec<_> = pool.iter().map(|(g, _)| g.clone()).collect();
        assert!(
            json!(n) == label["n"] && json!(proposed) == label["proposals"],
            "Input or candidate snapshot mismatch at cue {id}"
        );
        let (trial, expanded) = run(row, true);
        cues += 1;
        affected += usize::from(expanded.len() != pool.len());
        changed += usize::from(trial["links"] != baseline["links"]);
        // Isolate each new proposal after feature computation to separate
        // threshold failures from losses during conflict resolution.
        for choice in &expanded {
            if !proposed.contains(&choice.0) {
                over_threshold += rescore::pick(std::slice::from_ref(choice), vec![], MIN).len();
            }
        }
        for (g, features) in &pool {
            let (_, fresh) = expanded
                .iter()
                .find(|(p, _)| p == g)
                .expect("Lost original proposal");
            revised += usize::from(fresh != features);
        }
        let gold: Vec<Group> = serde_json::from_value(label["gold"].clone()).unwrap();
        let old: Vec<Group> = serde_json::from_value(baseline["links"].clone()).unwrap();
        let new: Vec<Group> = serde_json::from_value(trial["links"].clone()).unwrap();
        selected_new += new.iter().filter(|g| !proposed.contains(g)).count();
        for (i, multi) in [false, true].into_iter().enumerate() {
            counts[i].add(&gold, &pool, &old, multi);
            counts[i + 2].add(&gold, &expanded, &new, multi);
        }
    }
    assert!(cues > 0, "No test cues");
    println!(
        "{cues} annotated cues, {affected} expanded, {revised} existing feature vectors changed"
    );
    println!("{over_threshold} novel proposals passed the threshold, {selected_new} shown, {changed} cues with changed links");
    for (name, c) in ["baseline", "baseline multi", "expanded", "expanded multi"]
        .iter()
        .zip(counts)
    {
        c.print(name);
    }
}

fn timed(expand: bool) -> f64 {
    let start = Instant::now();
    let input = paired();
    let rows: Vec<_> = input
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            if expand {
                run(row, true).0
            } else {
                align(row, CUT, MIN, grouping::Mode::Model)
            }
        })
        .collect();
    std::hint::black_box(subs::ass(&rows).unwrap());
    start.elapsed().as_secs_f64()
}

#[test]
#[ignore = "requires two authorized local SRT files and their private numeric reference snapshot"]
fn compare() {
    assert!(
        env::var_os("REPLIQUE_FEATURES").is_none(),
        "Unset REPLIQUE_FEATURES for timing"
    );
    let input = paired();
    let rows = input.as_array().unwrap();
    println!("{} paired movie cues", rows.len());
    evaluate(rows, &serde_json::from_slice(&read("GAPS_CUES")).unwrap());
    let mut samples = [Vec::new(), Vec::new()];
    for i in 0..8 {
        for expand in [i % 2 == 1, i % 2 == 0] {
            let seconds = timed(expand);
            if i > 0 {
                samples[expand as usize].push(seconds);
            }
        }
    }
    for (name, mut times) in ["baseline", "expanded"].iter().zip(samples) {
        times.sort_by(f64::total_cmp);
        println!(
            "{name} median {:.3}s, sorted samples {times:.3?}",
            times[times.len() / 2]
        );
    }
}
