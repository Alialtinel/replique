# Réplique

*Learn languages through cinema.*

Réplique creates bilingual subtitles for VLC and streaming players that accept external subtitle files. Colors in the preview connect words and expressions that mean the same thing, even when they change position across languages. Uncertain matches stay white. The original video stays untouched.

![Réplique showing the word order in “Tu me manques” and “I miss you”](docs/preview.png)

[Desktop guide](desktop/README.md) · [CLI guide](cli/README.md) · [Issues](https://github.com/Alialtinel/replique/issues) · [Milestones](https://github.com/Alialtinel/replique/milestones)

## Try it on Windows

The desktop app uses Rust, Tauri 2 and WebView2. Build from source with stable Rust for Windows MSVC and the Visual Studio C++ build tools. Both apps include the local English–French alignment model.

```powershell
cargo run --release --locked --manifest-path desktop/Cargo.toml
```

Choose **Import .srt files**, load the two tracks in [desktop/examples](desktop/examples), then select **Generate subtitles**. This path works offline without an account.

For local videos, Réplique samples speech to check subtitle delay and playback rate. A supported correction moves both languages together. Open **Synced…** to adjust or reset the timing. See [automatic audio timing](desktop/README.md#automatic-audio-timing) for limitations.

Choose **Without a video** to find both tracks by title, IMDb link or TMDB link using OpenSubtitles. Save the result and import it in your player. Timing may differ between streaming editions. See the [desktop guide](desktop/README.md) for video identification, file formats and optional translation providers.

To try the same local alignment from the command line, run this from the repository root.

```powershell
cargo run --release --locked --manifest-path cli/Cargo.toml -- cli/examples/English.srt cli/examples/French.srt preview.ass
```

## Matching methods

The desktop app has three matching methods.

| Method | How it chooses links |
| --- | --- |
| Local alignment model | Scores word and phrase candidates using bilingual vocabulary, word order and nearby links. |
| Dictionary & phrase rules | Looks up known translations and expressions, skipping ambiguous word pairs. |
| Language model (LLM) | Uses the configured provider to evaluate dialogue, suggest links and check them. |

Only the local alignment model uses **Minimum match score**. The shortcuts are **Stricter · 0.80** (the default, previously Precise) and **Broader · 0.70** (previously More matches). Enter another number, such as 0.75, for finer control. Lower scores allow more matches and can introduce mistakes. A score of 0.80 does not imply 80% accuracy.

## Contributing

Choose a [ready issue](https://github.com/Alialtinel/replique/issues?q=is%3Aissue%20is%3Aopen%20label%3Aready) and follow the [branch and review process](AGENTS.md). Use short, original examples in public reports. Keep film files, full subtitle tracks, audit exports and credentials private.

The [MIT license](LICENSE) covers the project code. The [data notes](desktop/ATTRIBUTION.md) describe training, limitations and separate licenses for the lexical resources. Optional media tools and translation engines are distributed separately.
