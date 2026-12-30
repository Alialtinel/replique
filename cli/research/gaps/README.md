# Can short gaps improve English–French alignment?

**Keep the 0.80 baseline.** On the historical sample, adding 54 candidates made 20 more reference groups reachable, including 12 multiword groups. The classifier rejected all 54. The experiment leaves production selection, model weights, and defaults unchanged.

## Method

The [test harness](experiment.rs) runs both variants on identical paired cues with the lexical cutoff at 0.070 and classifier threshold at 0.80.

1. Run the existing candidate generator and greedy selector. Treat its selected groups as anchors ordered by English token position.
2. Look between neighboring anchors, including the leading and trailing edges of the cue. Require at least one actual anchor. Consider only contiguous gaps with one to three tokens **on each side**. Skip gaps containing occupied positions or crossed by a reordered link.
3. Propose the two complete spans together, once per gap. For “Everything okay?” and “Tout va bien ?”, fixing “Everything” ↔ “Tout” leaves “okay” ↔ “va bien” as a possibility. Repeated words have distinct token positions. Deduplicate against the original pool and other additions.
4. Insert new groups before computing priors in [the scorer](../../src/rescore.rs). They receive no invented dictionary, idiom or rule evidence. Recompute all 70 features for all candidates in affected cues. Rescore and select again, allowing original links to change. There is one expansion pass.
5. Check every new candidate individually **with its recomputed features held fixed**. This tells us whether the score alone precluded selection before overlap checks or the color limit.

## Retrospective results

One English–French film supplied 480 development cues and 120 historical evaluation cues. Only the latter 120 contribute to this table. One AI assistant supplied the reference annotations. The initial gap exploration already used this sample, and lexical resources may contain dialogue from this film. Treat these numbers as diagnostics. We still need independently reviewed labels and complete unseen films for generalization claims.

A match requires the exact token indices on both sides. A multiword group spans at least two tokens in either language. Candidate recall counts reachable references. Displayed precision counts correct groups among those shown. Displayed recall counts correct groups among **all** references, including those absent from the pool. Counts are pooled across cues.

| Variant | Proposals | Candidate recall | Exact / shown | False positives | Displayed precision | Displayed recall |
|---|---:|---:|---:|---:|---:|---:|
| Baseline | 968 | 418/539 (77.55%) | 343/365 | 22 | 93.97% | 63.64% |
| Expanded | 1,022 | 438/539 (81.26%) | 343/365 | 22 | 93.97% | 63.64% |
| Baseline, multiword | 83 | 59/128 (46.09%) | 50/51 | 1 | 98.04% | 39.06% |
| Expanded, multiword | 123 | 71/128 (55.47%) | 50/51 | 1 | 98.04% | 39.06% |

Expansion affected 43 cues and changed 40 existing feature vectors. None of the 54 additions reached 0.80. Zero annotated cues changed their displayed links. Accepting every addition would introduce 34 incorrect groups for 20 correct ones.

**Next experiment.** The current classifier has little positive evidence for these candidates. Train a separate ranker on expanded development pools with both correct and incorrect gaps, using out-of-fold predictions to generate anchors. Test features such as anchor confidence, number of boundaries and gap lengths. Compare the frozen and retrained rankers on the same expanded pool. Tune only on development films, then check displayed precision, recall and latency on unseen films.

## Local two-track timing

A Windows release build processed 2,095 paired cues. Each run reads both SRTs, parses, synchronizes, pairs, aligns, renders and builds ASS in memory. Timing excludes process startup, cold model loading, output disk writes, downloads, translation and playback. After one warm-up per variant the harness alternates order over seven pairs of runs.

| Variant | Median | Sorted samples in seconds |
|---|---:|---|
| Baseline | 0.235 s | 0.221, 0.225, 0.229, 0.235, 0.236, 0.355, 0.382 |
| Expanded | 0.289 s | 0.263, 0.264, 0.278, 0.289, 0.339, 0.455, 0.463 |

These are warm local measurements on a shared machine. A repeat gave 0.282 s for both medians, with identical match counts. The timing difference is sensitive to machine load.

## Reproduce

Run the synthetic tests from the repository root. They cover phrase boundaries, repeated words, crossings, missing tokens, deduplication, changed competition features, exact-group counting and baseline parity.

```powershell
cargo test --locked --manifest-path cli/Cargo.toml fast::gap_experiment
```

The historical comparison needs authorized local tracks and their private numeric snapshot. Keep the inputs outside Git. Set absolute paths in PowerShell.

```powershell
$env:GAPS_EN = (Resolve-Path .\outputs\film.en.srt).Path
$env:GAPS_FR = (Resolve-Path .\outputs\film.fr.srt).Path
$env:GAPS_CUES = (Resolve-Path .\outputs\cues.json).Path
$env:REPLIQUE_FEATURES = $null
cargo test --release --locked --manifest-path cli/Cargo.toml --bin replique-align fast::gap_experiment::compare -- --exact --ignored --nocapture
```

Use a JSON object keyed by one-based paired cue number. Each evaluated record has `set` equal to `"test"`, `n` containing the English and French token counts, `gold` containing reference groups and `proposals` containing the original ordered candidates. Each group consists of two lists of zero-based token indices, English first. The harness checks the token counts, original candidate list and CLI baseline parity before reporting scores. It prints only aggregate results and writes no subtitle files.
