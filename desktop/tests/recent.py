from workflow import BRIDGE, PAGE, sync_playwright

with sync_playwright() as pw:
    browser = pw.chromium.launch(channel="msedge")
    for width,height in [(560,480),(400,420)]:
        p = browser.new_page(viewport=dict(width=width,height=height),offline=True)
        p.set_default_timeout(3000)
        p.add_init_script(BRIDGE)
        p.goto(PAGE)
        p.click('#recent')
        assert 'No saved' in p.inner_text('#recentList')
        p.click('#recents [data-close]')
        p.evaluate('''async () => {
          load('en',[{}],'old.srt','Imported','old.srt')
          try { load('en',[],'bad.srt','Imported','bad.srt') } catch {}
          if (inputPaths.en !== 'old.srt') throw Error('Lost valid path')
          $('remove').click()
          await Promise.resolve()
          if (inputPaths.en) throw Error('Stale path')
          showPreview()
          for (const cut of ['short','extended','stream']) {
            video = cut === 'stream' ? '' : cut+'.mp4'
            titleChoice = {title:'Same', year:2000}
            dest = cut+'.ass'
            rememberResult()
          }
        }''')
        p.reload()
        p.click('#recent')
        assert p.locator('#recentList section').count() == 3
        assert p.get_by_text('VLC',exact=True).count() == 2
        assert p.eval_on_selector('#recents','d => d.scrollWidth <= d.clientWidth')
        p.locator('#recentList button').first.click()
        p.wait_for_function("document.querySelector('#recentMessage').textContent.includes('import')")
        p.get_by_text('Remove',exact=True).first.click()
        assert p.locator('#recentList section').count() == 2
        p.click('#clearRecent')
        p.uncheck('#remember')
        p.reload()
        p.click('#recent')
        assert 'History is off' in p.inner_text('#recentList')
        p.close()
        print('Recent results passed',width,height)
    browser.close()
