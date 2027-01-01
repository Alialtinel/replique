"""Exercise navigation in one window with offline synthetic tracks and a fake Tauri bridge."""
import os
from pathlib import Path

from playwright.sync_api import sync_playwright

PAGE = (Path(__file__).resolve().parents[1] / "ui" / "index.html").as_uri()
BRIDGE = """
window.calls = []
window.__TAURI__ = {
  event: {listen: (_, f) => { window.drop = path => f({payload:path}) }},
  window: {getCurrentWindow: () => ({onCloseRequested: () => {}})},
  core: {invoke: async (_, {op, data}) => {
    calls.push(op)
    const track = (text, name) => ({name, source:'Fixture', cues:[
      {start:1000,end:1900,text}, {start:2000,end:2950,text:text+'!'}
    ]})
    const en = track('Wait','Example.en.srt'), fr = track('Attends','Example.fr.srt')
    switch(op) {
      case 'media':
        if (data.track) return new Promise(r => window.finishExtract = () => r(fr.cues))
        return [{id:1,label:'English track'}]
      case 'account': return {saved:true}
      case 'titles':
        if (data.query === 'offline') throw 'Search unavailable. Try again.'
        return [{id:1,title:'Example',kind:'movie',year:1970},
                {id:2,title:'Example',kind:'series',year:2010}]
      case 'auto':
        if (data.path === 'Other edition.mp4' && !data.choice)
          return {title:'Example',en,rejected:[{lang:'fr',name:'Different.fr.srt',
            source:'Fixture',reason:'Wrong edition. Please choose another subtitle release for this video.'}]}
        window.lastChoice = data.choice
        return {title:'Example',choice:data.choice,en,fr}
      case 'pick': return 'Manual.'+data.kind+'.srt'
      case 'srt': return track('Bonjour','Manual').cues
      case 'audio_sync': return {status:'aligned'}
      case 'pair':
        if (window.badCut) throw 'Track mismatch. Choose another release.'
        return {rows:data.en.map((cue,i) => ({...cue,en:cue.text,fr:data.fr[i]?.text})),
          validation:{short:true}}
      case 'match_local':
        if (window.hold) await new Promise(r => window.finishStep = r)
        return data.rows.map(r => ({start:r.start,end:r.end,count:0,chunks:[[[r.en,'']],[[r.fr,'']]]}))
      case 'review': return {start:data.start,end:data.end,count:0,chunks:[[[data.en,'']],[[data.fr,'']]]}
      case 'export': return 'Example.'+data.format
      default: throw Error('Unexpected request '+op)
    }
  }}
}
"""


def check(browser, width, height):
    page = browser.new_page(viewport={"width": width, "height": height}, offline=True)
    page.set_default_timeout(4500)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(BRIDGE)
    page.goto(PAGE)

    def layout(name):
        if os.environ.get("REPLIQUE_SCREENSHOTS"):
            Path("outputs").mkdir(exist_ok=True)
            page.screenshot(path=f"outputs/workflow-{name}-{width}.png")
        assert page.evaluate("""() => {
            const d = document.querySelector('dialog[open]')
            return document.body.scrollWidth <= innerWidth && document.body.scrollHeight <= innerHeight &&
                (!d || d.scrollWidth <= d.clientWidth)
        }"""), name

    # The quick path skips questions and performs a single write. Go back from
    # a reviewed cue and re-drop the same movie without redoing any work.
    page.evaluate("drop('Example.mp4')")
    page.wait_for_selector("#play")
    assert page.evaluate("calls") == ["media", "auto", "pair", "audio_sync", "match_local", "export"]
    page.click("#next")
    page.click("#edit")
    page.fill("#editFr", "Patiente.")
    page.click("#apply")
    page.wait_for_selector("#save")
    before = page.evaluate("calls")
    page.click("#change")
    layout("unchanged")
    assert not page.is_visible("#go")
    page.click("#fr")
    page.click("#extract")
    page.wait_for_function("!!window.finishExtract")
    page.click("#back")
    page.evaluate("finishExtract()")
    page.wait_for_function("!document.getElementById('extract').disabled")
    assert page.is_visible("#save")
    page.evaluate("drop('Example.mp4')")
    assert page.evaluate("calls") == before + ["media"]
    assert page.input_value("#seek") == "1" and "Patiente." in page.inner_text("#lines")
    assert page.evaluate("rows[index].start") == 2000
    page.click("#change")
    assert page.get_attribute("#fr", "aria-pressed") == "true"
    page.click("#import")
    page.click("#go")
    assert "unsaved" in page.inner_text("#question")
    page.click("#confirm [value=cancel]")
    page.wait_for_selector("#save")
    assert "Patiente." in page.inner_text("#lines")
    page.click("#change")
    assert "Manual.fr.srt" in page.inner_text("#fr")
    page.evaluate("window.badCut = true")
    page.click("#go")
    page.click("#accept")
    page.wait_for_selector("#issue:has-text('mismatch')")
    page.click("#back")
    assert "Patiente." in page.inner_text("#lines")
    assert page.evaluate("calls.filter(c=>c==='export').length") == 1
    page.click("#reset")
    page.click("#accept")
    page.wait_for_selector("#home")

    # Keep an imported track, current language and failure details when
    # returning to the start screen, then resolve a failed title search.
    page.evaluate("window.badCut = false")
    page.evaluate("drop('Other edition.mp4')")
    layout("missing")
    assert "Wrong edition" in page.inner_text("#issue")
    before = page.evaluate("calls")
    page.click("#back")
    layout("continue")
    page.click("#resume")
    assert "Wrong edition" in page.inner_text("#issue")
    assert page.evaluate("calls") == before
    page.click("#reset")
    page.click("#manual")
    page.click("#import")
    page.click("#back")
    page.click("#resume")
    assert page.get_attribute("#fr", "aria-pressed") == "true"
    page.click("#chooseTitle")
    page.fill("#titleText", "offline")
    page.click("#findTitle")
    assert "unavailable" in page.inner_text("#catalogStatus")
    page.click("#titleBack")
    before = page.evaluate("calls")
    page.click("#chooseTitle")
    assert "unavailable" in page.inner_text("#catalogStatus")
    assert page.evaluate("calls") == before
    page.fill("#titleText", "Example")
    page.click("#findTitle")
    page.locator("#titleResults button").last.click()
    page.fill("#season", "2")
    page.fill("#episode", "4")
    layout("episode")
    assert page.evaluate("document.getElementById('titles').scrollHeight <= document.getElementById('titles').clientHeight")
    page.click("#titleBack")
    assert page.locator("#titleResults button").count() == 2
    page.locator("#titleResults button").last.click()
    assert page.input_value("#episode") == "4"
    page.click("#episodeForm button")
    page.wait_for_selector("#exportDialog")
    page.click("#exportDialog [data-close]")
    assert "Bonjour" in page.inner_text("#lines")
    before = page.evaluate("calls")
    page.click("#change")
    page.click("#chooseTitle")
    page.locator("#titleResults button").last.click()
    page.click("#episodeForm button")
    page.click("#back")
    assert page.evaluate("calls") == before
    assert "Bonjour" in page.inner_text("#lines")
    page.click("#reset")
    page.click("#accept")
    page.wait_for_selector("#home")

    # A paused job survives Back. Changing its inputs requires confirmation.
    page.evaluate("window.hold=true; void drop('Sample.mp4')")
    page.wait_for_function("!!window.finishStep")
    layout("progress")
    page.click("#stop")
    page.evaluate("window.hold=false; finishStep()")
    page.wait_for_selector("#sources")
    assert "Resume generation" in page.inner_text("#go")
    before = page.evaluate("calls")
    page.click("#remove")
    page.click("#confirm [value=cancel]")
    page.click("#back")
    page.click("#resume")
    page.click("#go")
    page.wait_for_selector("#play")
    assert page.evaluate("calls")[len(before):] == ["pair", "export"]
    assert not errors, errors
    page.close()
    print(f"Reversible workflow passed at {width} x {height}")


if __name__ == "__main__":
    with sync_playwright() as pw:
        edge = pw.chromium.launch(channel="msedge", headless=True)
        for size in [(560, 480), (400, 420)]:
            check(edge, *size)
        edge.close()
