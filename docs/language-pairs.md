# What a second target would need

Decision for [#14](https://github.com/Alialtinel/replique/issues/14) · 2 January 2027

Keep English–French as the only supported pair. The first useful milestone for any new target would be **two supplied tracks that can be read, checked and exported without word colors**. A bilingual speaker should be able to verify the text and timing before the app suggests any word links. Product approval is required to choose the target, and again before announcing support.

## Where the current pair is built in

Inventory at `d5ff869`. Paths below refer to the desktop implementation. Cross-check the same modules under `cli/src` whenever present.

| Boundary | Evidence in this tree | Requirement for another pair |
| --- | --- | --- |
| Files and retrieval | [acquire.rs](../desktop/src/acquire.rs) accepts en/eng/english and fr/fra/fre/french. [provider.rs](../desktop/src/provider.rs) maps a non-fr request to en. | Declare exact tags, regional variants, track aliases, search and download codes independently. Reject an unknown mapping before any request. Test ambiguous aliases, wrong editions and explicit imports taking precedence. |
| Decoding and timing | [subs.rs](../desktop/src/subs.rs) uses a BOM, UTF-8 or Windows-1252. Pairing uses the English clock when available. [validate.rs](../desktop/src/validate.rs) combines timing with recurring names, an English filter and the pair dictionary. | Offer a checked encoding override when decoding is uncertain. Declare the reference track and separate clock fit from content verification. Test offset, drift, omissions, incompatible cuts and names written in different scripts. Expose unavailable evidence. |
| Token positions | [expanded.rs](../desktop/src/expanded.rs) splits on non-alphanumeric characters, lowercases and retains original UTF-8 byte spans. Both apostrophes in “I’ll” and “j’ai” split tokens. | Version the segmenter and define its mapping back to original bytes. Test straight/curly apostrophes, combining marks, hyphens, repeated words, unspaced text and punctuation. A color boundary must never cut a visible character. |
| Grammar | [expanded.rs](../desktop/src/expanded.rs), [grouping.rs](../desktop/src/grouping.rs) and [rescore.rs](../desktop/src/rescore.rs) encode contracted negatives, separated particles, compound tenses, participles and reordered groups. | Native reviewers specify inflections, fused forms, clitics, omitted subjects, negation and reordering. Allow one-to-many, discontinuous and absent links. Test “I gave it to him” / “Je le lui ai donné” by position, including the moved object and compound verb. |
| Lexicon and ranking | `lex.tsv`, `words.txt`, `expressions.txt`, `ranks.tsv`, `alternatives.txt`, `more.txt` and `ranker.json` are compiled into the desktop expanded matcher and [CLI fast.rs](../cli/src/fast.rs). The desktop [fast.rs](../desktop/src/fast.rs) dictionary also reads `dictionaries/mutual.tsv` at runtime. [Attribution](../desktop/ATTRIBUTION.md) separates table and vocabulary sources. | Supply licensed directional statistics, candidate rules, phrase lists, scorer and calibrated thresholds tied to the tokenizer. Check training overlap with evaluation titles. Never apply the English–French scorer to a new dictionary by assumption. |
| Translation and review | [pipeline.rs](../desktop/src/pipeline.rs) has English/French prompts and checks. [app.js](../desktop/ui/app.js) uses en/fr fields and language names. | Declare translation direction and independent checking capability. Test missing tracks in each direction, unsupported providers, rejection and offline use. Namespace stored choices, caches, edits and reviewed labels by ordered pair and resource versions. |
| Rendering | [subs.rs](../desktop/src/subs.rs) uses Arial, French above English in ASS. [output.rs](../desktop/src/output.rs) emits .en-fr names, SRT and WebVTT. | Declare script, text direction and font fallback per track. Validate glyphs, shaping, mixed-direction numbers, long lines and line order in VLC and the compact preview. Check licenses before bundling fonts. Preserve cue times and plain text when styling is unavailable. |

## Proposed capability contract

Use an ordered pair ID and a versioned manifest. A pair can be available for supplied files even if search, machine translation and local alignment are all disabled.

| Manifest entry | Required fields | Behavior if incomplete |
| --- | --- | --- |
| Identity | source and target tags, display names, reference clock, schema version | Reject the pair. Preserve old en/fr jobs with their old settings. |
| Track profiles | aliases, encoding policy, segmenter ID and version, script, direction and font tests | Disable unsupported operations. Do not guess track identity. |
| Providers | explicit codes and allowed operations per direction, local/offline status | Hide the affected search, translation or checking action. |
| Methods | declared timing/content checks, proposal and scoring versions, thresholds, validated grouping modes and review schema | Hide unavailable choices in both setup and preview. Reject unsupported CLI options before writing. Never silently switch methods. |
| Resource ledger | role, relative path, digest, provenance, training split, license and notice, redistribution decision, version and compatible methods for each asset | Exclude unapproved assets from packaging. On a missing file or digest mismatch, disable dependent methods and explain why. |

Resolve each capability from the intersection of declaration, installed resources and passing tests. For example, removing a ranker disables its matcher. Two validated local tracks still export with no links. Removing a download code leaves local imports available. A missing dictionary must never produce a positive language-compatibility verdict.

## Small pilot before any release

1. Choose a target only after a product decision. Ask two independent bilingual reviewers, including a native target speaker, to write a token guide and annotate the same 24 invented development cues. Include four each for basic vocabulary, inflection, contractions, negation, reordering and idioms. Include repeated tokens and at least one deliberately unalignable paraphrase. Review disagreements and revise the guide on development cues.
2. Adapt the [benchmark](../research/benchmark/README.md) and its en/fr schema before using it for a new pair. Reserve two whole unseen titles of different genres privately, grouping every edition with its title. Freeze rules and thresholds before sampling 30 cues per title. Have both reviewers label independently in each supported reading, report agreement and adjudicate before scoring. Keep only aggregate results public.
3. Report per-title and pooled candidate recall, exact displayed precision, recall and F1, multiword and idiom results, abstentions and local two-track time to ASS. Measure retrieval and translation separately. Record missing glyphs, clipping, wrong language and timing failures separately. This small sample can expose defects but cannot establish general accuracy.
4. Compare the same English–French fixtures on the previous and candidate builds at identical settings. Require identical cue times, text, token spans, links, ASS bytes and existing export protection. Check both Rust suites, desktop and CLI parity, 560 × 480 and 400 × 420 previews and VLC playback. Verify unknown pairs and missing resources cannot call a provider or write over an export.
5. Bring the report, license ledger and native reviewers’ objections back for a release decision. No support claim follows automatically from a successful pilot.
