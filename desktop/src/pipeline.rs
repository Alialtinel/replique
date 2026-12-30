use crate::{
    json,
    provider::chat,
    subs::{paint, Result},
    V,
};

fn fields(properties: V) -> V {
    let required = properties.as_object().unwrap().keys().collect::<Vec<_>>();
    json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
}
fn line(row: &V, k: &str) -> Result<String> {
    row[k]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() < 10000)
        .map(String::from)
        .ok_or_else(|| format!("Missing {k} dialogue"))
}
fn accept_translation(row: &V, reply: &V) -> Result<V> {
    let mut out = row.clone();
    let (src, dst) = if row["fr"].is_null() {
        ("en", "fr")
    } else if row["en"].is_null() {
        ("fr", "en")
    } else {
        return Ok(out);
    };
    let src = line(row, src)?;
    let t = line(reply, "translation")?;
    if t.len() > src.len() * 6 + 100 || t.contains(['\n', '\r', '{', '}']) || t.contains("-->") {
        return Err("Invalid translation format. Retry the cue.".into());
    }
    out[dst] = json!(t);
    Ok(out)
}
const ALIGN: &str = r#"Create a list of separate bilingual vocabulary cards from the fixed English and French lines. Each card maps ONE word or meaningful phrase to its counterpart. Do not output a single whole sentence as one pair. Prefer individual words unless they form an idiom or a grammar unit. Copy spelling, accents and capitalization exactly. No punctuation at the end. Use | to link separated parts of the same meaning. Skip uncertain matches. No overlaps. Examples:
{"en":"You never read my books.","fr":"Tu ne lis jamais mes livres."}
{"groups":[{"en":"You","fr":"Tu"},{"en":"never","fr":"ne|jamais"},{"en":"read","fr":"lis"},{"en":"my books","fr":"mes livres"}]}
{"en":"Break a leg tonight!","fr":"Bonne chance ce soir !"}
{"groups":[{"en":"Break a leg","fr":"Bonne chance"},{"en":"tonight","fr":"ce soir"}]}"#;
fn validated(row: &V, groups: &V, answer: &V) -> Result<V> {
    let candidates = groups.as_array().ok_or("Invalid alignment")?;
    let votes = answer["accepted"]
        .as_array()
        .ok_or("Missing alignment decisions")?;
    let mut approved = vec![];
    if candidates.len() == votes.len() {
        for (g, vote) in candidates.iter().zip(votes) {
            if vote != true
                || ["en", "fr"].iter().all(|k| {
                    let words = |s: &str| {
                        s.trim_matches(|c: char| !c.is_alphanumeric())
                            .to_lowercase()
                    };
                    let text = row[*k].as_str().unwrap_or("");
                    text.split_whitespace().count() > 2
                        && words(text) == words(g[*k].as_str().unwrap_or(""))
                })
            {
                continue;
            }
            let mut group = json!({"confidence":1});
            for k in ["en", "fr"] {
                let parts = g[k].as_str().unwrap_or("").split('|').collect::<Vec<_>>();
                group[k] = json!(parts);
            }
            approved.push(group);
        }
    }
    paint(row, &json!({"groups":approved}))
}

pub fn execute(stage: &str, v: &V) -> Result<V> {
    let row = &v["row"];
    let pair = json!({"en":row["en"],"fr":row["fr"]});
    let input = json!({"previous":v["before"],"next":v["after"],"current":pair});
    if stage == "translate" {
        if !row["en"].is_null() && !row["fr"].is_null() {
            return Ok(row.clone());
        }
        let target = if row["fr"].is_null() {
            "idiomatic conversational French as spoken in France"
        } else {
            "idiomatic spoken English"
        };
        let prompt=format!("Translate only the current line into {target}. Read previous and next for context. Preserve tone, names and idioms. Use natural dialogue and correct agreement. Return one single-line string in the JSON field translation.");
        let reply = chat(
            v,
            &prompt,
            input,
            fields(json!({"translation":{"type":"string"}})),
        )?;
        return accept_translation(row, &reply);
    }
    line(row, "en")?;
    line(row, "fr")?;
    match stage {
        "check" => {
            let verdict = chat(
                v,
                r#"As an independent bilingual editor, check only the current pair. Is the French grammatical, natural, and equivalent to the English in context? Accept equivalent idioms even when their literal words differ. Reject wrong gender, conjugation, changed negation, invented words, lost meaning or mismatched dialogue. Return {"valid":true} or {"valid":false}. Never rewrite either line."#,
                input,
                fields(json!({"valid":{"type":"boolean"}})),
            )?;
            Ok(json!(verdict["valid"] == true))
        }
        "align" => {
            let unit = fields(json!({"en":{"type":"string"},"fr":{"type":"string"}}));
            let result = chat(
                v,
                ALIGN,
                pair,
                fields(json!({"groups":{"type":"array","items":unit,"maxItems":6}})),
            )?;
            let groups = result["groups"]
                .as_array()
                .ok_or("Missing alignment groups")?;
            Ok(json!(groups.iter().take(6).collect::<Vec<_>>()))
        }
        "verify" => {
            let n = v["groups"].as_array().ok_or("Missing candidates")?.len();
            if n == 0 {
                return paint(row, &V::Null);
            }
            let mut groups = v["groups"].clone();
            for group in groups.as_array_mut().unwrap().iter_mut() {
                *group = json!({"en":group["en"],"fr":group["fr"]})
            }
            let audit = chat(
                v,
                r#"Independently assess each proposed bilingual link against the dialogue. Return {"accepted":[true,false]} with exactly one boolean per link in order. Accept only highly certain semantic equivalents in this context. | denotes separated parts of one unit. Reject partial idioms, misleading literal matches, incomplete units and guesses. Do not propose or rewrite text."#,
                json!({"dialogue":pair,"links":groups}),
                fields(
                    json!({"accepted":{"type":"array","minItems":n,"maxItems":n,"items":{"type":"boolean"}}}),
                ),
            )?;
            validated(row, &groups, &audit)
        }
        _ => Err("Unknown stage".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_is_immutable() {
        let row = json!({"id":8,"en":"Wait","fr":"Attends","start":123});
        assert_eq!(execute("translate", &json!({"row":row})).unwrap(), row);
        let mut missing = row.clone();
        missing["fr"] = V::Null;
        assert_eq!(
            accept_translation(
                &missing,
                &json!({"translation":"Attends","en":"bad","start":9,"groups":[1]})
            )
            .unwrap(),
            row
        );
        assert!(accept_translation(&missing, &json!({"translation":" "})).is_err());
    }
    #[test]
    fn verification_has_veto() {
        let row = json!({"en":"I am not ready.","fr":"Je ne suis pas prêt."});
        let g =
            json!([{"en":"not","fr":"ne|pas"},{"en":"ready","fr":"Je"},{"en":"ghost","fr":"prêt"}]);
        let p = validated(&row, &g, &json!({"accepted":[true,false,true]})).unwrap();
        assert_eq!(p["count"], 1);
        assert_eq!(
            validated(&row, &g, &json!({"accepted":[true]})).unwrap()["count"],
            0
        );
    }
}
