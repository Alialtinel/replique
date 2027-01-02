# Which links belong together, and which should stand out?

Open [compare.html](compare.html) from the local checkout. This offline review sheet gives each of seven invented lines four displays. Use **Show link numbers** for a second cue beyond color. Expand **Check token positions** to inspect every proposed link, including hidden and unmatched words.

**Recommendation for [#32](https://github.com/Alialtinel/replique/issues/32)** · Keep both readings. Treat selective emphasis as an optional display filter after matching. Keep all current defaults until a joint review of the examples. The examples are ideas for that discussion, not new matching rules or independently adjudicated labels.

## Read across, then down

1. Compare **Grammar** and **Expressions** with all links displayed. Decide whether each proposed pair conveys the meaning, including its boundaries. Check the two occurrences of *wait* separately.
2. Within each reading, compare **All links** with **Selective**. Text, punctuation and proposed links stay fixed. A whole link either retains its color in both languages or becomes plain in both. Check whether a useful cue disappeared, independently of whether the underlying pair is correct.
3. Decide separately which display you would prefer while watching. Would the same choice work during pause and review? Leave the preference open if it depends on the scene.

| Example | Question for joint review |
| --- | --- |
| Split negation | Does seeing *ne … pas* separately help more than seeing the entire refusal? |
| Reordered pronouns | Does linking the experiencer and the person missed clarify which person misses the other? |
| Inseparable idiom | Would breaking *posé un lapin* apart imply a literal animal? Both readings deliberately agree. |
| Paraphrase | Is a budget constraint a fair match for the price being too high for the speaker? |
| Repetition | Is the second *wait* a new request? Should both remain colored? |
| No safe decomposition | Would more context justify the social equivalence of a wish and an expression of hope? |
| Separated particle | Are *turn* and *off* still intelligible together when the object loses color? |

### What the numbers mean

The digit strings in [the review sheet](compare.html) assign one ID to each maximal alphanumeric run, in the language’s own order. Repeated IDs may span gaps. Zero marks an explicit omission. English and French share each nonzero ID within a reading. The third string lists visible IDs for that reading’s selective view. These are hand-picked examples of useful content, not a vocabulary estimator. A negation, particle or idiom stays with all its necessary parts.

| Reading | Proposed links | Visible with all links | Visible with selection | Hidden by selection |
| --- | ---: | ---: | ---: | ---: |
| Grammar | 21 | 21 | 11 | 10 |
| Expressions | 14 | 14 | 8 | 6 |

These are display counts. **Grouping correctness and preference remain unmeasured.** Selective coloring cannot fix a wrong link. Keep a wrongly grouped phrase in the correction queue even if the filter hides it. If a benchmark follows, use [#1’s film split and independent annotation protocol](../benchmark/README.md). Score exact links before filtering, then report visible precision and recall, hidden correct and incorrect links and per-reading preferences separately. Keep the same inputs, candidate pool and thresholds.

## How a future preview could work

Use the existing [score and grouping preview](../../desktop/ui/matching.js) from #11. The reading chooses the groups. A separate control could filter **only** the displayed colors of the staged result, without changing the match threshold, rescoring, retranslating or mutating reviewed chunks. Cancel should leave the saved display untouched. Apply should retain complete underlying groups, manual corrections and timing for later restoration. Keep unassessed or missing translations explicit. No third model is needed.

The sheet runs locally without a server, account or saved state. To repeat the structural checks, use Python, Playwright and installed Edge from the repository root.

```powershell
python -X utf8 research/grouping/check.py
```

The check opens all 28 displays offline at 560 × 480, 400 × 420 and 1040 × 800. It compares text, group identity, bilingual colors, whole-group filtering, example-specific constraints and horizontal fit. It cannot judge semantic quality or reading comfort.
