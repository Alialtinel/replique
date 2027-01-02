//! ASS presentation only. The UI sends visible lines in bottom/top order.
use crate::{subs, Result, V};

fn number(v: &V, min: u64, max: u64) -> Result<u64> {
    v.as_u64()
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| "Invalid subtitle appearance.".into())
}

// Only accept six hex digits with contrast >= 4.5:1 against the #090c10 outline.
// The two neutral colors are reserved for unlinked text.
pub fn highlight(color: &str) -> bool {
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return false;
    }
    if color.eq_ignore_ascii_case("#FFFFFF") || color.eq_ignore_ascii_case("#CBD0D6") {
        return false;
    }
    fn linear(channel: u8) -> f64 {
        let x = channel as f64 / 255.;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    }
    let luminance = |r, g, b| 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
    let channel = |i: usize| u8::from_str_radix(&color[i..i + 2], 16).unwrap();
    (luminance(channel(1), channel(3), channel(5)) + 0.05) / (luminance(9, 12, 16) + 0.05) >= 4.5
}

fn bgr(c: &str) -> String {
    format!("{}{}{}", &c[5..7], &c[3..5], &c[1..3])
}

pub fn ass(rows: &[V], style: &V) -> Result<String> {
    let sides = number(&style["sides"], 12, 320)?;
    let margin = number(&style["margin"], 12, 360)?;
    let border = number(&style["outline"], 2, 8)?;
    let anchor = if style["position"] == "top" { 8 } else { 2 };
    let mode = if style["box"] == true { 3 } else { 1 };
    let mut out = subs::ass_header(&format!(
        "Style: Pair,Arial,57,&H00FFFFFF,&H00FFFFFF,&H00100C09,&H80000000,-1,0,0,0,100,100,0,0,{mode},{border},1,{anchor},{sides},{sides},{margin},1"
    ));
    for row in rows {
        let a = row["start"].as_u64().ok_or("Missing start")?;
        let b = row["end"].as_u64().ok_or("Missing end")?.max(a + 10);
        out += &format!(
            "Dialogue: 0,{},{},Pair,,0,0,0,,",
            subs::stamp(a),
            subs::stamp(b)
        );
        let mut visible = false;
        for k in [1, 0] {
            let line = &style["lines"][k];
            let chunks = row["chunks"][k].as_array().ok_or("Invalid chunks")?;
            if chunks.is_empty() {
                continue;
            }
            if visible {
                out += r"\N";
            }
            visible = true;
            let size = number(&line["size"], 24, 96)?;
            let bold = u8::from(line["bold"] == true);
            let base = if line["color"] == "#CBD0D6" {
                "D6D0CB"
            } else {
                "FFFFFF"
            };
            out += &format!("{{\\fs{size}\\b{bold}\\1c&H{base}&}}");
            for p in chunks {
                let c = p[1].as_str().unwrap_or("");
                let colored = highlight(c);
                if colored {
                    out += &format!("{{\\1c&H{}&}}", bgr(c));
                }
                out += &subs::ass_text(p)?;
                if colored {
                    out += &format!("{{\\1c&H{base}&}}");
                }
            }
        }
        if !visible {
            return Err("Missing cue text.".into());
        }
        out.push('\n');
    }
    Ok(out.replace('\n', "\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{json, output::Format};

    #[test]
    fn contrast_and_markup() {
        for c in subs::COLORS {
            assert!(highlight(c));
        }
        for c in ["#000001", "#CBD0D6", "#FFFFFF", "#CCCC\"<", "éééé", "blue"] {
            assert!(!highlight(c));
        }
        let rows = [json!({"start":1020,"end":3230,"chunks":[
            [["Je ",""],["ne","#64FAFF"],[" sais ",""],["pas","#64FAFF"]],
            [["I ",""],["don't","#64FAFF"],[" know {\\pos}",""]]
        ]})];
        let mut style = json!({"outline":4,"box":true,"position":"top","margin":45,"sides":72,
            "lines":[{"size":55,"bold":false,"color":"#CBD0D6"},{"size":60,"bold":true}]});
        let s = Format::Ass.render_styled(&rows, &style).unwrap();
        assert!(s.contains(",3,4,1,8,72,72,45,1"));
        assert!(s.contains(r"0:00:01.02,0:00:03.23,Pair,,0,0,0,,{\fs60\b1"));
        assert!(s.contains(r"\N{\fs55\b0\1c&HD6D0CB&}"));
        assert_eq!(s.matches("FFFA64").count(), 3);
        assert!(s.contains("｛＼pos｝"));
        assert!(Format::ColorSrt
            .render_styled(&rows, &style)
            .unwrap()
            .contains("#64FAFF"));
        for format in [Format::WebVtt, Format::Srt] {
            let plain = format.render_styled(&rows, &style).unwrap();
            assert!(!plain.contains("#64FAFF"));
            assert!(plain
                .replace('\r', "")
                .contains("I don't know {\\pos}\nJe ne sais pas"));
        }
        style["margin"] = json!("5,override");
        assert!(Format::Ass.render_styled(&rows, &style).is_err());
    }
}
