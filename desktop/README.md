# Réplique

*Learn languages through cinema.*

Réplique makes reusable English and French subtitles for VLC and players that support subtitle imports. It runs on Windows x64. The Tauri 2 executable uses its own Windows WebView2 window. Keep WebView2Loader.dll beside the executable. No browser tab or web server is needed for the interface.

## Matching method

- **Local alignment model** uses up to nine colors per cue. It combines English–French vocabulary ranks, expressions, word order and nearby matches using 84 decision trees. The **Minimum match score** applies only to this method. Choose **Stricter · 0.80** (the default, previously Precise) or **Broader · 0.70** (previously More matches). The Custom field accepts scores from 0 to 1 in steps of 0.01. Lower scores admit more matches and can introduce mistakes. The cutoff is a model score, not a percentage of correct matches.
- **Dictionary & phrase rules** uses fixed expressions and unambiguous word pairs.
- **Language model (LLM)** asks the configured provider to check each subtitle, propose links and verify them. This can take hours for a full movie.

Open the gear to change the method, score or learning preference. Switching methods requires a new run through **Change subtitles** and **Generate subtitles**. Changing an active matching setting during a paused generation starts a new run.

### Preview score and grouping

From a finished **Local alignment model** result, select a line, open **Settings** and choose **Preview score and grouping**. Try 0.70, 0.80 or a custom cutoff and switch the learning preference. The preview runs locally on the displayed dialogue. Rust keeps one line’s tokens and candidate features in memory so you can compare settings without repeating candidate generation.

**Cancel** discards the trial settings. **Apply to subtitles** updates the current result in memory, keeping timing, manual edits, lines with missing text and translations that failed review. It reuses the previewed line and matches the remaining eligible lines locally. It never repeats retrieval or translation. If colors changed, choose **Save as…** to create another file. The original export stays intact.

Run `python desktop/tests/matching.py` from the repository root with Playwright and Edge to check both window sizes in light and dark mode. This offline test uses simulated Tauri replies. The Rust tests compare live preview chunks and ASS output with normal local generation.

The local model is in src/expanded.rs and src/rescore.rs. Data and training details are in ATTRIBUTION.md. To try a rebuilt version beside an existing installation, copy the built binary there under a new filename. Keep the original executable and media components.

### Learning preference

Under **Local alignment model**, **Model default** preserves the original matching behavior. Before generation, open **Compare the two readings** to see how the two optional settings color the same dialogue. The app remembers the grouping choice in this WebView profile. Review edits the generated groups directly.

| Grammatical detail | Natural expressions |
| --- | --- |
| I ↔ Je | I don’t feel like ↔ Je n’ai pas envie de |
| don’t ↔ n’ … pas | Included in the opening expression |
| feel like ↔ ai … envie de | Included in the opening expression |
| going out ↔ sortir | going out ↔ sortir |
| tonight ↔ ce soir | tonight ↔ ce soir |

This first version uses a small set of explicit English–French pairs in `src/grouping.rs`. It covers selected forms of “I don’t feel like”, “I don’t know”, “I don’t understand” and “I miss you”. In the first construction it also recognizes a few directly attached verbs and “tonight” even when “ce soir” comes first. The exact pairs can replace overlapping model links regardless of score. **Minimum match score** continues to filter other model links. There is no new classifier or general grammar parser.

If a phrase repeats, its paired wording is absent, several readings compete, or the complete reading would exceed nine colors, the app leaves grouping to the model. Unlinked words and punctuation between groups stay white. Review shows split French negation as `n|pas` with the apostrophe preserved in the subtitle. These rules have synthetic tests only. Their coverage on unseen films is unknown.

A future vocabulary preference could highlight a learner’s chosen words **within already confirmed links**, keeping complete expressions intact. It would need separate examples and evaluation before becoming a default.

## Upgrading an existing installation

Version 0.4.2 moves the existing WebView profile to %LOCALAPPDATA%/org.replique.studio and the subtitle cache to %LOCALAPPDATA%/Replique/Subtitles before opening the window. An existing destination is preserved. The app copies the saved OpenSubtitles account within Windows Credential Manager and checks that both entries match before removing the old one. A different existing account takes precedence and is never overwritten by the upgrade. The Forget command clears both entries. Previous ASS files that differ only in the title can still be reused without rewriting them.

## First run

1. Open **Replique.exe** or use the **Réplique** desktop shortcut. To enable online retrieval, open the gear, select **OpenSubtitles account** and save your API key and account once. Both local tracks can be used offline without a key.
2. Drop a video into the window or choose **Choose a video**. Réplique checks for nearby files such as Movie.en.srt and Movie.fr.srt, embedded text tracks and cached downloads. It searches OpenSubtitles for any missing tracks if configured.
3. With both tracks available, Réplique checks timing, matches the dialogue and saves **Movie.en-fr.ass** beside the video. It reuses an identical file or adds a version number to avoid overwriting changes. The gear also lets you choose a location each time.
4. Select **Open in VLC** to play the video with the saved file. Réplique only previews subtitle text. The video is never written to.

### Going back

Réplique skips the title and track choices when it finds a reliable pair automatically. If you need to choose an episode, **Back** returns to the search results. From the track list, **Back** returns to the start screen and **Continue** restores your selections. Use **Retry search** to repeat an unsuccessful lookup.

After generation, **Change subtitles** reopens the track list. **Back to result** keeps your current line, edits, timestamps and saved copy, even if you tried a different release. Your replacement tracks remain available in the list until you decide to generate again. Réplique asks before replacing an unsaved preview and keeps it if generation fails. These shortcuts work within the current window. Use **Start over** to begin a fresh search for the same video.

### Without a video

Select **Without a video**, enter a movie title (optionally followed by the year), paste an IMDb title link or ID, or paste a TMDB movie or series link. Choose the correct year in the results. For a series, choose the season and episode. An individual episode link already identifies the episode. Selecting a result starts the search for both languages. If only one track is available, import another release or choose translation.

For an offline workflow, select **Import .srt files**, load both languages and select **Generate subtitles**. The two tracks in the examples folder are suitable for practice. No API key, streaming account or video file is required for this path.

Réplique checks that the two tracks line up. Different introductions, cuts or playback speeds can still shift the timing in the streaming player. Import the file in the player and check the first spoken line and a later scene.

### Identify a video

Drop a video as usual. If multiple titles are plausible or the search finds no eligible release, choose a title from the catalog. You can reopen **Find by title** or **Change title** from the track list. A selection applies to both languages and preserves manually imported tracks. After a successful download Réplique remembers the selection for a local file by its fingerprint in the subtitle cache. A new selection replaces that association. A search without a video creates no file association.

The [OpenSubtitles API](https://ai.opensubtitles.com/api-docs) receives title words or an extracted numeric ID. Réplique does not visit the pasted link. Available thumbnails load from the OpenSubtitles image host without account headers. Searching the catalog requires the saved API key. Downloading releases uses quota.

### When a track is missing

The available track stays loaded. Select the missing language, then import an SRT, pick an embedded track, search other releases or retry automatic search. If you only have one track, you can explicitly request translation. This can take hours. Use **Pause** and **Resume generation** in the same window with the same settings. Closing discards unfinished work.

### Changing the result

**Change subtitles** lets you replace either track before regenerating. Local matching flags English lines without timed French text. **Review** lets you correct a line or link manually. Each row pairs one English expression with one French expression. Separate fragments with a vertical bar, for example **not** paired with **ne|pas**. Each fragment must occur uniquely and match the case and accents of the text. Clear a field to remove a link, then save the edited result under a fresh filename.

To try a different release, use **Change subtitles** and **Search other releases**.

## Release validation and synchronization

Open **Track check** beneath the preview to see the source and cue count for each language, any releases skipped during search and the checks applied to this result. The button reads **Timing fixed** when Réplique adjusted French timing, or **Limited check** when dialogue evidence was weak or the clip was too short to check. The timing percentage measures how closely sampled cue starts line up. It does not measure translation or phrase accuracy.

If automatic search cannot find a compatible pair, **Skipped tracks** shows why each candidate failed. Check the film or cut, choose a language and import another SRT or search other releases. A manually selected track takes precedence on retry. **Next flagged** finds missing French lines as well as lines without confirmed phrase matches.

Réplique checks automatic candidates and existing cache entries before use. It probes the video with FFmpeg, checks cue structure and the final timestamp with a margin for credits and rate differences, then compares both tracks when available. Search ranking favors a matching movie identifier, matching release names, human translations and releases with known frame rates. An unsuitable result can trigger another download. The limit is three attempts per missing language per automatic lookup. Each request may consume quota.

Réplique estimates a global delay within three minutes and tests common 23.976, 24 and 25 fps conversions against the English timeline. It samples dialogue across the film, compares vocabulary translation and repeated name matches with distant dialogue, and rejects weak matches. These are local heuristics. The name count includes capitalized words that may be ordinary nouns. A short clip with fewer than 12 cues on either side has limited validation. With only one language, cross-language validation is unavailable.

French is paired to the English timestamps in memory. When two automatic candidates disagree, Réplique keeps the first accepted track and searches for another release in the other language. Choose an alternate English release manually if necessary. Manual imports are checked at generation.

### Automatic audio timing

With a local video, Réplique checks the shared subtitle timeline against the first audio track before matching. FFmpeg decodes eight evenly spaced samples of up to 45 seconds each in memory. A local WebRTC detector marks speech every 10 ms. Rust compares speech and silence with the subtitle intervals across shifts up to 30 seconds in either direction and common 23.976, 24 and 25 fps conversions. No speech transcription, Python installation or network service is needed for this step.

The two halves must agree on the rate and each estimate must be within half a second of the overall delay. Small shifts up to 200 ms at the original rate are left alone. A change applies to both languages on the finished preview and all exports. **Audio synced** shows the adjustment. **Synced… → Reset timing → Apply timing** restores the original paired timeline. Save a new copy after changing timing. Source files and previous exports stay untouched.

**Check audio** means the app kept the paired timing. See the track report for weak or ambiguous speech, conflicting offsets, out-of-range cues or unavailable audio. Videos under two minutes and tracks under 24 cues skip the check. Music, dubbing and alternative cuts can mislead speech detection. Check playback in VLC if unsure. For a cut that changes timing midway, try another release. Sampling cannot verify individual spoken words or repair edits.

The Rust tests exercise synthetic timing shifts, frame-rate changes, sparse and unrelated dialogue, download limits and cache validation. For an offline UI check with Python Playwright and Edge installed, run `python desktop/tests/track_quality.py` from the repository root. The test simulates the Tauri bridge and playback request at both window sizes. It uses no account, downloads or media.

Related open-source implementations studied include [Subliminal](https://github.com/Diaoul/subliminal/blob/main/src/subliminal/core.py) for ranked downloads, [Bazarr](https://wiki.bazarr.media/Additional-Configuration/Settings/Subtitles/) for quality thresholds and [ffsubsync](https://github.com/smacke/ffsubsync) for timing and rate estimation. Réplique uses its own Rust implementation.

## What to expect

French appears above English. Colors reset each cue. Words without reliable links stay white. The dictionary checks individual word candidates for ambiguity in both directions. It can miss idioms or highlight false friends. Review the selected release and timings.

**Language model (LLM)** handles each cue in separate steps.

1. Translate only a missing line. The translator sees up to two surrounding cues on each side. Supplied text takes priority.
2. Check the complete pair in a separate model request. Failed checks leave both lines white. Use **Next flagged** and **Review** to inspect or correct them before exporting.
3. Propose up to six word and phrase matches between the fixed lines. This step cannot rewrite either line.
4. Request an independent yes or no decision on each proposed link without sending the aligner's confidence. Rust rejects malformed vote counts, missing fragments, ambiguous repeats, overlaps, and pairs that simply cover both full sentences of more than two words each. Only approved links receive colors.

The AI mode uses separate requests to one local model. Choose different models for translation, alignment and independent checks under **Settings** → **Translation and language models** if desired. A separate request can repeat the same model's mistakes. Review important dialogue. Short idioms may remain white. Review changes are manual and take precedence over AI checks.

English timing takes priority. Each French cue joins its best English overlap if they share at least half the shorter cue. A longer French line can carry across another English cue if it covers at least 65% of that cue and no primary match exists. Missing translations are generated. Unpaired French cues are omitted when English is present. Different cuts, timing offsets and split dialogue can require correction. French-only input keeps French timing. ASS stores centiseconds, so times round to the nearest 10 ms with a minimum one-centisecond duration.

Supports UTF-8, BOM-marked UTF-16 and Windows-1252 SRT. Multiline cues are flattened, common formatting tags removed and ASS control characters replaced with safe equivalents. Embedded bitmap subtitles such as PGS need OCR elsewhere. No transcription or streaming integration is included.

## Providers and privacy

- **Local model** starts llama.cpp on loopback on demand. It processes one cue with up to two nearby cues on each side. The app shuts the model server down when you close its window. The engine folder is optional if using another provider.
- **Ollama**, **OpenAI** and **Custom** use a chat completions endpoint. Check the model name and URL before generating. Hosted providers receive the text required by their stage. Translation and translation checks include nearby cues. Alignment and link checks use just the current pair. Allow for up to four paid model requests per cue. Use a trusted HTTPS endpoint. Local HTTP endpoints require localhost or 127.0.0.1 with an explicit port. Disable JSON mode for providers without that option.
- **Paired files only** exports synchronized text without color or AI. All base cues need matching French text.
- **OpenSubtitles** credentials are saved in Windows Credential Manager as Replique/OpenSubtitles/v1 for the current Windows account. The interface receives saved status only. Use **Forget** to remove the entry. AI provider keys are session-only.
- The app sends OpenSubtitles the cleaned title, inferred year or episode when recognized, and a movie identifier derived from file size and the first and last 64 KiB. The video is never uploaded. Automatic downloads count against your service quota. Successful downloads for videos at least 128 KiB are cached as readable subtitle text under %LOCALAPPDATA%/Replique/Subtitles. Forgetting credentials leaves those files intact. An authenticated French download was tested with the desktop app. Retry and cache behavior were also tested with simulated responses.
- The separately licensed optional MUSE data in dictionaries/ is for noncommercial use. See dictionaries/NOTICE.md. The source archive excludes that data. The executable loads it at runtime if present.

## Building and sharing

The desktop source directory contains the code, matching data and examples. Optional media tools and local AI components are separate. With stable Rust MSVC for Windows x64, Visual Studio C++ build tools and WebView2 installed, run `cargo test` and `cargo build --release --locked` from the folder containing Cargo.toml. The binary is target/release/replique.exe. It uses Windows curl.exe. No Node or Python runtime is needed.

The packaged Windows build was compiled with Rust 1.101 GNU, Rust's self-contained GCC linker for dependencies, and LLVM-MinGW tools for dlltool and Windows resources. When using this toolchain, ensure that LLVM's gcc alias does not shadow Rust's bundled GCC. Use the following command for the final link, since the default GNU link crashed on this machine.

```
cargo rustc --release --locked -- -C linker=rust-lld.exe -C linker-flavor=ld.lld -C link-self-contained=yes
```

For GNU builds copy WebView2Loader.dll from the webview2-com-sys crate's x64 directory beside the executable. To build the test harness use the same command with --tests before the double dash, then run the resulting test executable with the loader beside it.

The desktop build needs a C compiler for the bundled libfvad via [webrtc-vad](https://github.com/kaegi/webrtc-vad). Include [LICENSE-webrtc-vad.txt](LICENSE-webrtc-vad.txt) with the binary.

Optional components are discovered relative to the executable. The local installation is set up with the following separate third-party components. Their own licenses apply. Share the source archive independently of these binaries.

- engine/llama-server.exe with its DLLs from [llama.cpp b13735](https://github.com/ggml-org/llama.cpp/releases/tag/b13735), Windows CPU x64. See engine/LICENSE-llama.txt and LICENSE-LLVM-OpenMP.
- engine/model.gguf from [Unsloth Qwen3-4B-Instruct-2507 Q4_K_M](https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF), SHA-256 3605803b982cb64aead44f6c1b2ae36e3acdb41d8e46c8a94c6533bc4c67e597. See engine/LICENSE-Qwen.txt.
- ffmpeg.exe from imageio-ffmpeg 0.8.2, Gyan Windows essentials 9.0.2. See LICENSE-FFmpeg.txt and the [FFmpeg project](https://ffmpeg.org/). A PATH installation also works.
- [VLC 3.0.21](https://download.videolan.org/pub/videolan/vlc/3.0.21/win64/) in VLC/ with COPYING.txt. Réplique looks for vlc.exe beside the app, in the standard Program Files location, in VLC/, then on PATH.

Réplique's own source is MIT licensed. The UI is embedded from ui/index.html. src/subs.rs handles timing, alignment validation and export. src/pipeline.rs controls each translation and alignment step and validates results. src/provider.rs contains model and discovery adapters. src/local.rs manages the optional engine. src/main.rs provides Windows dialogs, media commands and the Tauri command bridge.

## Save a copy for a streaming player

Generate subtitles without a video to choose a file format, or select **Save as…** on any generated preview. You can cancel, review a cue and save another copy without repeating translation or matching. Use a fresh filename for each copy. Existing files are protected.

- **SRT** defaults to plain text. Select **Include matching colors** only if your player supports SRT font tags. Other players may ignore the colors or display the tags as text.
- **ASS** preserves matching colors and layout in VLC. Local videos still save an ASS file beside the video by default.
- **WebVTT** provides plain text for web players that accept .vtt files.

All formats use the current reviewed dialogue, French above English. SRT and WebVTT keep millisecond timestamps. ASS rounds to centiseconds. The preview keeps showing matches even when the saved copy is plain.

Use **Show in folder** to find the most recent copy, then import it in a player that supports external subtitles. Réplique does not upload the file or control the streaming service. With a local video, **Open in VLC** uses the most recently saved copy.

### Manual sync with or without a video

If your streaming edition has a different introduction or playback speed, choose **Sync…** in the save dialog or beside the preview time. Both languages move together. Réplique cannot see the stream, so use the elapsed time in your player.

- **Delay and frame rate** moves subtitles later for positive delays and earlier for negative delays. Enter `12` for a 12-second introduction or use the 0.1-second buttons. For a speed difference, select the original subtitle rate followed by the player rate. The conversion runs before the delay. The 23.976 fps option uses 24,000/1,001.
- **Match one line** sets a delay. Choose the line and enter when speech begins, such as `1:05` or `0:01:05.250`.
- **Match two lines** corrects steady drift as well. Choose two lines far apart in playback order, then enter both start times. If scenes were added or cut, try subtitles from the matching release.

Select **Preview line** to compare original and adjusted times anywhere in the movie. Search in either language or by line number. Each method starts from the original generated timing. A cue starting before zero, ending beyond 100 hours or losing its duration prevents applying the change.

Choose **Apply timing** to keep the adjustment in this preview, then save a new file. **Reset timing** followed by **Apply timing** restores the original timestamps. Switching timings keeps reviewed text and links, requires no new provider calls and leaves previous exports unchanged.

## Subtitle appearance

Open **Settings → Subtitle appearance** or **Save as → Appearance** to preview the current cue. Choose the language order, a single language or French with an English hint. Hints show at most one contiguous multiword group from a manually reviewed cue. If no such group is available the French line stands alone. A missing primary line falls back to the available dialogue.

The highlight limit counts whole bilingual groups, including split matches. Blue and gold limits the display to two links. Sizes, bold weight, margins, outline, background and position apply to ASS in VLC. Plain SRT and WebVTT preserve visible text and order. Colored SRT depends on the player. The preview illustrates your settings, and actual wrapping depends on the player.

Apply updates the preview without changing cue times or reviewed matches. Save a new copy to keep the new look. Reset restores both languages and the original palette. Appearance preferences stay on this computer.
