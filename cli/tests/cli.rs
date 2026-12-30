use std::{fs, process::Command};
#[test]
fn paired_subtitles_roundtrip_and_refuse_overwrite() {
    let root = std::env::temp_dir().join(format!(
        "replique-align-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let input = [
        ["I am not ready.", "Je ne suis pas prêt."],
        ["Thank you.", "Merci."],
        ["My grandfather.", "Mon grand-père."],
        ["You saw me.", "Tu m'as vu."],
        ["Bob, Bob!", "Bob, Bob !"],
        ["Red dog.", "XYZ."],
    ];
    let paths = [
        root.join("en.srt"),
        root.join("fr.srt"),
        root.join("out.ass"),
    ];
    for k in 0..2 {
        let text: String = input
            .iter()
            .enumerate()
            .map(|(i, row)| {
                format!(
                    "{}\n00:00:{:02},000 --> 00:00:{:02},500\n{}\n\n",
                    i + 1,
                    i * 2,
                    i * 2 + 1,
                    row[k]
                )
            })
            .collect();
        fs::write(&paths[k], text).unwrap();
    }
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_replique-align"))
            .args(&paths)
            .env("REPLIQUE_AUDIT", "1")
            .output()
            .unwrap()
    };
    assert!(run().status.success());
    let audit: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("out.audit.json")).unwrap()).unwrap();
    let rows = audit["output"].as_array().unwrap();
    assert_eq!(rows.len(), 6);
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(r["start"], i * 2000);
        for k in 0..2 {
            let text: String = r["chunks"][k]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c[0].as_str().unwrap())
                .collect();
            assert_eq!(text, input[i][k]);
        }
    }
    for (i, expect) in [
        serde_json::json!([[2], [1, 3]]),
        serde_json::json!([[0, 1], [0]]),
        serde_json::json!([[1], [1, 2]]),
        serde_json::json!([[1], [2, 3]]),
    ]
    .iter()
    .enumerate()
    {
        assert!(
            rows[i]["links"].as_array().unwrap().contains(expect),
            "{}",
            rows[i]
        );
    }
    assert_eq!(rows[4]["count"], 2);
    assert_eq!(rows[5]["count"], 0);
    let before = fs::read(&paths[2]).unwrap();
    assert!(std::str::from_utf8(&before).unwrap().contains("Title: Réplique\r\n"));
    assert!(!run().status.success());
    assert_eq!(fs::read(&paths[2]).unwrap(), before);
    let scored = root.join("custom.ass");
    let with_score = |score:&str| Command::new(env!("CARGO_BIN_EXE_replique-align"))
        .args([&paths[0], &paths[1], &scored])
        .args(["--min-score", score])
        .env("REPLIQUE_MORE", "1")
        .env("REPLIQUE_AUDIT", "1")
        .output()
        .unwrap();
    for invalid in ["-1", "1.01", "NaN", ""] {
        assert!(!with_score(invalid).status.success());
        assert!(!scored.exists());
    }
    assert!(with_score("0.75").status.success());
    let scored_audit = scored.with_extension("audit.json");
    let audit: serde_json::Value =
        serde_json::from_slice(&fs::read(&scored_audit).unwrap()).unwrap();
    assert_eq!(audit["minScore"], 0.75);
    fs::remove_file(scored_audit).unwrap();
    fs::remove_file(scored).unwrap();
    for p in &paths {
        fs::remove_file(p).unwrap();
    }
    fs::remove_file(root.join("out.audit.json")).unwrap();
    fs::remove_dir(root).unwrap();
}
