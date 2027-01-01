"""Offline UI smoke test. Run with Python Playwright and Edge installed."""
from pathlib import Path

from playwright.sync_api import sync_playwright


PAGE = (Path(__file__).resolve().parents[1] / "ui" / "index.html").as_uri()
BRIDGE = """
window.__TAURI__ = {
  event: { listen: (event, f) => { window.dropMovie = () => f({payload:'Example.mp4'}) } },
  window: { getCurrentWindow: () => ({onCloseRequested: () => {}}) },
  core: { invoke: async (_, {op, data}) => {
    const en = {name:'Example.en.srt', source:'Video folder', cues:[{text:'Wait'}]}
    const fr = {name:'Example.fr.srt', source:'OpenSubtitles cache', cues:[{text:'Attends'}]}
    switch (op) {
      case 'media': return []
      case 'audio_sync': return {status:'short'}
      case 'auto': return {title:'Example', duration:600000, en,
        fr:window.mismatch ? null : fr,
        rejected:window.mismatch ? [{lang:'fr', name:'Wrong.srt', source:'OpenSubtitles',
          reason:'Dialogue mismatch. Check the film or release.'}] : []}
      case 'pair': return {rows:[{start:0,end:4000}], validation:window.mismatch ? {short:true}
        : {scale:0.96,offset:-3500,timing:0.8,shared:4,hits:90,samples:120,control:8}}
      case 'match_local': return data.rows.map(row => ({...row,count:1,
        chunks:[[['Wait','']],[['Attends','']]]}))
      case 'export': return 'Example.ass'
      case 'play': window.handoff = data; return
      case 'pick': return 'Replacement.fr.srt'
      case 'srt': return fr.cues
      default: throw new Error('Unexpected request '+op)
    }
  }}
}
"""


def check(browser, width, height):
    page = browser.new_page(viewport={"width": width, "height": height}, offline=True)
    page.set_default_timeout(3000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(BRIDGE)
    page.goto(PAGE)
    page.evaluate("dropMovie()")
    assert page.inner_text("#quality") == "Timing fixed"
    assert page.evaluate("document.body.scrollWidth <= innerWidth && document.body.scrollHeight <= innerHeight")
    page.click("#play")
    assert page.evaluate("window.handoff") == {"path": "Example.mp4", "sub": "Example.ass"}
    page.click("#quality")
    assert "OpenSubtitles cache" in page.inner_text("#trackInfo")
    assert "-3500 ms" in page.inner_text("#timingInfo")
    assert "90 of 120" in page.inner_text("#evidence")
    page.click("#replace")
    assert page.is_visible("#sources")
    page.click("#reset")
    page.evaluate("window.mismatch = true; dropMovie()")
    assert "Dialogue mismatch" in page.inner_text("#issue")
    assert page.get_attribute("#fr", "aria-pressed") == "true"
    page.click("#skipped")
    assert "Wrong.srt" in page.inner_text("#reasons")
    page.click("#trackCheck [data-close]")
    page.click("#import")
    page.wait_for_selector("#play")
    assert page.inner_text("#quality") == "Limited check"
    page.click("#quality")
    assert "Replacement.fr.srt" in page.inner_text("#trackInfo")
    assert "Video folder" in page.inner_text("#trackInfo")
    assert "Too few cues" in page.inner_text("#timingInfo")
    assert not errors, errors
    page.close()
    print(f"Track quality and recovery passed at {width} x {height}")


if __name__ == "__main__":
    with sync_playwright() as playwright:
        edge = playwright.chromium.launch(channel="msedge", headless=True)
        check(edge, 560, 480)
        check(edge, 400, 420)
        edge.close()
