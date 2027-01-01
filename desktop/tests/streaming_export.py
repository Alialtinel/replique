"""Offline export and playback smoke tests with a simulated Tauri bridge."""
from pathlib import Path

from playwright.sync_api import sync_playwright


PAGE = (Path(__file__).resolve().parents[1] / "ui" / "index.html").as_uri()
BRIDGE = """
window.exportsMade = []
window.matches = 0
window.__TAURI__ = {
  event: {listen: (_, f) => { window.dropMovie = () => f({payload:'Example.mp4'}) }},
  window: {getCurrentWindow: () => ({onCloseRequested: () => {}})},
  core: {invoke: async (_, {op, data}) => {
    const en = {text:'Wait.', start:1001, end:2345}
    const fr = {...en, text:'Attends.'}
    switch (op) {
      case 'media': return []
      case 'audio_sync': return {status:'short'}
      case 'auto': return {title:'Example', duration:600000,
        en:{name:'Example.en.srt', cues:[en]}, fr:{name:'Example.fr.srt', cues:[fr]}}
      case 'pick': return 'Example.'+data.kind+'.srt'
      case 'srt': return [data.path.endsWith('en.srt') ? en : fr]
      case 'pair': return {rows:[{start:en.start, end:en.end}], validation:{short:true}}
      case 'match_local':
        window.matches++
        return data.rows.map(row => ({...row,count:1,
          chunks:[[['Wait','#6EE7FF'],['.','']],[['Attends','#6EE7FF'],['.','']]]}))
      case 'review': return {start:data.start, end:data.end, count:data.groups.length,
        chunks:[[[data.en,'#6EE7FF']], [[data.fr,'#6EE7FF']]]}
      case 'export':
        exportsMade.push(data)
        if (window.cancelSave) return null
        if (window.conflict) throw 'File already exists. Choose a new name.'
        return 'Example.en-fr.'+data.format.split('-')[0]
      case 'reveal': window.revealed = data.path; return
      case 'play': window.handoff = data; return
      default: throw new Error('Unexpected request '+op)
    }
  }}
}
"""


def fits(page):
    assert page.evaluate("""() => {
        const dialog = document.querySelector('#exportDialog[open]')
        return document.body.scrollWidth <= innerWidth && document.body.scrollHeight <= innerHeight &&
          (!dialog || dialog.scrollHeight <= dialog.clientHeight && dialog.scrollWidth <= dialog.clientWidth)
    }""")


def check(browser, width, height):
    page = browser.new_page(viewport={"width": width, "height": height}, offline=True)
    page.set_default_timeout(3000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(BRIDGE)
    page.goto(PAGE)
    page.click("#manual")
    page.click("#import")
    page.click("#import")
    page.click("#go")
    page.wait_for_selector("#exportDialog")
    fits(page)
    assert page.input_value("#exportFormat") == "srt"
    assert not page.is_checked("#srtColors")
    assert page.evaluate("exportsMade.length") == 0
    page.click("#exportDialog [data-close]")
    assert page.is_visible("#save") and not page.is_visible("#play")
    fits(page)

    # The native save dialog can be cancelled too. Keep the current preview.
    page.evaluate("window.cancelSave = true")
    page.click("#save")
    page.click("#exportConfirm")
    assert not page.is_visible("#exportDialog") and page.is_visible("#save")
    page.evaluate("window.cancelSave = false")
    page.click("#save")
    page.click("#exportConfirm")
    assert page.evaluate("exportsMade.at(-1).format") == "srt"
    assert page.inner_text("#filename") == "Example.en-fr.srt"
    assert not page.is_visible("#play")
    page.click("#reveal")
    assert page.evaluate("window.revealed") == "Example.en-fr.srt"
    fits(page)

    # A failed Save as must leave both the file and preview recoverable.
    page.click("#copy")
    page.check("#srtColors")
    assert "depends on your player" in page.inner_text("#exportHint")
    page.evaluate("window.conflict = true")
    page.click("#exportConfirm")
    assert "already exists" in page.inner_text("#exportError")
    fits(page)
    page.evaluate("window.conflict = false")
    page.click("#exportConfirm")
    assert page.evaluate("exportsMade.at(-1).format") == "srt-color"

    page.click("#edit")
    page.fill("#editFr", "Attends ici.")
    page.click("#apply")
    assert page.is_visible("#save")
    for fmt in ["vtt", "ass"]:
        page.click("#save" if fmt == "vtt" else "#copy")
        page.select_option("#exportFormat", fmt)
        assert not page.is_visible("#srtOption")
        fits(page)
        page.click("#exportConfirm")
        saved = page.evaluate("exportsMade.at(-1)")
        assert set(saved) == {"rows", "format"} and saved["format"] == fmt
        row = saved["rows"][0]
        assert row["chunks"][1][0][0] == "Attends ici."
        assert (row["start"], row["end"]) == (1001, 2345)
        assert page.inner_text("#filename") == "Example.en-fr." + fmt
        assert page.evaluate("matches") == 1
        fits(page)

    page.click("#reset")
    page.evaluate("dropMovie()")
    page.wait_for_selector("#play")
    assert not page.is_visible("#exportDialog")
    assert page.evaluate("exportsMade.at(-1).format") == "ass"
    assert page.evaluate("exportsMade.at(-1).path") == "Example.mp4"
    page.click("#play")
    assert page.evaluate("window.handoff") == {"path": "Example.mp4", "sub": "Example.en-fr.ass"}
    page.click("#copy")
    page.select_option("#exportFormat", "srt")
    assert not page.is_checked("#srtColors")
    page.click("#exportConfirm")
    page.click("#play")
    assert page.evaluate("window.handoff") == {"path": "Example.mp4", "sub": "Example.en-fr.srt"}
    assert page.evaluate("matches") == 2

    # Cancel an additional copy and keep the last saved file for playback.
    page.evaluate("window.cancelSave = true")
    page.click("#copy")
    page.select_option("#exportFormat", "vtt")
    page.click("#exportConfirm")
    assert page.inner_text("#filename") == "Example.en-fr.srt"
    assert page.is_visible("#play")
    page.evaluate("window.cancelSave = false")

    # The ask-each-time setting keeps ASS selected for a local video.
    page.click("#reset")
    page.click("#settings")
    page.select_option("#location", "ask")
    page.click("#config [data-close]")
    page.evaluate("dropMovie()")
    page.wait_for_selector("#exportDialog")
    assert page.input_value("#exportFormat") == "ass"
    page.keyboard.press("Escape")
    assert page.is_visible("#save") and not page.is_visible("#play")
    assert not errors, errors
    fits(page)
    page.close()
    print(f"Streaming exports and VLC handoff passed at {width} x {height}")


if __name__ == "__main__":
    with sync_playwright() as playwright:
        edge = playwright.chromium.launch(channel="msedge", headless=True)
        check(edge, 560, 480)
        check(edge, 400, 420)
        edge.close()
