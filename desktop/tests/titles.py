"""Run with Python Playwright and Edge. No account or network is used."""
import os
from pathlib import Path
from playwright.sync_api import sync_playwright

PAGE = (Path(__file__).resolve().parents[1] / "ui" / "index.html").as_uri()
BRIDGE = """
window.ops = []
window.saved = true
window.__TAURI__ = {
  event: {listen: (_,cb) => { window.dropMovie = () => cb({payload:'Example.S02E04.mp4'}) }},
  window: {getCurrentWindow: () => ({onCloseRequested: () => {}})},
  core: {invoke: async (_, {op,data}) => {
    ops.push(op)
    const en={name:'Sample.en.srt',source:'OpenSubtitles',cues:[{text:'Wait'}]}
    const fr={name:'Sample.fr.srt',source:'OpenSubtitles',cues:[{text:'Attends'}]}
    switch(op){
      case 'media': return []
      case 'account':
        if(data.action === 'save') saved=true
        return {saved,account:saved}
      case 'titles':
        if (data.query === 'delayed') return new Promise(r=>window.resolveLate=r)
        if (data.query === 'none') return []
        return [{title:'Example',year:1990,id:1,kind:'movie'},
                {title:'Example',year:2013,id:2,kind:'movie'},
                {title:'Example',year:2020,id:3,kind:'series'}]
      case 'auto':
        window.requested = data
        if (!data.choice) return {identify:true,title:'Example',message:'Several titles match.'}
        return {title:data.choice.title,choice:data.choice,en,fr,duration:data.path ? 600000 : null}
      case 'pair': return {rows:[{start:0,end:4000}],validation:{short:true}}
      case 'match_local': return data.rows.map(row => ({...row,count:1,
        chunks:[[['Wait','#6EE7FF']],[['Attends','#6EE7FF']]]}))
      case 'export': window.output=data; return 'Sample.'+(data.format||'ass')
      case 'pick': return 'Manual.en.srt'
      case 'srt': return [{text:'Manually chosen'}]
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
        assert page.evaluate("document.body.scrollWidth <= innerWidth && document.body.scrollHeight <= innerHeight")
        if page.is_visible("#titles"):
            assert page.evaluate("$('titles').scrollWidth <= $('titles').clientWidth")
        if os.environ.get("REPLIQUE_SCREENSHOTS"):
            Path("outputs").mkdir(exist_ok=True)
            page.screenshot(path=f"outputs/{name}-{width}.png")

    def search(text):
        page.fill("#titleText", text)
        page.press("#titleText", "Enter")

    def finish_export():
        if page.locator("#exportDialog").count():
            page.wait_for_selector("#exportDialog")
            assert page.input_value("#exportFormat") == "srt"
            page.click("#exportConfirm")
        page.wait_for_selector("#reveal")
        assert not page.is_visible("#play")

    layout("home")
    page.click("#stream")
    search("delayed")
    page.wait_for_function("() => !!window.resolveLate")
    search("none")
    page.evaluate("resolveLate([{id:88,title:'Stale'}])")
    assert "No titles" in page.inner_text("#catalogStatus")
    search("https://www.imdb.com/title/tt0012345/")
    assert page.locator("#titleResults button").count() == 3
    assert "auto" not in page.evaluate("ops")
    layout("picker")
    page.locator("#titleResults button").nth(1).click()
    finish_export()
    assert page.evaluate("requested.choice.id===2 && requested.path==='' && !ops.includes('media')")
    assert page.evaluate("!output.path")
    page.click("#quality")
    assert "Streaming editions" in page.inner_text("#evidence")
    page.click("#trackCheck [data-close]")
    page.click("#reset")
    page.evaluate("dropMovie()")
    page.wait_for_selector("#titleResults button")
    assert "Several" in page.inner_text("#titleHint")
    page.locator("#titleResults button").last.click()
    assert int(page.input_value("#season")) == 2 and int(page.input_value("#episode")) == 4
    layout("episode")
    page.click("#episodeForm button")
    page.wait_for_selector("#play")
    assert page.evaluate("requested.choice.season===2 && requested.choice.episode===4")
    page.click("#reset")
    page.evaluate("window.saved=false")
    page.click("#stream")
    search("Example")
    assert "API key" in page.inner_text("#catalogStatus")
    page.click("#titleAccount")
    page.fill("#api","fixture-only")
    page.click("#store")
    page.wait_for_selector("#titleResults button")
    page.click("#titleImport")
    page.click("#import")
    page.click("#chooseTitle")
    search("Example")
    page.locator("#titleResults button").first.click()
    finish_export()
    assert page.evaluate("requested.en[0].text === 'Manually chosen' && sources.en[0].text === 'Manually chosen'")
    assert not errors, errors
    page.close()
    print("Title and no-video flows passed", width, height)


if __name__ == "__main__":
    with sync_playwright() as pw:
        edge = pw.chromium.launch(channel="msedge", headless=True)
        for size in [(560, 480), (400, 420)]:
            check(edge, *size)
        edge.close()
