from workflow import BRIDGE, PAGE, sync_playwright

with sync_playwright() as pw:
    browser = pw.chromium.launch(channel='msedge')
    for width,height in [(560,480),(400,420)]:
        p = browser.new_page(viewport=dict(width=width,height=height),offline=True)
        p.set_default_timeout(3500)
        p.add_init_script(BRIDGE)
        p.goto(PAGE)
        p.evaluate("drop('Sample.mp4')")
        p.wait_for_selector('#play')
        p.evaluate('''() => {
          resultCheck.carried[0] = true
          rows[1].chunks[1] = []
        }''')
        p.click('#quality')
        text = p.inner_text('#qualitySummary')
        for s in ['1 bilingual','1 carried','0 generated','Missing counterpart · 1',
                  'Local matching','Export','Source lookup']:
            assert s in text, text
        p.click('#qualitySummary button:first-of-type')
        assert p.evaluate('index') == 1
        p.evaluate("rows[1].chunks[1] = [['Salut','']]")
        p.click('#quality')
        assert '2 bilingual' in p.inner_text('#qualitySummary')
        assert p.eval_on_selector('#trackCheck','d=> d.scrollWidth <= d.clientWidth')
        p.close()
        print('Quality report passed',width,height)
    browser.close()
