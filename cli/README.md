# Réplique Align

Local English–French alignment prototype for Windows x64. This is the standalone Rust build used for the expanded coverage report. It can run without Python, a GPU, an API key, or a connection. It leaves both subtitle files and the video untouched. The model is embedded in the executable.

## Run

From the CLI directory in PowerShell, use the built executable with the included examples. The installed Windows copy is also available beside Replique.exe in Local Apps.

    .\target\release\replique-align.exe .\examples\English.srt .\examples\French.srt .\preview.ass

Replace the example paths with an English SRT, a corresponding French SRT, and a new ASS filename in that order. Existing files are protected against overwriting. In VLC, choose Subtitle → Add Subtitle File and select the ASS. The executable is an unsigned local build.

The two inputs should cover the same program and release. The tool checks subtitle timing, estimates offset and speed differences, and looks for supporting vocabulary and names. It can reject a poor match. It cannot verify every line semantically. English timestamps are retained to ASS centisecond precision. A cue without French text is exported in English only. Translation, subtitle retrieval and video decoding are outside this tool.

## Minimum match score

The CLI uses the same local alignment model as the desktop app. Its minimum match score defaults to 0.80 (Stricter). Use 0.70 (Broader) for more matches or set a custom score between 0 and 1. Lowering the score can introduce more mistakes.

    .\target\release\replique-align.exe .\examples\English.srt .\examples\French.srt .\custom.ass --min-score 0.75

The presence of REPLIQUE_MORE selects 0.70 when --min-score is omitted. The model ranks candidates using src/rescore.rs, ranks.tsv, alternatives.txt, more.txt and ranker.json. See ATTRIBUTION.md for model provenance, licensing and retraining.

## Learning preference

Use `--grouping grammar` for grammatical detail or `--grouping expressions` for natural expressions. Omitting the flag or choosing `--grouping model` keeps the original model behavior. You can set the minimum score separately.

    .\target\release\replique-align.exe .\examples\English.srt .\examples\French.srt .\reading.ass --grouping grammar --min-score 0.75

The two optional modes use the same small set of paired constructions as the desktop app. For example, “I don’t know” and “Je ne sais pas” get three links in grammatical detail, including “don’t” paired with “ne … pas”, or one complete link in natural expressions. Exact paired rules take precedence over overlapping model links. The score continues to filter other matches. Unsupported lines keep the model result. Audit JSON records the grouping choice alongside the minimum score. Candidate features, if enabled, describe the model before these rules run.

## Build from source

Use a recent stable Rust toolchain with Cargo. Build and test with the checked-in lockfile.

    cargo test --release --locked
    cargo build --release --locked

The source includes Réplique's SRT parser, track synchronization and ASS renderer. The matching code lives in src/fast.rs. The executable embeds lex.tsv, words.txt and expressions.txt. The author-supplied rules prioritize expressions, grammatical patterns including split negation, identical tokens, and close or supported lexical links. The aligner resolves conflicts before applying up to nine colors by token index. It can miss idioms, pick the wrong occurrence of a repeated phrase, and split a useful expression. Very long cues over 180 word tokens on either side are left uncolored. No score guarantees semantic correctness.

For an audit of a new run, set the REPLIQUE_AUDIT environment variable to 1. The diagnostic file with extension .audit.json contains both tracks in plaintext. Avoid sharing private dialogue. Audit output is optional and significantly slower. The normal path writes only ASS.

## Model and license

Code and authored rules are released under the included MIT license. The statistical table is derived from the ManyThings.org French–English export dated 2026-02-13 by Tatoeba contributors. See ATTRIBUTION.md. The table uses no Réplique MUSE files. To reproduce training, download the archive described in ATTRIBUTION.md and use Python 3 with NumPy installed.

    python train.py fra-eng.zip lex.tsv

Rebuild the Rust tool to embed the new weights. Exact output can change with newer data. The runtime uses no training code or original training sentences.
