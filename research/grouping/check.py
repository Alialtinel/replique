"""Offline structural checks for the hand-authored design comparison."""
from pathlib import Path

from playwright.sync_api import sync_playwright


def check(browser, width, height):
    page = browser.new_page(viewport={"width": width, "height": height}, offline=True)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.goto(Path(__file__).with_name("compare.html").as_uri())
    assert not errors, errors
    assert page.locator("option").count() == 7
    page.check("#numbers")
    page.locator("summary").click()
    totals = [0, 0, 0, 0]
    for i in range(7):
        page.select_option("#pick", index=i)
        assert page.locator("article").count() == 4
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        cards = page.locator("article").evaluate_all("""cards => cards.map(card =>
          [...card.querySelectorAll('p')].map(p => ({
            text:p.textContent, groups:[...p.querySelectorAll('b')].map(b =>
              [b.dataset.id,b.textContent,b.style.color])
          })))""")
        for lang in (0, 1):
            assert len({card[lang]["text"] for card in cards}) == 1
        for index, card in enumerate(cards):
            fr, en = [{(g[0], g[2]) for g in line["groups"]} for line in card]
            assert fr == en
            totals[index] += len(fr)
        for full, selective in [(cards[0], cards[1]), (cards[2], cards[3])]:
            for original, filtered in zip(full, selective):
                shown = {g[0] for g in filtered["groups"]}
                assert filtered["groups"] == [g for g in original["groups"] if g[0] in shown]
            if i == 0:
                assert {"ne", "pas"} <= {g[1] for g in selective[0]["groups"]}
            if i == 4:
                waits = [g[0] for g in selective[1]["groups"] if g[1] == "wait"]
                assert len(set(waits)) == 2
            if i == 5:
                assert not full[0]["groups"] and not full[1]["groups"]
            if i == 6:
                assert {"Turn", "off"} <= {g[1] for g in selective[1]["groups"]}
    assert totals == [21, 11, 14, 8], totals
    assert not errors, errors
    page.close()
    print(f"7 examples × 4 displays passed at {width} × {height}")


if __name__ == "__main__":
    with sync_playwright() as pw:
        edge = pw.chromium.launch(channel="msedge", headless=True)
        for size in [(560, 480), (400, 420), (1040, 800)]:
            check(edge, *size)
        edge.close()
