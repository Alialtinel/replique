# Can a viewer use a Réplique file while streaming?

**2 January 2027 · [#35](https://github.com/Alialtinel/replique/issues/35) · Documentation review**

**Use direct import for a local video or a library you control.** For a permitted web player with no import control, evaluate an existing open-source overlay with a synthetic plain SRT first. Keep VLC for faithful linked colors. Defer a separate Chrome prototype until a concrete permitted player fails the overlay test below. Leave Réplique independent of browser extensions.

## Pick the file first

[Réplique’s exporter](../desktop/src/output.rs) puts French and English in one timed cue, French first in the reviewed build (`dcd6e57`). This works around players that allow only one selected track. A player may still reflow or clip the two lines.

- **Plain UTF-8 SRT** is the first interoperability test. Try **WebVTT** where explicitly accepted. Both contain reviewed text without word colors.
- **Colored SRT** adds font tags. A player may ignore those tags or print them. Keep a plain copy.
- **ASS** carries positioning, sizes and linked colors. An importer can read a file and discard those properties.

Use [Sync](../desktop/README.md) before saving. Match one line for a constant offset and two widely separated lines for steady drift. Check a third line in the middle. A mid-film edit or inserted ad can break that fit. Avoid applying the same delay in both the saved file and the player. A viewer changing playback speed on an already synchronized player should not need a new frame-rate conversion.

## Compatibility by role

“Unverified” means the cited material does not establish the behavior for a viewer-supplied bilingual file. Player controls alone do not establish overlay compatibility. No subscriber sessions or third-party extensions were tested.

| Player and role | Who supplies the file and accepted formats | Colors and two-line layout | Fullscreen, seek, playback rate and timing |
| --- | --- | --- | --- |
| [VLC desktop](https://docs.videolan.me/vlc-user/desktop/3.0/en/basic/subtitles.html), local baseline | Viewer opens a subtitle file. SRT and ASS documented. WebVTT unverified in this guide. | Réplique targets ASS for both lines and linked colors. Test font fallback on the installed build. | Native [fullscreen, jumps and speed controls](https://docs.videolan.me/vlc-user/desktop/3.0/en/basic/hotkeys.html). Use subtitle delay for a constant offset. Check line wrap at fullscreen. |
| [Plex personal library](https://support.plex.tv/articles/200471133-adding-local-subtitles-to-your-media/) | Library owner can add SRT, ASS or VTT beside media. Follow Plex naming rules on a copy. [Mobile import](https://support.plex.tv/articles/import-or-delete-a-subtitle-file/) sends the file to the server. This says nothing about Plex’s commercial catalog. | Client-specific colors and line wrapping unverified. Try plain SRT, then ASS. | Fullscreen and seeking with the added file unverified. Some clients offer [external text offsets](https://support.plex.tv/articles/subtitle-offsets/) and [speed controls](https://support.plex.tv/articles/video-playback-speed-controls/) subject to plan and device. |
| [YouTube Studio](https://support.google.com/youtube/answer/2734796), publisher | Creator adds captions to their own video. No viewer-side upload established. [Format list](https://support.google.com/youtube/answer/2734698?hl=en) includes basic UTF-8 SRT and VTT. ASS unverified. | SRT styles ignored. VTT styling limited. Two-line layout needs publication preview. | Creator can supply timestamps. Viewer-side local-file fullscreen, seeking, speed and offset unverified. |
| [Netflix web](https://help.netflix.com/en/node/372), subscriber | Player offers available languages. No documented local-file import in this guide. No assumed SRT, VTT or ASS support. | Account appearance choices do not establish imported colors or two simultaneous languages. | [Speed control](https://help.netflix.com/en/node/116584) has plan/device limits. External subtitle fullscreen, seek behavior, rate tracking and offset unverified. |
| [Prime Video web](https://www.primevideo.com/help?nodeId=GSCKYCF4RT6KFYXJ), subscriber | Select supplied captions. Local viewer import and its formats unverified. | Device-dependent size/color settings. Imported word colors and two lines unverified. | Fullscreen, seeking, speed changes and timing offsets for a personal file unverified. |

A missing import instruction is weak evidence. Do not advertise a site as supported or incompatible on that basis. Check the actual service, plan, country, client version and current terms before any permitted test. Having a subscription alone does not establish permission for third-party overlays.

## Existing open-source options

| Tool | What its maintainers document | What to verify before recommending |
| --- | --- | --- |
| [asbplayer](https://github.com/asbplayer/asbplayer) · AGPL-3.0-or-later | Own subtitle files, multiple tracks, [seek and rate controls](https://docs.asbplayer.dev/docs/reference/settings/) and [offset adjustment](https://docs.asbplayer.dev/docs/guides/subtitle-timing/). | Check the installed release’s local SRT, VTT and ASS handling individually. Inspect two-line rendering, linked color retention, fullscreen and recovery after seeking. Its own vocabulary styling is a separate feature. |
| [Subtitle Overlay](https://github.com/Cleedek/subtitle-overlay) · GPL-3.0-only | SRT, VTT and ASS, two languages, fullscreen and 0.1 or 1 second timing shifts. ASS loses colors, fonts and positions on import. | Check that a single bilingual cue stays together, that SRT tags are safe, and that seeks and rate changes stay synchronized. Do not expect original ASS highlighting. |

Evaluate the standalone tools without embedding their code. Inspect the exact version, permissions, network behavior and data handling before enabling one. These projects have capabilities beyond loading a local file. Skip tools that cannot be limited to the required scope. Never supply private dialogue for this comparison.

## Decision test and prototype boundary

Use a self-authored one-minute clip in an authorized test page. Build a file with original lines at 5, 25 and 50 seconds, including an accented name, a linked split phrase and one long line. Record browser, player and tool versions for each run.

1. Try the player’s own import first, then a permitted existing tool. Test plain SRT, VTT and ASS separately. Record missing text, literal tags, swapped order, clipping and lost colors.
2. Enter and exit fullscreen, resize, pause and resume, seek backward and forward, then repeat at 0.75× and 1.5× if provided. Check that stale cues disappear, gaps stay blank and the correct cue returns within 200 ms of the settled media clock. This is a proposed tolerance.
3. Test a known +1 second offset, steady drift and a cut. Require a visible reset, keyboard access, readable contrast without relying on color, no focus theft and no obstruction of player controls. Check that no file content leaves the device. Stop on a permissions or privacy failure.
4. If both routes fail a required behavior, first confirm a site permits a prototype. Limit it to a separate project and an explicitly selected local file. Use a user gesture and temporary [activeTab plus scripting](https://developer.chrome.com/docs/extensions/develop/concepts/activeTab) access. Avoid broad host grants, history, cookies, network interception, telemetry, remote translation and persistent storage.
5. For a permitted ordinary HTML video, use the [media clock](https://html.spec.whatwg.org/dev/media.html) plus a reversible local offset. Recompute active intervals after seek, pause, resume and rate changes. Never multiply elapsed media time by playback rate again. Support the [fullscreen container](https://fullscreen.spec.whatwg.org/) only when an overlay can be displayed there. For a video-only fullscreen surface, inaccessible frame, ambiguous media element or unsupported player, explain the limitation and stop.
6. Render parsed text as text, constrain file size and styles, keep keyboard controls optional, and clear all state on navigation or dismissal. Never read protected streams, collect media, extract site captions or work around access controls. Budget for regular checks after browser, policy and player changes. Retire support when those checks fail.

The [export](../desktop/tests/streaming_export.py) and [timing](../desktop/tests/streaming_sync.py) fixtures exercise Réplique’s own UI. They cannot validate a subscription service or a third-party renderer.
