//! Optional local readings. Keep this file identical in the standalone CLI and desktop builds.
use super::{Group, Line};
use crate::{json, subs::COLORS, V};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Model,
    Grammar,
    Expressions,
}

impl Mode {
    pub fn parse(name: &str) -> crate::Result<Self> {
        match name {
            "model" => Ok(Self::Model),
            "grammar" => Ok(Self::Grammar),
            "expressions" => Ok(Self::Expressions),
            _ => Err("Grouping must be model, grammar or expressions.".into()),
        }
    }
}

// One label per alphanumeric token, in each language's own order. Repeated labels
// can be disjoint, e.g. French n … pas. The natural reading joins the whole pair.
type Reading = (&'static str, &'static str, &'static [u8], &'static [u8]);
const READINGS: &[Reading] = &[
    (
        "i don't feel like",
        "je n'ai pas envie de",
        &[0, 1, 1, 2, 2],
        &[0, 1, 2, 1, 2, 2],
    ),
    (
        "i do not feel like",
        "je n'ai pas envie de",
        &[0, 1, 1, 2, 2],
        &[0, 1, 2, 1, 2, 2],
    ),
    (
        "you don't feel like",
        "tu n'as pas envie de",
        &[0, 1, 1, 2, 2],
        &[0, 1, 2, 1, 2, 2],
    ),
    (
        "you don't feel like",
        "vous n'avez pas envie de",
        &[0, 1, 1, 2, 2],
        &[0, 1, 2, 1, 2, 2],
    ),
    (
        "i don't know",
        "je ne sais pas",
        &[0, 1, 1, 2],
        &[0, 1, 2, 1],
    ),
    (
        "i don't understand",
        "je ne comprends pas",
        &[0, 1, 1, 2],
        &[0, 1, 2, 1],
    ),
    ("i miss you", "tu me manques", &[0, 1, 2], &[2, 0, 1]),
    ("i miss you", "vous me manquez", &[0, 1, 2], &[2, 0, 1]),
];

// Verify the separators too. Token-only matching could cross a sentence break,
// or interpret “don. T” as “don't”. Ambiguous occurrences get no new link.
fn unique(line: &Line, text: &str, phrase: &str) -> Option<Vec<usize>> {
    let words: Vec<_> = phrase.split([' ', '\'']).collect();
    let mut hits = line
        .words
        .windows(words.len())
        .enumerate()
        .filter_map(|(i, window)| {
            if window != words {
                return None;
            }
            let end = i + words.len();
            let raw = &text[line.bounds[i].0..line.bounds[end - 1].1];
            raw.to_lowercase()
                .replace(['’', '‘'], "'")
                .split_whitespace()
                .eq(phrase.split_whitespace())
                .then_some(i..end)
        });
    let hit = hits.next()?;
    hits.next().is_none().then(|| hit.collect())
}

fn reading(mode: Mode, lines: &[Line; 2], text: [&str; 2]) -> Vec<Group> {
    let pair = |en, fr| {
        Some([
            unique(&lines[0], text[0], en)?,
            unique(&lines[1], text[1], fr)?,
        ])
    };
    let mut found = READINGS
        .iter()
        .filter_map(|&(en, fr, a, b)| Some((en, pair(en, fr)?, [a, b])));
    let Some((en, phrase, labels)) = found.next() else {
        return vec![];
    };
    if found.next().is_some() {
        return vec![];
    }

    let mut groups = Vec::new();
    if en.ends_with("feel like") {
        // Only the directly attached infinitive, never an arbitrary gap.
        for (en, fr) in [
            ("going out", "sortir"),
            ("leaving", "partir"),
            ("talking", "parler"),
        ] {
            if let Some(verb) = pair(en, fr) {
                if (0..2).all(|k| {
                    let last = *phrase[k].last().unwrap();
                    let next = verb[k][0];
                    next == last + 1
                        && text[k][lines[k].bounds[last].1..lines[k].bounds[next].0]
                            .trim()
                            .is_empty()
                }) {
                    groups.push(verb);
                    break;
                }
            }
        }
        if let Some(time) = pair("tonight", "ce soir") {
            groups.push(time);
        }
    }
    if mode == Mode::Expressions {
        groups.push(phrase);
    } else {
        for label in 0..=2 {
            groups.push([0, 1].map(|k| {
                phrase[k]
                    .iter()
                    .zip(labels[k])
                    .filter_map(|(&i, &role)| (role == label).then_some(i))
                    .collect()
            }));
        }
    }
    groups
}

pub(super) fn render(
    mode: Mode,
    lines: &[Line; 2],
    text: [&str; 2],
    mut groups: Vec<Group>,
) -> (Vec<Group>, [Vec<V>; 2]) {
    let mut joined = vec![];
    if mode != Mode::Model
        && lines
            .iter()
            .all(|l| !l.words.is_empty() && l.words.len() <= 180)
    {
        let exact = reading(mode, lines, text);
        if !exact.is_empty() {
            // Prefer a complete reading. Do not truncate either it or unrelated
            // model links just to fit the palette.
            let others = groups
                .iter()
                .filter(|g| {
                    !exact
                        .iter()
                        .any(|e| (0..2).any(|k| g[k].iter().any(|i| e[k].contains(i))))
                })
                .cloned()
                .collect::<Vec<_>>();
            if exact.len() + others.len() <= COLORS.len() {
                groups = others;
                groups.extend(exact.iter().cloned());
                groups.sort_by_key(|g| g[0][0]);
                joined = exact;
            }
        }
    }

    // One chunk per contiguous phrase makes the same spans available to
    // preview, the review fields and ASS. Keep the model's original chunks by default.
    let chunks = [0, 1].map(|k| {
        let bounds = &lines[k].bounds;
        let mut out = vec![];
        let (mut pos, mut i) = (0, 0);
        while i < bounds.len() {
            let (a, mut b) = bounds[i];
            if let Some(c) = groups.iter().position(|p| p[k].contains(&i)) {
                if pos < a {
                    out.push(json!([&text[k][pos..a], ""]));
                }
                while groups[c][k].contains(&(i + 1)) && joined.contains(&groups[c]) {
                    i += 1;
                    b = bounds[i].1;
                }
                out.push(json!([&text[k][a..b], COLORS[c]]));
                pos = b;
            }
            i += 1;
        }
        if pos < text[k].len() {
            out.push(json!([&text[k][pos..], ""]));
        }
        out
    });
    (groups, chunks)
}

#[cfg(test)]
mod tests {
    use super::super::split;
    use super::*;

    #[test]
    fn every_reading_has_complete_bilingual_labels() {
        for &(en, fr, a, b) in READINGS {
            for (phrase, labels) in [(en, a), (fr, b)] {
                assert_eq!(split(phrase).words.len(), labels.len(), "{phrase}");
                assert!(labels.iter().all(|role| *role <= 2));
                assert!((0..=2).all(|role| labels.contains(&role)));
            }
        }
    }

    #[test]
    fn nonliteral_order_and_moved_time_survive() {
        let text = ["I miss you!", "Tu me manques !"];
        let (groups, _) = render(Mode::Grammar, &text.map(split), text, vec![]);
        assert_eq!(json!(groups), json!([[[0], [1]], [[1], [2]], [[2], [0]]]));

        let text = [
            "You don't feel like talking tonight.",
            "Ce soir, tu n’as pas envie de parler.",
        ];
        let (groups, _) = render(Mode::Expressions, &text.map(split), text, vec![]);
        assert_eq!(
            json!(groups),
            json!([
                [[0, 1, 2, 3, 4], [2, 3, 4, 5, 6, 7]],
                [[5], [8]],
                [[6], [0, 1]]
            ])
        );
    }

    #[test]
    fn no_new_match_for_repetition_mismatch_or_interrupted_phrase() {
        for text in [
            ["I don't know. I don't know.", "Je ne sais pas."],
            ["I miss you.", "Tu me manques. Vous me manquez."],
            ["I don. T know.", "Je ne sais pas."],
            ["I don’t know.", "Je ne sais plus."],
            ["I don’t know.", ""],
        ] {
            for mode in [Mode::Grammar, Mode::Expressions] {
                let (groups, chunks) = render(mode, &text.map(split), text, vec![]);
                assert!(groups.is_empty());
                assert!(chunks.iter().flatten().all(|c| c[1] == ""));
            }
        }
    }

    #[test]
    fn replace_overlaps_keep_other_matches_and_respect_palette_limit() {
        let text = [
            "I miss you a b c d e f g h",
            "Tu me manques a b c d e f g h",
        ];
        let lines = text.map(split);
        let base = vec![[vec![0, 1], vec![0]], [vec![3], vec![3]]];
        let (groups, _) = render(Mode::Expressions, &lines, text, base);
        assert_eq!(json!(groups), json!([[[0, 1, 2], [0, 1, 2]], [[3], [3]]]));
        let many: Vec<_> = (3..11).map(|i| [vec![i], vec![i]]).collect();
        assert_eq!(render(Mode::Grammar, &lines, text, many.clone()).0, many);
    }
}
