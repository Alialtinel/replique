"""Offline video timing, review, reset and export checks at both desktop sizes."""
from playwright.sync_api import sync_playwright

from streaming_export import BRIDGE, PAGE

FIXTURE = BRIDGE + """
const bridge = window.__TAURI__.core.invoke
window.checks = []
window.__TAURI__.core.invoke = async (command, request) => {
  if (request.op === 'pair') {
    return {rows:Array.from({length:60}, (_,i)=>({start:1001+i*9000,end:2345+i*9000})),
            validation:{scale:1,offset:0,timing:1,hits:60,samples:60,control:0,shared:3}}
  }
  if (request.op === 'audio_sync') {
    checks.push(request.data)
    if (!window.audio) throw 'No decoder'
    return window.audio
  }
  return bridge(command, structuredClone(request))
}
"""


def check(browser, width, height):
    page = browser.new_page(viewport={"width": width, "height": height}, offline=True)
    page.set_default_timeout(4000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(FIXTURE)
    page.goto(PAGE)
    page.evaluate("window.audio={status:'adjusted',rate:'pal-film',offset:940}; dropMovie()")
    page.wait_for_selector("#play")
    assert page.evaluate("checks") == [{"path": "Example.mp4", "duration": 600000,
                                       "rows": [{"start": 1001+i*9000, "end": 2345+i*9000} for i in range(60)]}]
    assert page.evaluate("[rows[0].start,rows[0].end,sources.en[0].start]") == [1983, 3383, 1001]
    assert page.evaluate("exportsMade[0].rows[0].start") == 1983
    assert page.inner_text("#quality") == "Audio synced"
    page.click("#quality")
    assert "0.94 s later" in page.inner_text("#timingInfo")
    assert "25 → 24" in page.inner_text("#timingInfo")
    page.click("#trackCheck [data-close]")
    page.click("#syncOpen")
    assert page.input_value("#syncRate") == "pal-film"
    assert page.inner_text("#syncBefore").startswith("00:00:01.001")
    assert page.inner_text("#syncAfter").startswith("00:00:01.983")
    page.click("#syncLater")
    page.click("#syncApply")
    assert page.evaluate("rows[0].start") == 2083
    assert page.is_hidden("#play")
    page.click("#save")
    page.click("#syncExport")
    page.click("#syncReset")
    page.click("#syncApply")
    page.select_option("#exportFormat", "vtt")
    page.click("#exportConfirm")
    page.wait_for_selector("#play")
    assert page.evaluate("exportsMade.map(e=>[e.format,e.rows[0].start])") == [["ass", 1983], ["vtt", 1001]]
    assert page.evaluate("exportsMade[0].rows[0].chunks") == page.evaluate("rows[0].chunks")
    assert page.evaluate("[checks.length, matches]") == [1, 1]
    for status in ["weak", "inconsistent", "range", None]:
        page.click("#reset")
        page.evaluate("status=>{ window.audio=status && {status}; return dropMovie() }", status)
        page.wait_for_selector("#play")
        assert page.inner_text("#quality") == "Check audio"
        assert page.evaluate("exportsMade.at(-1).rows[0].start") == 1001
        page.click("#quality")
        assert "timing kept" in page.inner_text("#timingInfo").lower()
        page.click("#trackCheck [data-close]")
        assert page.evaluate("document.body.scrollWidth <= innerWidth && document.body.scrollHeight <= innerHeight")
    assert not errors, errors
    page.close()
    print(f"Automatic audio sync passed at {width} x {height}")


if __name__ == "__main__":
    with sync_playwright() as pw:
        edge = pw.chromium.launch(channel="msedge", headless=True)
        for size in [(560, 480), (400, 420)]:
            check(edge, *size)
        edge.close()
