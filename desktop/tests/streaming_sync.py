"""Offline stream calibration checks. Use Python Playwright and Edge."""
from playwright.sync_api import sync_playwright

from streaming_export import BRIDGE, PAGE


FIXTURE = BRIDGE + """
window.calls = []
window.cues = [
  {start:10000, end:12500, en:'Wait.', fr:'Attends.'},
  {start:70000, end:72000, en:'Here.', fr:'Ici.'},
  {start:130000, end:132000, en:'Summer.', fr:'Été.'}
]
const fixture = window.__TAURI__.core.invoke
window.__TAURI__.core.invoke = async (name, request) => {
  const {op, data} = request
  calls.push(op)
  if (op === 'pair') return {rows:cues,validation:{short:true}}
  if (op === 'match_local') return data.rows.map(({start,end,en,fr}) => ({
    start, end, count:1, flagged:true, chunks:[[[en,'#6EE7FF']],[[fr,'#6EE7FF']]]
  }))
  // Match the native bridge's value semantics for already exported snapshots.
  return fixture(name, structuredClone(request))
}
"""


def fits(page):
    assert page.evaluate("""() => {
      const d = document.querySelectorAll('dialog[open]')
      return document.body.scrollWidth <= innerWidth && document.body.scrollHeight <= innerHeight &&
        Array.from(d).every(e => e.scrollHeight <= e.clientHeight && e.scrollWidth <= e.clientWidth)
    }""")


def choose(page, target, query):
    page.click(target)
    page.fill("#syncSearch", query)
    fits(page)
    page.locator("#syncChoices button").first.click()


def generate(page):
    for button in ("#manual", "#import", "#import", "#go"):
        page.click(button)
    page.wait_for_selector("#syncExport")


def check(browser, width, height, theme):
    page = browser.new_page(viewport={"width": width, "height": height}, offline=True, color_scheme=theme)
    page.set_default_timeout(3000)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(FIXTURE)
    page.goto(PAGE)
    generate(page)
    page.select_option("#exportFormat", "vtt")
    page.click("#syncExport")
    fits(page)
    page.fill("#syncDelay", "+12")
    page.click("#syncEarlier")
    assert page.input_value("#syncDelay") == "11.9"
    page.click("#syncLater")
    assert page.inner_text("#syncAfter") == "00:00:22.000 – 00:00:24.500"
    page.click("#syncApply")
    assert page.input_value("#exportFormat") == "vtt"
    page.click("#exportConfirm")
    assert page.evaluate("exportsMade[0].rows[0].start") == 22000
    assert page.is_visible("#copy")
    page.click("#syncOpen")
    page.fill("#syncDelay", "-1,5")
    assert "00:00:08.500" in page.inner_text("#syncAfter")
    page.keyboard.press("Escape")
    assert page.is_visible("#copy") and "00:00:22" in page.inner_text("#time")

    page.click("#edit")
    page.fill("#editFr", "Attends ici.")
    page.click("#apply")
    reviewed = page.evaluate("rows.map(r=>r.chunks)")
    assert reviewed[0][1][0] == ["Attends ici.", "#6EE7FF"]
    page.evaluate("calls.length = 0")

    def export(times):
        for fmt in ("ass", "srt", "vtt"):
            page.click("#copy" if page.is_visible("#copy") else "#save")
            page.select_option("#exportFormat", fmt)
            page.click("#exportConfirm")
            saved = page.evaluate("exportsMade.at(-1)")
            assert saved["format"] == fmt
            assert [(r["start"], r["end"]) for r in saved["rows"]] == times
            assert [r["chunks"] for r in saved["rows"]] == reviewed
            fits(page)

    export([(22000, 24500), (82000, 84000), (142000, 144000)])
    page.click("#syncOpen")
    for delay in ("", "1e1", "1.0001", "-10.001", "360000"):
        page.fill("#syncDelay", delay)
        assert page.is_disabled("#syncApply") and page.inner_text("#syncError")
        fits(page)
    page.click("#syncReset")
    for rate, factor in [("ntsc-pal", 24000/1001/25), ("pal-ntsc", 25*1001/24000)]:
        page.select_option("#syncRate", rate)
        page.click("#syncApply")
        assert page.evaluate("rows[2].end") == round(132000*factor)
        page.click("#syncOpen")
    page.select_option("#syncMode", "one")
    choose(page, "#syncFirst", "Here")
    page.fill("#syncFirstTime", "1:05.250")
    assert page.inner_text("#syncAfter") == "00:01:05.250 – 00:01:07.250"
    page.click("#syncApply")
    assert page.evaluate("rows[0].start") == 5250

    page.click("#syncOpen")
    page.select_option("#syncMode", "two")
    choose(page, "#syncFirst", "Attends ici.")
    page.fill("#syncFirstTime", "0:22")
    choose(page, "#syncSecond", "Wait")
    page.fill("#syncSecondTime", "1:30")
    assert page.is_disabled("#syncApply")
    choose(page, "#syncSecond", "ete")
    for bad in ("", "-1:30", "0:60", "0:22", "0:01", "abc", "0:22.001"):
        page.fill("#syncSecondTime", bad)
        assert page.is_disabled("#syncApply")
        fits(page)
    page.fill("#syncSecondTime", "00:02:24.400")
    choose(page, "#syncInspect", "2")
    assert page.inner_text("#syncBefore") == "00:01:10.000 – 00:01:12.000"
    assert page.inner_text("#syncAfter") == "00:01:23.200 – 00:01:25.240"
    fits(page)
    page.click("#syncApply")
    export([(22000, 24550), (83200, 85240), (144400, 146440)])
    page.click("#syncOpen")
    page.click("#syncReset")
    page.click("#syncApply")
    export([(10000, 12500), (70000, 72000), (130000, 132000)])
    assert page.evaluate("calls") == ["export"] * 9
    assert page.evaluate("exportsMade[0].rows[0].start") == 22000

    # No retained adjustment, even on long timelines. The exporter accepts 100 hours.
    page.click("#reset")
    page.evaluate("cues = [{...cues[0], start:359999000, end:360000000}]")
    generate(page)
    page.click("#syncExport")
    assert page.inner_text("#syncBefore") == "99:59:59.000 – 100:00:00.000"
    page.click("#syncLater")
    assert page.is_disabled("#syncApply")
    page.click("#syncEarlier")
    page.click("#syncApply")
    page.click("#exportConfirm")
    assert page.inner_text("#time") == "99:59:59 – 100:00:00"
    page.click("#reset")
    page.evaluate("dropMovie()")
    page.wait_for_selector("#play")
    assert page.is_visible("#syncOpen")
    page.click("#copy")
    assert page.is_visible("#syncExport")
    assert not errors, errors
    page.close()
    print(f"Stream timing passed at {width} x {height} in {theme} mode")


if __name__ == "__main__":
    with sync_playwright() as playwright:
        edge = playwright.chromium.launch(channel="msedge", headless=True)
        check(edge, 560, 480, "dark")
        check(edge, 400, 420, "light")
        edge.close()
