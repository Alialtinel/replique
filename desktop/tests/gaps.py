from workflow import BRIDGE, PAGE, sync_playwright

fixture = BRIDGE.replace("count:0,chunks:[[[r.en,'']],[[r.fr,'']]]","count:0,missing:!r.fr,chunks:[[[r.en,'']],r.fr ? [[r.fr,'']] : []]").replace("case 'match_local':", '''
      case 'translate':
        window.request = data
        if(window.fail) throw 'Offline'
        return {...data.row,fr:'Bonjour'}
      case 'check': return true
      case 'match_local':
''').replace("fr:data.fr[i]?.text","fr:window.gap && !i ? null : data.fr[i]?.text")
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel='msedge')
    for width,height in [(560,480),(400,420)]:
        p = browser.new_page(viewport=dict(width=width,height=height),offline=True)
        p.set_default_timeout(3500)
        p.add_init_script(fixture)
        p.goto(PAGE)
        p.evaluate("drop('Paired.mp4')")
        p.wait_for_selector('#play')
        assert 'translate' not in p.evaluate('calls')
        p.click('#reset')
        p.evaluate("window.gap=true;drop('Gap.mp4')")
        p.wait_for_selector('#play')
        assert p.evaluate("rows[0].missing && !calls.includes('translate')")
        p.click('#edit')
        p.click('#fillGap')
        p.click('#confirm [value=cancel]')
        assert 'translate' not in p.evaluate('calls')
        p.evaluate('window.fail=true')
        p.click('#fillGap')
        p.click('#accept')
        p.wait_for_function("document.getElementById('warning').textContent==='Offline'")
        assert not p.input_value('#editFr')
        p.evaluate('window.fail=false')
        p.click('#fillGap')
        p.click('#accept')
        p.click('#apply')
        p.wait_for_selector('#editor',state='hidden')
        assert p.evaluate("rows[0].generated === 'fr' && !window.request.before.length && !window.request.after.length")
        p.click('#edit')
        p.click('#undoGap')
        p.click('#accept')
        p.wait_for_selector('#editor',state='hidden')
        assert p.evaluate("rows[0].missing && rows[0].chunks[0][0][0] === 'Wait'")
        p.reload()
        p.evaluate("load('en',[{text:'Wait',start:0,end:1000}],'file','Imported');showSources('fr')")
        p.click('#go')
        assert '1 line into French' in p.inner_text('#question')
        p.click('#accept')
        p.wait_for_selector('#exportDialog')
        assert p.evaluate("rows[0].generated === 'fr' && calls.filter(x=>x==='translate').length===1")
        p.close()
        print('Gap review passed',width,height)
    browser.close()
