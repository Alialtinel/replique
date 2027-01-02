from workflow import BRIDGE,PAGE,sync_playwright

with sync_playwright() as pw:
    browser = pw.chromium.launch(channel='msedge')
    for w,h in [(560,480),(400,420)]:
        p = browser.new_page(viewport=dict(width=w,height=h),offline=True)
        p.set_default_timeout(3000)
        p.add_init_script(BRIDGE)
        p.goto(PAGE)
        p.evaluate('''() => {
          titleChoice = {title:'Example',id:7,year:1970,kind:'movie'}
          window.hold=true
          void obtain()
        }''')
        p.wait_for_function('!!window.finishStep')
        assert '1970' in p.inner_text('#identitySummary')
        p.evaluate('finishStep()')
        p.wait_for_selector('#exportDialog')
        p.click('#exportDialog [data-close]')
        assert '1970' in p.inner_text('#identitySummary')
        p.evaluate('''() => {
          titleChoice = {title:'Example',year:2020}
          showPreview()
        }''')
        assert '1970' in p.inner_text('#identitySummary')
        p.evaluate('''() => {
          resultCheck.identity = {title:'Example '.repeat(30),year:2020,kind:'series',
            season:3,episode:5,poster:'https://s9.osdb.link/features/1/2.jpg'}
          showPreview()
        }''')
        assert '2020 · S3 E5' in p.inner_text('#identitySummary')
        assert p.evaluate('document.body.scrollWidth <= innerWidth')
        p.wait_for_selector('#identityArt',state='hidden')
        p.click('#identitySummary')
        p.wait_for_selector('#titles')
        p.close()
        print('Identity passed',w,h)
    browser.close()
