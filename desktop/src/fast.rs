use crate::{home, json, subs::paint, Result, V};
use std::{collections::HashMap, sync::OnceLock};
type Lex = HashMap<String, Vec<String>>;
static LEX: OnceLock<Lex> = OnceLock::new();
const EXTRA: &str = "i je
you tu
you vous
we nous
he il
she elle
they ils
they elles
my mon
my ma
my mes
your ton
your ta
your tes
your votre
your vos
and et
or ou
yes oui
no non
with avec
without sans
for pour
where où
who qui
when quand
why pourquoi
how comment
here ici
there là
thank merci
thanks merci
hello bonjour
hello salut
sorry désolé
sorry désolée
goodbye adieu
am suis
are êtes
are es
is est
was était
have ai
has a
know sais
know savez
want veux
want voulez
love aime
like aime
see vois
go aller
come viens
ready prêt
ready prête
bus bus
outside dehors
never jamais
always toujours
now maintenant
understand comprends
understand comprenez
good bon
good bonne
the le
the la
the les
a un
a une
an un
an une";
pub fn dictionary() -> &'static Lex {
    LEX.get_or_init(|| {
        let mut map = Lex::new();
        let t = std::fs::read_to_string(home().join("dictionaries/mutual.tsv")).unwrap_or_default();
        for line in EXTRA.lines().chain(t.lines()) {
            if let Some((a, b)) = line.split_once([' ', '\t']) {
                let values = map.entry(a.to_owned()).or_default();
                if !values.iter().any(|s| s == b) {
                    values.push(b.to_owned())
                }
            }
        }
        map
    })
}
fn words(s: &str) -> Vec<(&str, String)> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| (s, s.to_lowercase()))
        .collect()
}
fn exact<'a>(s: &'a str, t: &str) -> Option<&'a str> {
    let start = s.to_lowercase().find(t)?;
    let part = s.get(start..start + t.len())?;
    (part.to_lowercase() == t).then_some(part)
}
const PHRASES: &[(&str, &str)] = &[
    ("it's raining cats and dogs", "il pleut des cordes"),
    ("it’s raining cats and dogs", "il pleut des cordes"),
    ("let's wait for", "attendons"),
    ("let’s wait for", "attendons"),
    ("thank you", "merci"),
    ("you're welcome", "de rien"),
    ("you’re welcome", "de rien"),
    ("of course", "bien sûr"),
    ("good morning", "bonjour"),
    ("good night", "bonne nuit"),
    ("see you soon", "à bientôt"),
    ("see you tomorrow", "à demain"),
    ("good luck", "bonne chance"),
    ("right now", "tout de suite"),
    ("a little", "un peu"),
    ("all right", "d'accord"),
    ("all right", "d’accord"),
    ("how are you", "comment ça va"),
    ("what time", "quelle heure"),
    ("please", "s'il vous plaît"),
    ("please", "s’il vous plaît"),
    ("i'm", "je suis"),
    ("i’m", "je suis"),
    ("let's go", "allons-y"),
    ("let’s go", "allons-y"),
    ("i love you", "je t'aime"),
    ("i love you", "je t’aime"),
    ("don't", "ne|pas"),
    ("don’t", "ne|pas"),
    ("not", "ne|pas"),
    ("never", "ne|jamais"),
];
fn fragments<'a>(s: &'a str, t: &str) -> Option<Vec<&'a str>> {
    t.split('|').map(|p| exact(s, p)).collect()
}
fn align(row: &V) -> Result<V> {
    let en = row["en"].as_str().ok_or("Missing English")?;
    let Some(fr) = row["fr"].as_str() else {
        return Ok(
            json!({"start":row["start"],"end":row["end"],"chunks":[[[en,""]],[]],"count":0,"flagged":true,"missing":true}),
        );
    };
    let mut groups = vec![];
    for &(x, y) in PHRASES {
        if let (Some(a), Some(b)) = (fragments(en, x), fragments(fr, y)) {
            groups.push(json!({"en":a,"fr":b,"confidence":1}))
        }
    }
    let a = words(en);
    let b = words(fr);
    let mut edges = vec![];
    for (i, (_, x)) in a.iter().enumerate() {
        if let Some(options) = dictionary().get(x) {
            for (j, (_, y)) in b.iter().enumerate() {
                if options.contains(y) {
                    edges.push((i, j))
                }
            }
        }
    }
    // Accept only unambiguous links in both directions within this cue.
    edges.sort_by_key(|&(i, _)| std::cmp::Reverse(a[i].1.len()));
    for &(i, j) in &edges {
        if edges.iter().filter(|&&(l, r)| l == i || r == j).count() != 1 {
            continue;
        }
        groups.push(json!({"en":[a[i].0],"fr":[b[j].0],"confidence":1}))
    }
    let mut out = paint(row, &json!({"groups":groups}))?;
    if out["count"] == 0 {
        out["flagged"] = json!(true)
    }
    Ok(out)
}
pub fn batch(v: &V) -> Result<V> {
    let rows = v["rows"].as_array().ok_or("Missing cues")?;
    Ok(V::Array(
        rows.iter().map(align).collect::<Result<Vec<_>>>()?,
    ))
}
#[test]
fn bilingual_fast() {
    let row = json!({"en":"I am not ready.","fr":"Je ne suis pas prêt."});
    let p = align(&row).unwrap();
    assert_eq!(p["count"], 4);
    assert_eq!(p["chunks"][1][2][1], p["chunks"][1][6][1]);
    assert_eq!(
        align(&json!({"en":"you","fr":"tu vous"})).unwrap()["count"],
        0
    );
    assert_eq!(align(&json!({"en":"One"})).unwrap()["missing"], true);
}
