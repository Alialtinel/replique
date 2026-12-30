# Film-level alignment benchmark

Only invented examples are included. The two example reviewers and predictions are simulated.
No real films have been reserved here, no bilingual review has been completed and no film
accuracy or runtime is claimed. The previous 120 pairs from one film and one annotator
belong to development, including every other cut of that film.

## Try it

Run from the repository root with Python 3.10+ and the standard library.

```powershell
$b = "research/benchmark"
python "$b/benchmark.py" "$b/example"                       # pre-adjudication agreement
python "$b/benchmark.py" "$b/example" "$b/example/dev/run.json"
python -m unittest discover -s $b -v
# Optional end-to-end check after a release build
$env:BENCH_CLI = "cli/target/release/replique-align.exe"
python -m unittest discover -s $b -v
```

The example has two sampled development cues and an untouched placeholder test title.
The simulated grammar reviewers share 6 of 7 primary groups each. Pooled grammar scoring
has 4 exact hits, 5 displayed groups, 7 gold targets and 6 proposed targets. In the repeated
word case the wrong occurrence gets no credit. See [the adjudication](example/dev/gold.json).

## Reserve whole films

1. Keep the entire private folder outside Git, including raw tracks, labels, outputs and
   logs. Use [the manifest](example/manifest.json) as a template. Choose films across genres,
   translators and release sources. Record the canonical title and a stable film ID, genre,
   unique release ID, edition including cut and subtitle source/version, translator credit
   where available (null if unknown), and split. Use a year to disambiguate remakes.
   Reconcile aliases manually. Assign every cut, language edition and retranslation of a
   title to the same film ID and split. The checker rejects a reused ID across splits,
   conflicting normalized titles and repeated releases. It cannot infer alternate titles.
2. Before model selection, a custodian reserves entire unseen titles for `test`. Keep test
   dialogue, labels and results away from developers until the final comparison. Use `dev`
   for all tuning. Freeze the planned builds, thresholds and comparison before opening test.
   A test film used for tuning becomes development evidence in future rounds.
3. Preselect a random sample of paired-row IDs per release without looking at system output.
   Record the seed and sample sizes privately. For example, draw 100 distinct IDs across
   each film and randomly select 25 of those for independent double review. Use all rows
   for shorter tracks if needed. Store actual IDs in `sample` and nonempty `overlap`.
   IDs start at 1 in the CLI's parsed English cue order, regardless of SRT numbering.
   Keep missing translations and abstentions. Review pairing problems separately and
   disclose failed releases. Never silently trim the sample to successful outputs.
4. Save the frozen manifest digest in a dated, independent private record with the EN/FR
   file hashes, machine and settings. Keep the original value across runs. Replacing it
   defeats the check. Store tracks under `dev/` or `test/` as `<release>.en.srt` and
   `<release>.fr.srt`. Run the following in a private environment.

```powershell
$p = "D:/private/benchmark"
$frozen = python "$b/benchmark.py" $p --freeze
$exe = "cli/target/release/replique-align.exe"
python "$b/run.py" $p $frozen $exe "$p/baseline.json" --blind "$p/blank.json" --score 0.80
# After independent review
python "$b/benchmark.py" $p
# After adjudication
python "$b/benchmark.py" $p "$p/baseline.json" > "$p/report.json"
```

Use new output filenames. The default CLI mode is `model`. Builds supporting
`--grouping` also accept runner options `--mode grammar` or `--mode expressions`.
Append `--split test` to the runner and both review commands for the final comparison.
Keep sampled text identical across builds. A changed pairing needs separate evaluation.

## Blind annotation

Give two bilingual reviewers only the sampled blank rows and this guide. A labels every
sampled case and B independently labels the specified overlap, without seeing each other's
work, matches, scores or model suggestions. Save [first.json](example/dev/first.json) and
[second.json](example/dev/second.json) in the split folder with distinct pseudonymous IDs.
The tool checks IDs and coverage. A coordinator verifies independence and fluency.

Each case keeps its release, cue and literal English and French strings. Annotate **both**
readings separately. Use zero-based indices of maximal alphanumeric runs in each string,
as in `fast.rs::split`. Punctuation, apostrophes, hyphens and whitespace separate tokens.
Use the indexed blank text and preserve accents. Check unusual Unicode or combining marks
against Rust before annotation, since Python and Rust Unicode classifications can differ.

| EN | 0 I | 1 don | 2 t | 3 feel | 4 like | 5 going | 6 out | 7 tonight | |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| FR | 0 Je | 1 n | 2 ai | 3 pas | 4 envie | 5 de | 6 sortir | 7 ce | 8 soir |

For “I don't feel like going out tonight” and “Je n'ai pas envie de sortir ce soir” use
the following complete groups. Each pair lists English positions followed by French positions.

| Reading | Groups |
| --- | --- |
| Grammatical detail | `[0] ↔ [0]`, `[1,2] ↔ [1,3]`, `[3,4] ↔ [2,4,5]`, `[5,6] ↔ [6]`, `[7] ↔ [7,8]` |
| Natural expressions | `[0,1,2,3,4] ↔ [0,1,2,3,4,5]`, `[5,6] ↔ [6]`, `[7] ↔ [7,8]` |

- Detail isolates meaningful grammatical contrasts. Both pieces of *don't* express
  negation with *n' … pas*. Skip *ai* in that group. It belongs to *avoir envie de*.
  Natural expressions keep the whole speaker's negated preference together. Keep the
  activity and time separate. Avoid arbitrary sentence-sized links.
- A group has form `[kind, primaryPair, optionalPair, ...]`. Choose one kind per target.
  Use `grammar` for function words, inflectional constructions and negation,
  `idiom` for conventional expressions whose meaning depends on the construction,
  and `vocabulary` for remaining content correspondences. Mark an idiomatic unit as a
  whole even in detail if decomposition would teach a false equivalence.
- List sorted positions on both sides, including gaps for discontinuities. Never reuse
  a position across groups. Repetitions are distinct occurrences. For “Oh, wait, wait!”
  and “Attends, attends !” pair EN 1 to FR 0 and EN 2 to FR 1. Put the omitted *Oh* in
  `"omit": [[0], []]`. Account for all positions with primary groups or explicit omissions.
  With no translation leave all English tokens omitted. Never invent a null-word link.
- Before seeing predictions, record equivalent boundaries as optional pairs on **one**
  target. For example, the shorter *ai … envie* may omit *de*. Alternatives must preserve
  multiword status and cannot compete with another target. A different segmentation into
  multiple targets belongs in the other reading or requires adjudication.
- Compute agreement before discussion. Per reading report the overlap size and exact
  primary-group F1, twice the shared count divided by both reviewers' total count.
  Category and alternative differences also trigger disputes. Preserve both originals.
  A bilingual adjudicator resolves each dispute, records a `decision` explaining the choice,
  and signs off the complete `gold.json` before unblinding. The scorer requires a reason
  for disputes and any change to A. Keep unresolved cases pending.

## Interpret results

Per film and pooled across the split, each target contributes at most one exact hit when
both position lists match a primary or accepted alternative. Additional displays cost
precision. Omissions contribute no targets. Precision is hits/displayed, recall hits/gold
and F1 twice the hits divided by displayed plus gold. Undefined ratios are null. Pool
counts before calculating rates. Never pool the two readings or average percentages.

Proposal recall is the share of gold targets present in the ranker's preselection
`choices`. Display scoring uses final `links`. Fallback and post-ranking rules can add
links absent from proposals. Multiword means multiple token positions on either side.
Because the CLI emits no category, each semantic slice measures precision over displays
touching its annotated positions on either side and recall over its own targets.
A wrong span can touch two categories. A link entirely on omitted words still costs
overall precision. Slices overlap and cannot be summed.

Compare identical input hashes, sample, gold, mode and settings except the declared change.
The runner times a fresh CLI process on both local tracks through ASS completion, including
startup, synchronization and writing. Hashing warms the file cache. A second untimed audit
must produce byte-identical ASS. Temporary ASS and plaintext audit files stay local.
Record separate download and translation seconds only if independently measured, otherwise
leave them null. Report individual release times, repeat counts and median across repeated
runs on the same machine. Share only aggregate metrics and invented examples.
