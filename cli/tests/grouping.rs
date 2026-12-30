use std::{fs, process::Command};

#[test]
fn grouping_is_independent_of_score_and_audited() {
    let dir = std::env::temp_dir().join(format!("replique-grouping-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let paths = [dir.join("en.srt"), dir.join("fr.srt"), dir.join("out.ass")];
    for (path, text) in paths.iter().zip([
        "I don't feel like going out tonight.",
        "Je n’ai pas envie de sortir ce soir.",
    ]) {
        fs::write(path, format!("1\n00:00:01,000 --> 00:00:03,000\n{text}\n")).unwrap();
    }
    let run = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_replique-align"))
            .args(&paths)
            .args(flags)
            .env("REPLIQUE_AUDIT", "1")
            .output()
            .unwrap()
    };
    assert!(!run(&["--grouping", "invalid"]).status.success());
    assert!(!run(&["--grouping", "grammar", "--grouping", "model"])
        .status
        .success());
    assert!(!paths[2].exists());
    for (args, reference) in [
        (
            ["--grouping", "grammar", "--min-score", "0.75"],
            serde_json::json!([
                [[0], [0]],
                [[1, 2], [1, 3]],
                [[3, 4], [2, 4, 5]],
                [[5, 6], [6]],
                [[7], [7, 8]]
            ]),
        ),
        (
            ["--min-score", "0.75", "--grouping", "expressions"],
            serde_json::json!([
                [[0, 1, 2, 3, 4], [0, 1, 2, 3, 4, 5]],
                [[5, 6], [6]],
                [[7], [7, 8]]
            ]),
        ),
    ] {
        assert!(run(&args).status.success());
        let file = paths[2].with_extension("audit.json");
        let audit: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(audit["minScore"], 0.75);
        assert_eq!(
            audit["grouping"],
            if args[0] == "--grouping" {
                args[1]
            } else {
                args[3]
            }
        );
        assert_eq!(audit["output"][0]["links"], reference);
        fs::remove_file(file).unwrap();
        fs::remove_file(&paths[2]).unwrap();
    }
    fs::remove_file(&paths[0]).unwrap();
    fs::remove_file(&paths[1]).unwrap();
    fs::remove_dir(dir).unwrap();
}
