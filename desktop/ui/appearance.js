'use strict'

// Draft text comes from the same display projection used by every export.
// Keep reviewed rows in their original [English, French] order and palette.
const appearance = (() => {
  const dialog = document.getElementById('look'), form = document.getElementById('lookForm')
  const fields = Array.from(form.elements).filter(f => f.name)
  const key = 'replique.appearance.v1'
  const schemes = {
    bright:['#64FAFF','#FFE571','#FFA8DC','#A5FF89','#D9C5FF','#FFAF83','#96FFDA','#A6CDFF','#FFD0F4'],
    duo:['#8AD7FF','#FFDB68']
  }
  const read = () => Object.fromEntries(fields.map(f => [f.name,
    f.type === 'checkbox' ? f.checked : f.type === 'number' ? +f.value : f.value]))
  const defaults = read()
  function load(settings) {
    form.reset()
    for (const f of fields) {
      const v = settings?.[f.name]
      if (f.type === 'checkbox' && typeof v === 'boolean') f.checked = v
      if (f.type === 'number' && Number.isInteger(v) && v >= +f.min && v <= +f.max) f.value = v
      if (f.options && [...f.options].some(o => o.value === v)) f.value = v
    }
  }
  try { load(JSON.parse(localStorage.getItem(key))) } catch { form.reset() }
  let active = read()
  const same = (a,b) => JSON.stringify(a) === JSON.stringify(b)
  const first = s => s.layout.startsWith('en') ? 0 : 1
  function project(row, s) {
    const primary = first(s), secondary = 1-primary
    const top = row.chunks[primary], bottom = row.chunks[secondary]
    const scheme = schemes[s.scheme] || palette
    const colors = chunks => chunks.map(p => p[1]).filter(Boolean)
    const common = new Set(colors(bottom))
    const keys = [...new Set(colors(top))].filter(c => common.has(c))
    const selected = keys.slice(0,Math.min(s.limit,scheme.length))
    const mapping = new Map(selected.map((c,i) => [c, s.scheme === 'classic' && palette.includes(c) ? c : scheme[i]]))
    const paint = chunks => chunks.map(([text,c]) => [text,mapping.get(c) || ''])
    let second = bottom
    if (top.some(p => p[0].trim())) {
      if (s.layout.endsWith('Only')) second = []
      if (s.layout === 'hints') {
        // Never splice noncontiguous pieces or guess which fragments are safe.
        const groups = keys.map(c => bottom.filter(p => p[1] === c))
        const hint = row.reviewed && groups.find(group =>
          group.length === 1 && /\S+\s+\S+/.test(group[0][0]))
        second = hint || []
      }
    }
    return [paint(second),paint(top)]
  }
  function lineStyle(s, k) {
    const lang = (k ? first(s) : 1-first(s)) ? 'fr' : 'en'
    const dim = s.neutral === 'grey' || (!k && s.neutral === 'soft')
    return {lang,size:s[lang+'Size'],bold:s[lang+'Bold'],color:dim ? '#CBD0D6' : '#FFFFFF'}
  }
  function preview(row) {
    const box = $('lines')
    if (same(active,defaults)) return renderLines(box,row.chunks)
    const chunks = project(row,active)
    renderLines(box,chunks)
    for (const k of [1,0]) {
      const line = box.children[1-k], style = lineStyle(active,k)
      line.hidden = !chunks[k].some(p => p[0].trim())
      line.firstChild.textContent = style.lang.toUpperCase()
      line.lastChild.lang = style.lang
      line.lastChild.style.fontSize = style.size/57+'em'
      line.lastChild.style.fontWeight = style.bold ? '700' : '400'
      line.lastChild.style.color = style.color
    }
  }
  function exportData(source, format) {
    if (same(active,defaults)) return {rows:source}
    const data = {rows:source.map(r => ({start:r.start,end:r.end,chunks:project(r,active)}))}
    if (format === 'ass') {
      const {outline,sides,margin,position,box} = active
      data.appearance = {outline,sides,margin,position,box,lines:[0,1].map(k => lineStyle(active,k))}
    }
    return data
  }
  function paintDraft() {
    if (!form.checkValidity()) return
    const s = read(), box = $('lookPreview')
    const fromSave = $('exportDialog').open
    const format = fromSave ? val('exportFormat') : 'ass'
    const color = format === 'ass' || (format === 'srt' && $('srtColors').checked)
    const cues = project(rows[index] || {chunks:samples[index] || samples[0]},s)
    $('lookHint').hidden = s.layout !== 'hints' && !s.layout.endsWith('Only')
    $('lookFormat').textContent = format === 'ass'
      ? 'ASS keeps styling. SRT and WebVTT keep only visible lines and order. Optional SRT colors depend on player support.'
      : 'This preview shows the selected format. Size, weight and placement require ASS. SRT colors depend on player support.'
    box.replaceChildren()
    box.style.setProperty('--edge',(s.outline/2)+'px')
    box.style.padding = format === 'ass' ? s.margin/11+'px '+s.sides/6+'px' : '5px'
    box.classList.toggle('box',format === 'ass' && s.box)
    box.style.justifyContent = format === 'ass' && s.position === 'top' ? 'flex-start' : 'safe flex-end'
    for (const k of [1,0]) {
      const style = lineStyle(s,k)
      const line = document.createElement('div')
      line.lang = style.lang
      line.style.color = format === 'ass' ? style.color : 'white'
      if (format === 'ass') {
        line.style.fontSize = style.size/3.2+'px'
        line.style.fontWeight = style.bold ? '700' : '400'
      }
      for (const [text,c] of cues[k]) {
        const word = document.createElement('span')
        word.textContent = format === 'ass' ? text.replaceAll('\\','＼').replaceAll('{','｛').replaceAll('}','｝').replace(/[\r\n]/g,' ') : text.replace(/[\r\n]/g,' ')
        if (color && c) word.style.color = c
        line.append(word)
      }
      if (line.textContent.trim()) box.append(line)
    }
  }
  function open() {
    load(active)
    paintDraft()
    dialog.showModal()
    form.scrollTop = 0
  }
  for (const id of ['styleSettings','styleExport']) document.getElementById(id).onclick = open
  form.oninput = paintDraft
  document.getElementById('lookReset').onclick = () => { load(defaults); paintDraft() }
  form.onsubmit = event => {
    event.preventDefault()
    const next = read()
    dialog.close()
    if (same(active,next)) return
    active = next
    try { localStorage.setItem(key,JSON.stringify(active)) } catch { /* Session only. */ }
    if (rows.length) dest = ''
    if (!$('previewPage').hidden) showPreview()
  }
  return {preview,exportData,get settings() { return {...active} }}
})()
