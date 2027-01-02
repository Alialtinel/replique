"""Appearance preview, copy and reset with offline subtitle fixture."""
from playwright.sync_api import sync_playwright

from streaming_export import BRIDGE, PAGE
from streaming_sync import fits


def check(browser, width, height):
    page = browser.new_page(viewport={"width": width, "height": height}, offline=True)
    page.set_default_timeout(3500)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script(BRIDGE)
    page.goto(PAGE)
    page.evaluate("dropMovie()")
    page.wait_for_selector("#play")
    page.evaluate("""() => {
      rows[0].chunks = [
        [['I ',palette[1]],['will not',palette[0]],[' give up.','']],
        [['Je ',palette[1]],['ne',palette[0]],[' céderai ',''],['pas',palette[0]],['.','']]
      ]
      rows[0].reviewed = true
      preview(0)
    }""")
    original = page.evaluate("structuredClone(rows)")
    page.click("#copy")
    page.click("#styleExport")
    page.select_option("[name=scheme]", "bright")
    page.fill("[name=frSize]", "61")
    page.fill("[name=limit]", "2")
    page.uncheck("[name=enBold]")
    page.select_option("[name=position]", "top")
    page.check("[name=box]")
    page.select_option("[name=neutral]", "soft")
    fits(page)
    assert page.inner_text("#lookPreview").splitlines() == ["Je ne céderai pas.", "I will not give up."]
    page.click("button[form=lookForm]")
    page.click("#exportConfirm")
    data = page.evaluate("exportsMade.at(-1)")
    assert data["appearance"]["lines"][1]["size"] == 61
    assert data["appearance"]["lines"][0]["bold"] is False
    assert data["appearance"]["box"] and data["appearance"]["position"] == "top"
    en, fr = data["rows"][0]["chunks"]
    assert en[1][1] == fr[1][1] == fr[3][1] == "#FFE571"
    assert data["rows"][0]["start"] == original[0]["start"]
    page.click("#copy")
    page.select_option("#exportFormat", "vtt")
    page.click("#styleExport")
    page.select_option("[name=layout]", "en")
    page.fill("[name=limit]", "1")
    assert "require ASS" in page.inner_text("#lookFormat")
    assert page.inner_text("#lookPreview").splitlines()[0] == "I will not give up."
    page.click("button[form=lookForm]")
    page.click("#exportConfirm")
    data = page.evaluate("exportsMade.at(-1)")
    assert "appearance" not in data
    fr, en = data["rows"][0]["chunks"]
    assert not en[1][1] and not fr[1][1] and not fr[3][1]
    assert page.evaluate("rows") == original
    page.click("#settings")
    page.click("#styleSettings")
    page.select_option("[name=layout]", "hints")
    assert page.inner_text("#lookPreview").splitlines() == ["Je ne céderai pas.", "will not"]
    page.evaluate("rows[0].chunks[0].push([' extra',palette[0]])")
    page.select_option("[name=scheme]", "classic")
    assert page.inner_text("#lookPreview") == "Je ne céderai pas."
    page.evaluate("rows[0].chunks[0].pop()")
    page.evaluate("rows[0].reviewed = false")
    page.select_option("[name=scheme]", "duo")
    assert page.inner_text("#lookPreview") == "Je ne céderai pas."
    page.evaluate("rows[0].reviewed = true")
    page.select_option("[name=layout]", "frOnly")
    page.click("button[form=lookForm]")
    assert page.evaluate("appearance.exportData(rows,'srt').rows[0].chunks[0]") == []
    page.click("#styleSettings")
    page.click("#lookReset")
    page.click("button[form=lookForm]")
    page.click("#config [data-close]")
    assert page.evaluate("appearance.exportData(rows,'ass')") == {"rows":original}
    assert page.evaluate("matches") == 1
    assert not errors, errors
    page.close()
    print(f"Appearance passed at {width} x {height}")


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True)
        for size in [(560,480), (400,420)]:
            check(browser, *size)
        browser.close()
