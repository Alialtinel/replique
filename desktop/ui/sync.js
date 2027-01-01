'use strict'

// Calibrate a finished bilingual timeline. Source tracks and the pairing result
// stay untouched. Each change is relative to the original integer milliseconds.
const {applyAudioTiming, audioSummary} = (() => {
  const dialog = $('syncDialog')
  const picker = $('syncPicker')
  // 23.976 is 24000/1001. Divide after multiplying to keep half-ms ties exact.
  const rates = {
    same:[1,1], 'ntsc-pal':[24000,25*1001], 'pal-ntsc':[25*1001,24000],
    'film-pal':[24,25], 'pal-film':[25,24],
    'ntsc-film':[1000,1001], 'film-ntsc':[1001,1000]
  }
  const stamp = t => clock(t)+'.'+String(t%1000).padStart(3,'0')
  const range = cue => stamp(cue.start)+' – '+stamp(cue.end)
  const dialogue = i => rows[i].chunks.map(side => side.map(c => c[0]).join('')).filter(Boolean).join(' · ')
  let original, first, second, inspect

  function delayMs() {
    const text = val('syncDelay').trim().replace(',','.').replace(/^−/,'-')
    if (!/^[+-]?(?:\d+(?:\.\d{1,3})?|\.\d{1,3})$/.test(text)) {
      throw new Error('Use up to three decimals, such as −1.25.')
    }
    return Math.round(Number(text)*1000)
  }
  function playerTime(field) {
    const text = val(field).trim()
    const match = /^(?:(\d{1,2}):)?(\d{1,2}):([0-5]\d)(?:[.,](\d{1,3}))?$/.exec(text)
    if (!match || +match[2] > 59) throw new Error('Use m:ss or h:mm:ss, such as 1:05.250.')
    const [,h='0',m,s,ms=''] = match
    return (+h*3600 + +m*60 + +s)*1000 + Number(ms.padEnd(3,'0'))
  }
  function fixed(rate, delay) {
    const [source,target] = rates[rate]
    return t => Math.round(t*source/target)+delay
  }
  function transform() {
    const mode = val('syncMode')
    if (mode === 'manual') return fixed(val('syncRate'), delayMs())
    const x = original[first].start, y = playerTime('syncFirstTime')
    if (mode === 'one') return t => y+(t-x)
    if (second == null || original[second].start <= x) throw new Error('Choose a second line that starts later.')
    const end = playerTime('syncSecondTime')
    if (end <= y) throw new Error('The second player time must be later.')
    const span = original[second].start-x
    return t => y+Math.round((t-x)*(end-y)/span)
  }
  function calculate(source, adjust) {
    return source.map(({start,end},i) => {
      const a = adjust(start), b = adjust(end)
      if (a < 0) throw new Error('Line '+(i+1)+' would start before zero. Adjust timing.')
      if (b > 360000000) throw new Error('Line '+(i+1)+' would end after 100 hours.')
      if (!(b > a)) throw new Error('Line '+(i+1)+' would be too short. Adjust timing.')
      return {start:a,end:b}
    })
  }
  function showLine(id, i, prefix) {
    const b = $(id)
    b.textContent = b.title = i == null ? 'Choose later line…' : prefix+(i+1)+' · '+dialogue(i)
  }
  function previewTiming() {
    const mode = val('syncMode')
    $('syncManual').hidden = mode !== 'manual'
    $('syncAnchors').hidden = mode === 'manual'
    $('syncSecondRow').hidden = mode !== 'two'
    $('syncSecondTime').disabled = second == null
    $('syncTip').textContent = mode === 'two' ? 'Use lines far apart. For different cuts, try another release.'
      : 'Enter the time when this line starts in your player.'
    showLine('syncFirst',first,'#')
    showLine('syncSecond',second,'#')
    showLine('syncInspect',inspect,'Preview line ')
    $('syncBefore').textContent = range(original[inspect])
    $('syncApply').disabled = true
    $('syncAfter').textContent = '—'
    $('syncError').textContent = ''
    if (mode !== 'manual' && !val('syncFirstTime').trim()) return
    if (mode === 'two' && second != null && !val('syncSecondTime').trim()) return
    try {
      const adjusted = calculate(original, transform())
      $('syncAfter').textContent = range(adjusted[inspect])
      $('syncApply').disabled = false
      return adjusted
    } catch (e) {
      $('syncError').textContent = e.message
    }
  }
  function populate(options = {}) {
    inspect = index
    first = options.first ?? index
    second = options.second
    $('syncMode').value = options.mode ?? 'manual'
    $('syncDelay').value = options.delay ?? '0'
    $('syncRate').value = options.rate ?? 'same'
    $('syncFirstTime').value = options.firstTime ?? ''
    $('syncSecondTime').value = options.secondTime ?? ''
    previewTiming()
  }
  function open() {
    original = resultCheck.sync?.original ?? rows.map(({start,end}) => ({start,end}))
    populate(resultCheck.sync)
    dialog.showModal()
  }
  function applyAudioTiming(audio) {
    // Run once on completed results, never on source tracks or resumable batches.
    const before = rows.map(({start,end}) => ({start,end}))
    const adjusted = calculate(before, fixed(audio.rate, audio.offset))
    resultCheck.sync = {original:before, changed:true, automatic:true, rate:audio.rate, delay:String(audio.offset/1000)}
    adjusted.forEach((time,i) => Object.assign(rows[i], time))
  }
  function audioSummary({audio, sync}) {
    if (sync?.automatic) {
      const rate = [...$('syncRate').options].find(o => o.value === audio.rate).text
      const changes = []
      if (audio.rate !== 'same') changes.push(rate)
      if (audio.offset) changes.push(Math.abs(audio.offset)/1000+' s '+(audio.offset > 0 ? 'later' : 'earlier'))
      return 'Speech check adjusted both languages ('+changes.join(', ')+'). Use Synced… to adjust or reset timing.'
    }
    if (sync?.changed) return 'Manual timing applied to both languages.'
    return ({
      adjusted:'Automatic speech adjustment reset. Original timing restored.',
      aligned:'Speech samples agree with the subtitle timing.',
      short:'Too little dialogue or video for a speech check.',
      unavailable:'Audio check unavailable. Timing kept. Use Sync… to adjust it manually.',
      range:'A speech adjustment would move a line outside the video. Timing kept.',
      inconsistent:'Timing differs across the video. Check for a different cut. Timing kept.',
      weak:'No clear match to speech. Timing kept. Use Sync… for manual adjustments.'
    })[audio.status]
  }
  on('syncOpen', open)
  on('syncExport', open)
  on('syncReset', () => populate())
  dialog.oninput = previewTiming
  dialog.onclose = () => {
    if (dialog.open) return
    original = null
    for (const id of ['syncFirst','syncSecond','syncInspect']) $(id).textContent = $(id).title = ''
  }
  function nudge(delta) {
    try { $('syncDelay').value = String((delayMs()+delta)/1000) }
    catch { $('syncDelay').focus() }
    previewTiming()
  }
  on('syncEarlier', () => nudge(-100))
  on('syncLater', () => nudge(100))
  on('syncApply', () => {
    const adjusted = previewTiming()
    if (!adjusted) return
    const unchanged = adjusted.every((c,i) => c.start === rows[i].start && c.end === rows[i].end)
    if (unchanged && resultCheck.sync?.automatic) {
      dialog.close()
      return
    }
    resultCheck.sync = {
      original, first, second, mode:val('syncMode'), delay:val('syncDelay'), rate:val('syncRate'),
      firstTime:val('syncFirstTime'), secondTime:val('syncSecondTime'),
      changed:adjusted.some((c,i) => c.start !== original[i].start || c.end !== original[i].end)
    }
    adjusted.forEach(({start,end},i) => {
      if (rows[i].start !== start || rows[i].end !== end) dest = ''
      Object.assign(rows[i], {start,end})
    })
    dialog.close()
    showPreview()
  })

  // Search the reviewed text in either language, including accent-free queries.
  function fold(s) { return s.normalize('NFD').replace(/\p{Mark}/gu,'').toLowerCase() }
  function chooseLine(target) {
    const choices = $('syncChoices')
    const search = $('syncSearch')
    const lines = rows.map((_,i) => dialogue(i))
    const keys = lines.map(fold)
    function select(i) {
      inspect = i
      if (target === 'first' && first !== i) {
        first = i
        $('syncFirstTime').value = ''
      } else if (target === 'second' && second !== i) {
        second = i
        $('syncSecondTime').value = ''
      }
      picker.close()
      previewTiming()
      if (target !== 'inspect') $(target === 'first' ? 'syncFirstTime' : 'syncSecondTime').focus()
    }
    function filter() {
      const query = fold(search.value.trim())
      const matches = []
      keys.forEach((key,i) => {
        if (String(i+1) === query) matches.unshift(i)
        else if (key.includes(query)) matches.push(i)
      })
      choices.replaceChildren()
      choices.scrollTop = 0
      if (!matches.length) choices.textContent = 'No matching dialogue.'
      function more() {
        for (const i of matches.splice(0,40)) {
          const item = document.createElement('button'), meta = document.createElement('small')
          meta.textContent = 'Line '+(i+1)+' · '+stamp(original[i].start)
          item.append(meta,lines[i])
          item.onclick = () => select(i)
          choices.append(item)
        }
        if (matches.length) {
          const next = document.createElement('button')
          next.textContent = 'Show more lines'
          next.onclick = () => { next.remove(); more() }
          choices.append(next)
        }
      }
      more()
    }
    search.value = ''
    search.oninput = filter
    picker.onclose = () => {
      if (picker.open) return
      picker.onclose = null
      search.value = ''
      search.oninput = null
      choices.replaceChildren()
    }
    filter()
    picker.showModal()
  }
  on('syncInspect', () => chooseLine('inspect'))
  on('syncFirst', () => chooseLine('first'))
  on('syncSecond', () => chooseLine('second'))
  return {applyAudioTiming, audioSummary}
})()
