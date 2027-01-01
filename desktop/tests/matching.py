"""Offline Edge tests for local score and grouping changes on a finished result."""
from playwright.sync_api import sync_playwright

from streaming_export import BRIDGE, PAGE


STUB = BRIDGE + """
window.localCalls = []
const orig = window.__TAURI__.core.invoke
window.__TAURI__.core.invoke = async (command, request) => {
    const {op,data} = request
    if (op === 'pair') return {rows:[
        {start:1001, end:2345, en:'I don’t feel like going out tonight.',
         fr:'Je n’ai pas envie de sortir ce soir.'},
        {start:2400, end:3399, en:'Wait.', fr:'Attends.'},
        {start:3400, end:4000, en:'Again?', fr:null},
        {start:4100, end:5100, en:'Thanks.', fr:'Merci.'},
        {start:5200, end:6200, en:'Really?', fr:'Pardon ?'}
    ],validation:{short:true}}
    if (op === 'match_local') {
        localCalls.push(data)
        if (window.hold) {
            window.hold = false
            await new Promise(done => { window.release = done })
        }
        if (window.fail && !data.preview) throw 'Local matching failed'
        const color = data.minScore >= 0.8 ? '' : data.grouping === 'grammar' ? '#FFCF70' : '#6EE7FF'
        return data.rows.map(r => ({start:r.start, end:r.end, count:color && r.fr ? 1 : 0,
            missing:!r.fr, chunks:[[[r.en, r.fr ? color : '']], r.fr ? [[r.fr,color]] : []]}))
    }
    if (exportsMade.length && !['review','export'].includes(op)) throw Error('Repeated '+op)
    return orig(command,request)
}
"""


def check(browser, width, height, scheme):
    page = browser.new_page(viewport={"width": width, "height": height},
                            offline=True, color_scheme=scheme)
    page.set_default_timeout(3500)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(STUB)
    page.goto(PAGE)
    page.evaluate("dropMovie()")
    page.wait_for_selector("#play")

    def open_tuning():
        page.click("#settings")
        page.click("#tune")
        page.wait_for_selector("#tuning")

    def colors(element):
        return page.locator(element+" span").evaluate_all("els => els.map(e => e.dataset.color || '')")

    open_tuning()
    assert page.is_disabled("#tuneApply")
    assert page.evaluate("""() => {
        const d = document.querySelector('#tuning')
        return d.clientHeight >= d.scrollHeight && d.clientWidth >= d.scrollWidth
    }""")
    assert page.input_value("#tuneScore") == "0.80"
    text = page.inner_text("#tuneLines")
    page.click('[data-cutoff="0.70"]')
    assert colors("#tuneLines") == ["#6EE7FF"]*2
    page.click('[data-cutoff="0.80"]')
    assert colors("#tuneLines") == ["", ""]
    page.fill("#tuneScore","1.2")
    assert page.is_disabled("#tuneApply")
    page.fill("#tuneScore","0.64")
    page.select_option("#tuneGrouping","grammar")
    assert colors("#tuneLines") == ["#FFCF70"]*2
    assert text == page.inner_text("#tuneLines")
    assert page.evaluate("localCalls.slice(1).every(c => c.preview && c.rows.length === 1)")
    page.click("#tuning [data-close]")
    page.click("#config [data-close]")
    assert page.is_visible("#play") and colors("#lines") == ["",""]
    assert page.evaluate("currentSettings().minScore===0.8 && !localStorage.getItem('replique.grouping')")

    # Keep the manually edited second cue, the missing third cue and adjusted times.
    page.click("#next")
    page.click("#edit")
    page.fill("#editFr","Attends ici.")
    page.click("#apply")
    page.wait_for_selector("#editor",state="hidden")
    open_tuning()
    assert "Manual edits" in page.inner_text("#tuneInfo")
    page.keyboard.press("Escape")
    page.keyboard.press("Escape")
    page.click("#prev")
    page.evaluate("""() => {
        rows[0].start += 100
        rows[4].failedCheck = true
        rows[4].flagged = true
        resultCheck.sync = {offset:100}
        window.before = JSON.stringify(rows)
    }""")
    open_tuning()
    page.evaluate("window.hold = true")
    page.click('[data-cutoff="0.70"]')
    page.wait_for_function("typeof window.release === 'function'")
    page.select_option("#tuneGrouping","grammar")
    page.evaluate("window.release()")
    assert colors("#tuneLines") == ["#FFCF70"]*2
    page.evaluate("window.fail = true")
    page.click("#tuneApply")
    assert "failed" in page.inner_text("#tuneInfo")
    assert page.evaluate("before===JSON.stringify(rows) && currentSettings().minScore===0.8")
    page.evaluate("window.fail = false")
    page.click("#tuneApply")
    page.wait_for_selector("#tuning",state="hidden")
    assert colors("#lines") == ["#FFCF70"]*2
    assert page.evaluate("resultCheck.sync.offset===100 && localStorage.getItem('replique.grouping')==='grammar'")
    assert page.evaluate("exportsMade.length") == 1
    assert page.evaluate("localCalls.at(-1).rows.map(r=>r.en)") == ["Thanks."]
    page.click("#save")
    page.click("#exportConfirm")
    out = page.evaluate("exportsMade.at(-1)")
    assert "path" not in out and out["format"] == "ass"
    result = out["rows"]
    assert result[0]["start"] == 1101 and result[0]["chunks"][1][0][1] == "#FFCF70"
    assert result[1]["chunks"][1][0][0] == "Attends ici."
    assert result[2]["missing"] and result[2]["chunks"][1] == []
    assert result[3]["chunks"][0][0][1] == "#FFCF70"
    assert result[4]["flagged"] and result[4]["chunks"][0][0][1] == ""
    # Cancel a pending Apply. Its delayed reply may not replace this export.
    open_tuning()
    page.click('[data-cutoff="0.80"]')
    page.evaluate("window.hold = true; window.release = null")
    page.click("#tuneApply")
    page.wait_for_function("typeof window.release === 'function'")
    page.click("#tuning [data-close]")
    page.evaluate("window.release()")
    page.click("#config [data-close]")
    assert page.is_visible("#play") and colors("#lines") == ["#FFCF70"]*2
    assert page.evaluate("currentSettings().minScore===0.7 && exportsMade.length===2")
    assert not errors, errors
    page.close()
    print(f"Live local matching passed at {width} x {height} in {scheme} mode")


if __name__ == "__main__":
    with sync_playwright() as playwright:
        edge = playwright.chromium.launch(channel="msedge", headless=True)
        for size in [(560, 480), (400, 420)]:
            for scheme in ["light", "dark"]:
                check(edge, *size, scheme)
        edge.close()
