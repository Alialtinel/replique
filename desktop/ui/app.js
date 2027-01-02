'use strict'

const $ = id => document.getElementById(id)
const val = id => $(id).value
const nameOf = path => path.split(/[\\/]/).pop()
const langs = { en: 'English', fr: 'French' }
const other = lang => lang === 'en' ? 'fr' : 'en'
const palette = ['#6EE7FF','#FFCF70','#FF97BD','#8CF2AE','#C5A8FF','#FF9868','#E0F36C','#76A9FF','#F8BFFF']
const samples = [
  [[['I','#80ebda'],[' miss','#ffce82'],[' you','#fca8c6'],['.','']],
   [['Tu','#fca8c6'],[' me','#80ebda'],[' manques','#ffce82'],['.','']]],
  [[['I’m','#80ebda'],[' not','#ffce82'],[' ready','#fca8c6'],['.','']],
   [['Je','#80ebda'],[' ne','#ffce82'],[' suis','#80ebda'],[' pas','#ffce82'],[' prêt','#fca8c6'],['.','']]],
  [[['It’s raining cats and dogs','#80ebda'],[' outside','#ffce82'],['.','']],
   [['Dehors','#ffce82'],[', ',''],['il pleut des cordes','#80ebda'],['.','']]]
]

let video = '', duration = null, tracks = [], selected = 'en', titleChoice = null
let sources = { en: [], fr: [] }, names = { en: '', fr: '' }
let inputPaths = {}
let origins = {}, rejected = [], resultCheck = null
const manualTracks = new Set()
let rows = [], dest = '', index = 0, savedSettings = ''
let savedFormat = 'ass'
let busy = false, stopping = false, editing = false
let completed = [], signature = '', revision = 0, pendingAudio = null
let resultProviders = ''
let navigation = 0

async function call(op, data = {}) {
  try { return await window.__TAURI__.core.invoke('run', {op, data}) }
  catch (e) { throw new Error(String(e)) }
}
function message(text = '') {
  $('status').textContent = text
  $('status').hidden = !text
  $('status').className = 'error'
}
function on(id, fn) {
  $(id).addEventListener('click', async () => {
    try { await fn() } catch (e) { message(e.message) }
  })
}
function ask(title, text, yes) {
  const dialog = $('confirm')
  $('confirmTitle').textContent = title
  $('question').textContent = text
  $('accept').textContent = yes
  dialog.returnValue = 'cancel'
  dialog.showModal()
  return new Promise(resolve => dialog.addEventListener('close',
    () => resolve(dialog.returnValue === 'yes'), {once:true}))
}
function page(id) {
  navigation++
  message()
  for (const panel of document.querySelectorAll('.page')) panel.hidden = panel.id !== id
  const home = id === 'previewPage' && !rows.length
  $('resume').hidden = !home || !(video || titleChoice || sources.en.length || sources.fr.length)
  $('resume').title = $('movie').textContent
  $('reset').hidden = id === 'processing' || home
  $('settings').hidden = id === 'processing'
  window.scrollTo(0, 0)
}
function label(id, text) {
  $(id).textContent = text
  $(id).title = text
}
function currentSettings() {
  if (val('m0') === 'plain') return {method:'plain'}
  const method = val('method')
  return method === 'model' ? {method, minScore:$('minScore').valueAsNumber, grouping:val('grouping')} : {method}
}
function clearProgress() {
  revision++
  completed = []
  pendingAudio = null
  signature = ''
}
function hasBoth() { return sources.en.length > 0 && sources.fr.length > 0 }
function missing() { return sources.en.length ? 'fr' : 'en' }
function canLeave() {
  return !(completed.length || (rows.length && !dest) || (manualTracks.size && revision !== resultCheck?.revision)) ||
    ask('Start over?', 'This will discard unsaved changes, track selections and unfinished work.', 'Start over')
}
function canRestart() {
  return !completed.length || ask('Restart generation?',
    'Changing inputs will discard '+completed.length+' completed lines. You can keep the current settings to resume.', 'Restart')
}
function clearVideo() {
  video = dest = savedSettings = resultProviders = ''
  tracks = []; duration = null; rows = []; index = 0; selected = 'en'
  sources = {en:[],fr:[]}; names = {en:'',fr:''}
  inputPaths = {}
  origins = {}; rejected = []; resultCheck = null; titleChoice = null
  manualTracks.clear()
  $('query').value = ''
  $('titleText').value = ''
  resetResults()
  editing = false
  clearProgress()
}
on('reset', async () => {
  if (await canLeave()) {
    clearVideo()
    showPreview()
  }
})

// Keep preview text and timing independent of what the user is changing in Sources.
function showPreview() {
  page('previewPage')
  const result = rows.length > 0
  $('previewPage').classList.toggle('result', result)
  $('ready').hidden = $('seek').hidden = $('output').hidden = !result
  $('legend').hidden = $('home').hidden = result
  $('readyTitle').textContent = dest ? 'Subtitles ready' : 'Ready to save'
  label('filename', dest ? nameOf(dest) : video ? nameOf(video) : 'English + French')
  $('play').hidden = !dest || !video
  $('reveal').hidden = !dest
  $('save').hidden = !!dest
  $('copy').hidden = !dest
  $('flag').hidden = !rows.some(r => r.flagged || r.missing)
  if (result) {
    $('syncOpen').hidden = $('syncExport').hidden = false
    $('syncOpen').textContent = $('syncExport').textContent = resultCheck.sync?.changed ? 'Synced…' : 'Sync…'
    const stats = resultCheck.stats
    const limited = stats?.short || stats?.limited
    const audio = resultCheck.audio?.status
    const warning = audio && !['aligned','adjusted','short'].includes(audio) && !resultCheck.sync?.changed
    $('quality').classList.toggle('warning', !!(limited || warning))
    $('quality').textContent = warning ? 'Check audio' : limited ? 'Limited check'
      : resultCheck.sync?.automatic ? 'Audio synced'
      : stats && (stats.offset || stats.scale !== 1) ? 'Timing fixed' : 'Track check'
  }
  preview(index)
}
const clock = t => [Math.floor(t/3600000), Math.floor(t/60000)%60, Math.floor(t/1000)%60]
  .map(n => String(n).padStart(2,'0')).join(':')
function fitText() {
  const box = $('lines')
  if (!box.clientHeight) return
  for (let size = 34; size >= 13; size--) {
    box.style.fontSize = size+'px'
    if (box.scrollHeight <= box.clientHeight) break
  }
}
function renderLines(box, chunks) {
  box.replaceChildren()
  for (const k of [1,0]) {
    const line = document.createElement('div'), words = document.createElement('div')
    line.className = 'row'
    words.lang = k ? 'fr' : 'en'
    const tag = document.createElement('small')
    tag.textContent = k ? 'FR' : 'EN'
    for (const [text,color] of chunks[k]) {
      const word = document.createElement('span')
      word.textContent = text
      if (color) { word.style.color = color; word.dataset.color = color }
      words.append(word)
    }
    if (!words.textContent) words.textContent = '—'
    line.append(tag,words)
    box.append(line)
  }
  box.scrollTop = 0
}
function preview(i) {
  const total = rows.length || samples.length
  index = (i + total) % total
  const r = rows[index], chunks = r ? r.chunks : samples[index]
  const plainCopy = dest && (savedFormat === 'srt' || savedFormat === 'vtt')
  const heading = plainCopy ? 'Match preview' : 'Subtitle preview'
  $('badge').textContent = r ? heading+' · '+(index+1)+' / '+total : 'Sample subtitles'
  $('seek').max = total-1
  $('seek').value = index
  renderLines($('lines'), chunks)
  fitText()
  if (!r) return
  $('time').textContent = clock(r.start)+' – '+clock(r.end)
  const gaps = rows.filter(row => row.missing).length
  $('match').textContent = savedSettings !== JSON.stringify(currentSettings())
    ? 'Use Change subtitles to apply new settings.'
    : r.generated ? 'Machine translation · Review to edit or remove'
    : r.missing ? langs[r.missingLanguage || 'fr']+' missing · Review before translating'
    : gaps ? gaps+' lines missing a counterpart'
    : r.flagged ? 'Review this line · No confirmed matches'
    : dest && savedFormat === 'srt' ? 'Saved · Plain SRT'
    : dest && savedFormat === 'vtt' ? 'Saved · Plain WebVTT'
    : dest && savedFormat === 'srt-color' ? 'Saved · SRT with color tags'
    : dest ? 'Saved · '+(r.count || 0)+' color '+(r.count === 1 ? 'group' : 'groups')+' on this line' : 'Save a copy to keep your changes.'
}
$('lines').addEventListener('pointerover', e => {
  const color = e.target.dataset.color
  for (const w of $('lines').querySelectorAll('[data-color]')) {
    w.classList.toggle('paired', !!color && w.dataset.color === color)
    w.classList.toggle('dimmed', !!color && w.dataset.color !== color)
  }
})
$('lines').onpointerleave = () => {
  for (const w of $('lines').querySelectorAll('span')) w.classList.remove('paired','dimmed')
}
window.addEventListener('resize', fitText)
$('seek').oninput = () => preview(+val('seek'))
on('prev', () => preview(index-1))
on('next', () => preview(index+1))
on('flag', () => {
  for (let n=1; n<=rows.length; n++) {
    const j = (index+n)%rows.length
    if (rows[j].flagged || rows[j].missing) return preview(j)
  }
})

function describeTracks(generated) {
  return ['en','fr'].map(k => langs[k]+' · '+(sources[k].length
    ? origins[k]+' · '+names[k]+' ('+sources[k].length+(sources[k].length === 1 ? ' cue)' : ' cues)')
    : generated ? 'Generated translation' : 'No track selected')).join('\n')
}
function showCheck(report) {
  const {stats, info, skipped} = report
  $('qualityTitle').textContent = report === resultCheck ? 'Track check' : 'Skipped tracks'
  $('trackInfo').textContent = info
  const timing = []
  if (report === resultCheck) {
    const gaps = rows.filter(r=>r.missing).length
    if (gaps) timing.push(gaps+' of '+rows.length+' lines lack French. Use Next flagged to review.')
    if (!stats) timing.push('One source track. No second track to compare.')
    else if (stats.short) timing.push('Too few cues to check dialogue or correct timing between tracks.')
    else {
      if (stats.limited) timing.push('Limited dialogue evidence. Check the preview before playback.')
      const corrections = []
      if (stats.scale !== 1) corrections.push('×'+stats.scale.toFixed(5))
      if (stats.offset) corrections.push((stats.offset > 0 ? '+' : '')+stats.offset+' ms')
      timing.push(corrections.length ? 'French timing adjusted ('+corrections.join(', ')+') to match English.' : 'English and French already matched each other in time.')
    }
  }
  if (report.audio) timing.push(audioSummary(report))
  else if (report.sync?.changed) timing.push('Stream timing adjusted separately for both languages.')
  $('timingInfo').textContent = timing.join(' ')
  const evidence = []
  if (video) evidence.push(duration >= 90000 ? 'Video duration checked ('+clock(duration)+').' :
    duration ? 'Short video. Duration check skipped.' : 'Video duration unavailable.')
  if (stats && !stats.short) {
    evidence.push(Math.round(100*stats.timing)+'% timing agreement. '+stats.hits+' of '+stats.samples+
      ' sampled lines share words or translations, versus '+stats.control+' out of sync. '+stats.shared+
      ' possible shared '+(stats.shared === 1 ? 'name.' : 'names.')+' These checks cannot verify every line.')
  }
  if (!video) evidence.push('No video to check against. Streaming editions may have different timing.')
  $('evidence').textContent = evidence.join(' ')
  $('rejections').hidden = !skipped.length
  $('rejections').open = report !== resultCheck
  $('rejectionCount').textContent = skipped.length+' skipped during automatic search'
  $('reasons').replaceChildren(...skipped.map(item => {
    const p = document.createElement('p')
    p.textContent = [langs[item.lang],item.source,item.name].filter(Boolean).join(' · ')+'\n'+item.reason
    return p
  }))
  $('replace').hidden = report !== resultCheck
  $('trackCheck').showModal()
  $('trackCheck').scrollTop = 0
}
on('quality', () => showCheck(resultCheck))
on('skipped', () => showCheck({info:describeTracks(false),skipped:rejected}))
on('replace', () => { $('trackCheck').close(); $('change').click() })

// A track is replaced only once the requested file has been read successfully.
function load(lang, cues, name, origin, path = '') {
  if (!cues?.length) throw new Error('The subtitle track is empty.')
  inputPaths[lang] = path
  sources[lang] = cues
  names[lang] = name
  origins[lang] = origin
  clearProgress()
}
// Keep the latest result attached to its own inputs. Navigating back never
// pairs, translates or exports again, even after manual edits or timing changes.
function providerSettings(method) {
  if (method === 'plain' || (hasBoth() && method !== 'llm')) return ''
  const stages = method === 'llm' ? [0,1,2] : [0,2]
  return JSON.stringify(stages.map(i => {
    const {mode,url,model,json} = provider(i)
    return [mode,url,model,json]
  }))
}
function currentResult(settings) {
  return rows.length && resultCheck.revision === revision && savedSettings === JSON.stringify(settings)
    && resultProviders === providerSettings(settings.method)
}
function updateSourceAction() {
  $('go').hidden = (!sources.en.length && !sources.fr.length) || !!currentResult(currentSettings())
  $('go').classList.toggle('primary',hasBoth() || !!completed.length)
  $('go').textContent = completed.length ? 'Resume generation' : hasBoth()
    ? 'Generate subtitles' : 'Generate '+langs[missing()]+' translation'
}
$('config').addEventListener('close', () => {
  if (!$('sources').hidden) updateSourceAction()
})
function showSources(lang = missing(), problem = '') {
  selected = lang
  page('sources')
  label('movie', titleChoice ? titleLabel(titleChoice) : video ? nameOf(video) : 'Subtitle files')
  $('chooseTitle').textContent = titleChoice ? 'Change title' : 'Find by title'
  $('chooseTitle').hidden = manualTracks.size === 2
  $('back').querySelector('span').textContent = rows.length ? 'Back to result' : 'Back'
  $('skipped').hidden = !rejected.length
  for (const k of ['en','fr']) {
    const found = !!sources[k].length, button = $(k)
    button.classList.toggle('found',found)
    button.setAttribute('aria-pressed',String(k === lang))
    button.querySelector('span').textContent = found ? origins[k]+' · '+names[k] : 'No track selected'
    button.title = found ? origins[k]+' · '+names[k]+' · '+sources[k].length+' cues' : 'Choose '+langs[k]+' subtitles'
  }
  $('issue').className = problem ? 'error' : 'muted'
  $('issue').textContent = problem.replace(/\b(en|fr) (?=release|track)/gi, k=>langs[k.trim().toLowerCase()]+' ') || (hasBoth() ? 'Select a language to change its subtitle track.'
    : sources.en.length || sources.fr.length ? langs[missing()]+' subtitles needed. The other track is ready.'
    : 'Choose a language to import or find subtitles.')
  $('remove').hidden = !sources[lang].length
  $('trackTitle').textContent = (sources[lang].length ? 'Replace ' : 'Add ')+langs[lang]+' subtitles'
  $('import').textContent = 'Import '+langs[lang]+' .srt'
  $('import').classList.toggle('primary',!sources[lang].length)
  $('embedded').hidden = !tracks.length
  $('retry').hidden = !(video || titleChoice) || hasBoth()
  updateSourceAction()
}
for (const k of ['en','fr']) on(k, () => showSources(k))
on('manual', () => showSources(selected))
on('resume', () => { page('sources'); updateSourceAction() })
on('change', () => { editing = true; showSources(selected) })
on('back', showPreview)
on('remove', async () => {
  if (!await canRestart()) return
  manualTracks.delete(selected)
  delete inputPaths[selected]
  sources[selected] = []
  names[selected] = ''
  clearProgress()
  showSources(selected)
})
async function acceptTrack(k,cues,name,origin = 'OpenSubtitles',path = '') {
  if (!await canRestart()) return
  load(k,cues,name,origin,path)
  manualTracks.add(k)
  selected = k
  if (video && !editing && hasBoth()) return generate()
  showSources(hasBoth() ? k : missing())
}
async function importSrt(k,path) {
  if (!path) return
  const version = navigation
  const cues = await call('srt',{path})
  if (version === navigation && !busy) await acceptTrack(k,cues,nameOf(path),'Imported',path)
}
on('import',async () => importSrt(selected,await call('pick',{kind:selected})))
on('extract', async () => {
  const k = selected, track = +val('track'), version = navigation
  $('extract').disabled = true
  try {
    const cues = await call('media',{path:video,track})
    if (version !== navigation || busy) return
    await acceptTrack(k,cues,$('track').selectedOptions[0].text,'Embedded')
  } finally { $('extract').disabled = false }
})

function stage(n, text, step, total) {
  for (const [i,li] of [...$('stages').children].entries()) {
    li.className = i < n ? 'finished' : i === n ? 'active' : ''
  }
  $('stage').textContent = text
  if (total) {
    $('progress').max = total
    $('progress').value = step
  } else $('progress').removeAttribute('value')
}
function startWork(n, text) {
  busy = true; stopping = false
  $('stages').children[2].textContent = 'Match words and phrases'
  $('stop').disabled = false
  $('stop').textContent = 'Cancel'
  label('workingFile', titleChoice ? titleLabel(titleChoice) : video ? nameOf(video) : 'English + French')
  page('processing')
  stage(n,text)
}
function checkStop() {
  if (stopping) throw new Error(completed.length ? completed.length+' cues complete. Resume when ready.' : 'Stopped.')
}
on('stop', () => {
  stopping = true
  $('stop').disabled = true
  $('stop').textContent = 'Stopping after this step…'
})
async function obtain() {
  if (busy || (!video && !titleChoice)) return
  startWork(0,video ? 'Checking this folder and embedded tracks…' : 'Looking for subtitles…')
  try {
    tracks = video ? await call('media',{path:video}).catch(() => []) : []
    $('track').replaceChildren(...tracks.map(t=>new Option(t.label,t.id)))
    checkStop()
    stage(0,'Looking for '+(sources.en.length ? 'French' : sources.fr.length ? 'English' : 'English and French')+' subtitles…')
    const found = await call('auto',{path:video,tracks,choice:titleChoice,...sources})
    if (found.choice) titleChoice = found.choice
    duration = found.duration
    rejected = found.rejected || []
    $('query').value = found.title
    // Some early returns include the supplied track as "Imported". Keep its original name.
    if (['en','fr'].some(k => !sources[k].length && found[k]?.cues?.length) && !await canRestart()) {
      showSources(selected)
      return
    }
    for (const k of ['en','fr']) {
      if (!sources[k].length && found[k]?.cues?.length) load(k,found[k].cues,found[k].name,found[k].source || 'Automatic')
    }
    checkStop()
    if (!hasBoth()) {
      const issues = [...new Set([found.message,found.en?.error,found.fr?.error].filter(Boolean))]
      const reason = rejected.find(r => !sources[r.lang].length)
      if (reason) issues.unshift(langs[reason.lang]+' · '+reason.source+' · '+reason.reason)
      showSources(missing(),issues.join(' ') || 'No suitable subtitle track found. Choose another source.')
      if (found.identify && !titleChoice) openTitles(found.title,found.message || 'Check the title or try an IMDb link.')
      return
    }
  } catch (e) {
    showSources(missing(),e.message)
    return
  } finally { busy = false }
  // A replacement release is a draft until the user chooses to regenerate.
  if (rows.length) showSources(selected)
  else await generate()
}
async function openVideo(path) {
  if (!path || busy) return
  if (path === video) return rows.length ? showPreview() : showSources(selected)
  if (!await canLeave()) return
  clearVideo()
  video = path
  $('query').value = nameOf(video).replace(/\.[^.]+$/,'')
  await obtain()
}
on('retry',obtain)
on('video',async () => openVideo(await call('pick',{kind:'video'})))
let dropPath = ''
for (const k of ['En','Fr']) on('drop'+k,async () => {
  $('dropped').close()
  await importSrt(k.toLowerCase(),dropPath)
})
window.__TAURI__.event.listen('replique-drop',async ({payload:path})=>{
  if (busy || $('extract').disabled || document.querySelector('dialog[open]')) return
  try {
    if (/\.srt$/i.test(path)) {
      if (rows.length) editing = true
      dropPath = path
      $('dropname').textContent = nameOf(path)
      $('dropped').showModal()
    } else if (/\.(mp4|mkv|avi|mov|webm|m4v|ts)$/i.test(path)) await openVideo(path)
    else message('Drop a video or .srt file.')
  } catch (e) { message(e.message) }
})

async function generate() {
  if (busy) return
  const settings = currentSettings()
  if (currentResult(settings)) return showPreview()
  const local = ['model','dictionary'].includes(settings.method)
  const plain = settings.method === 'plain'
  const dual = hasBoth()
  const [translator, aligner, checker] = [0,1,2].map(provider)
  const providers = local ? [translator,checker] : [translator,aligner,checker]
  if (settings.method === 'model' && !$('minScore').checkValidity()) {
    showSources(selected,'Choose a score between 0 and 1 in Settings.')
    return
  }
  if (plain && !dual) {
    showSources(selected,'Choose a translation provider in Settings or supply both tracks.')
    return
  }
  if (!plain && (!local || !dual)) {
    if (providers.some(p => p.mode === 'cloud' && !p.key || p.mode !== 'local' && (!p.url || !p.model))) {
      showSources(selected,'Finish configuring your model provider in Settings, then generate again.')
      $('advanced').open = true
      $('config').showModal()
      return
    }
    const remote = providers.some(p=>p.mode === 'cloud' || p.mode === 'custom' ||
      (p.mode === 'ollama' && !/^https?:\/\/(localhost|127\.0\.0\.1|\[::1\])(:\d+)?\//i.test(p.url)))
    if (!dual || remote) {
      const remaining = sources[other(missing())].length-completed.length
      const plan = dual ? '' : remaining+(remaining === 1 ? ' line' : ' lines')+' into '+
        langs[missing()]+' with '+[translator.mode,translator.model].filter(Boolean).join(' ') +
        '. Import an existing track or retry lookup first if available. '
      const text = plan + (remote ? 'Your configured providers will receive subtitle text and may charge per request. ' : '')+
        'Processing the full subtitle track can take hours. You can pause and resume in this window.'
      const ok = await ask(dual ? 'Use the language model?' : 'Generate '+langs[missing()]+' translation?',text,'Continue')
      if (!ok) { showSources(selected); return }
    }
  }
  if (rows.length && !dest && !await ask('Regenerate subtitles?', 'This will replace the unsaved preview.', 'Regenerate')) {
    showPreview()
    return
  }
  const providerConfig = providerSettings(settings.method)
  const sig = JSON.stringify([revision,settings,providerConfig])
  if (sig !== signature && !await canRestart()) return
  if (sig !== signature) { completed = []; pendingAudio = null; signature = sig }
  startWork(1,'Checking track length and timing…')
  try {
    const {rows:paired,validation} = await call('pair',{...sources,duration})
    checkStop()
    if (!paired.length) throw new Error('Import at least one subtitle track.')
    if (video && !pendingAudio) {
      stage(1,'Checking subtitle timing against speech…')
      pendingAudio = await call('audio_sync',{path:video,duration,rows:paired.map(({start,end}) => ({start,end}))})
        .catch(() => ({status:'unavailable'}))
      checkStop()
    }
    $('stages').children[2].textContent = plain ? 'Combine the tracks' : dual ? 'Match words and phrases' : 'Translate and match phrases'
    $('stop').textContent = 'Pause'
    while (completed.length < paired.length) {
      checkStop()
      const i = completed.length
      const update = text => stage(2,text+' · '+(i+1)+' / '+paired.length,i,paired.length)
      if (local && dual) {
        update('Matching locally')
        const batch = paired.slice(i,i+200)
        completed.push(...await call('match_local',{...settings,rows:batch}))
        continue
      }
      let row = paired[i], result
      if (dual && !row.fr) {
        // An unmatched interval can be intentional or a timing mismatch.
        result = {start:row.start,end:row.end,chunks:[[[row.en,'']],[]],count:0,missing:true}
      } else if (plain) {
        update('Combining tracks')
        result = await call('review',row)
      } else {
        const context = {before:paired.slice(Math.max(0,i-2),i),after:paired.slice(i+1,i+3)}
        if (!row.en || !row.fr) {
          update('Translating dialogue')
          row = await call('translate',{...translator,...context,row})
          checkStop()
        }
        update('Checking translation')
        if (!await call('check',{...checker,...context,row})) {
          result = await call('review',row)
          result.flagged = true
          result.failedCheck = true
        } else if (local) {
          result = (await call('match_local',{...settings,rows:[row]}))[0]
        } else {
          update('Matching words and phrases')
          const groups = await call('align',{...aligner,row})
          checkStop()
          update('Checking matches')
          result = await call('verify',{...checker,row,groups})
        }
      }
      if (row !== paired[i]) result.generated = paired[i].fr ? 'en' : 'fr'
      completed.push(result)
    }
    checkStop()
    $('stop').disabled = true
    const autoSave = video && val('location') === 'auto'
    stage(3,autoSave ? 'Writing the .ass file…' : 'Preparing the preview…')
    rows = completed
    // Keep diagnostics tied to this preview even if replacement fails or is canceled.
    resultCheck = {stats:validation, info:describeTracks(true), skipped:rejected, revision, audio:pendingAudio}
    if (pendingAudio?.status === 'adjusted') applyAudioTiming(pendingAudio)
    pendingAudio = null
    resultProviders = providerConfig
    completed = []
    signature = ''
    dest = ''
    savedSettings = JSON.stringify(settings)
    index = 0
    editing = true
    savedFormat = video ? 'ass' : 'srt'
    if (!autoSave) {
      showPreview()
      saveAs()
      return
    }
    try {
      dest = await call('export',{rows,path:video,format:'ass'}) || ''
      if (dest) rememberResult()
      showPreview()
    } catch (e) {
      showPreview()
      message(e.message+' Use Save as… to choose another location.')
    }
  } catch (e) {
    showSources(dual ? selected : missing(),e.message)
  } finally { busy = false }
}
on('go',generate)

function updateExport() {
  const format = val('exportFormat')
  $('srtOption').hidden = format !== 'srt'
  $('exportHint').textContent = {
    srt: $('srtColors').checked
      ? 'Color support depends on your player. Some players show the font tags as text.'
      : 'Plain text works with most players. Only add colors if your player supports font tags.',
    ass: 'VLC shows the matching colors. Other players may ignore the styling.',
    vtt: 'Plain text for web players that accept .vtt files. Colors stay in the preview.'
  }[format]
  $('exportConfirm').textContent = 'Save .'+format+'…'
  $('exportError').textContent = ''
}
$('exportFormat').onchange = $('srtColors').onchange = updateExport
function saveAs() {
  message()
  $('srtColors').checked = savedFormat === 'srt-color'
  $('exportFormat').value = $('srtColors').checked ? 'srt' : savedFormat
  updateExport()
  $('exportDialog').showModal()
}
on('exportConfirm', async () => {
  const dialog = $('exportDialog')
  const selected = val('exportFormat')
  const format = selected === 'srt' && $('srtColors').checked ? 'srt-color' : selected
  $('exportError').textContent = ''
  // The Windows picker owns cancellation until it returns.
  dialog.oncancel = e => e.preventDefault()
  const controls = dialog.querySelectorAll('button, input, select')
  for (const control of controls) control.disabled = true
  try {
    const path = await call('export',{rows,format})
    dialog.close()
    if (path) {
      savedFormat = format
      dest = path
      rememberResult()
      showPreview()
    }
  } catch (e) {
    $('exportError').textContent = e.message
  } finally {
    dialog.oncancel = null
    for (const control of controls) control.disabled = false
    if (dialog.open) $('exportConfirm').focus()
  }
})
on('save',saveAs)
on('copy',saveAs)
on('play',async () => { message(); await call('play',{path:video,sub:dest}) })
on('reveal',async () => { message(); await call('reveal',{path:dest}) })

on('edit',() => {
  const r = rows[index]
  $('reviewTitle').textContent = 'Review cue '+(index+1)
  $('warning').textContent = ''
  $('pairs').replaceChildren()
  for (const side of [0,1]) $(side?'editFr':'editEn').value = r.chunks[side].map(p=>p[0]).join('')
  for (const [n,color] of palette.entries()) {
    const line = document.createElement('div')
    line.className = 'row'
    line.style.borderColor = color
    for (const side of [0,1]) {
      const field = document.createElement('input')
      field.placeholder = side ? 'French' : 'English'
      field.setAttribute('aria-label',field.placeholder+' match '+(n+1))
      field.value = r.chunks[side].filter(p=>p[1]===color).map(p=>p[0].trim()).join('|')
      line.append(field)
    }
    $('pairs').append(line)
  }
  pendingFill = null
  $('gapInfo').textContent = r.generated ? 'Machine translation · '+langs[r.generated] :
    r.missing ? 'Check nearby lines first. A translation may span several cues or omit dialogue intentionally.' : ''
  $('fillGap').hidden = !r.missing || !r.chunks[0].length || !!val('editFr').trim() || val('m0') === 'plain'
  $('undoGap').hidden = !r.generated
  $('editor').showModal()
})
let pendingFill = null
on('fillGap',async () => {
  const r = rows[index], translator = provider(0)
  if (!r?.missing || val('editFr').trim() || !val('editEn').trim()) return
  const name = [translator.mode,translator.model].filter(Boolean).join(' ')
  if (!await ask('Confirm missing dialogue?', 'Translate 1 line into French with '+name+
      '? Only this English line will be sent. Remote providers may charge. Check adjacent cues for a split translation first.', 'Translate')) return
  const text = val('editEn')
  const controls = $('editor').querySelectorAll('button,input')
  controls.forEach(c => c.disabled = true)
  $('editor').oncancel = e => e.preventDefault()
  $('warning').textContent = 'Translating…'
  try {
    const answer = await call('translate',{...translator,row:{en:text,fr:null},before:[],after:[]})
    if (!answer.fr?.trim()) throw new Error('No translation returned.')
    pendingFill = answer.fr
    $('editFr').value = answer.fr
    $('gapInfo').textContent = 'Machine translation · Apply to keep it or cancel to discard.'
    $('warning').textContent = ''
    $('fillGap').hidden = true
  } catch (e) { $('warning').textContent = e.message }
  finally {
    controls.forEach(c => c.disabled = false)
    $('editor').oncancel = null
  }
})
on('undoGap',async () => {
  const r = rows[index]
  if (!r.generated || !await ask('Remove translation?', 'Keep the source dialogue and clear this generated line and its links?', 'Remove')) return
  const chunks = r.chunks.map((side,i) => i === (r.generated === 'fr' ? 1 : 0) ? [] : [[side.map(p=>p[0]).join(''),'']])
  rows[index] = {start:r.start,end:r.end,chunks,count:0,missing:true,missingLanguage:r.generated}
  dest = ''
  $('editor').close()
  showPreview()
})
on('apply',async () => {
  const r = rows[index], groups = []
  for (const line of $('pairs').children) {
    const [en,fr] = line.children
    if (en.value.trim() && fr.value.trim()) groups.push({en:en.value.split('|'),fr:fr.value.split('|'),confidence:1})
  }
  try {
    const updated = await call('review',{start:r.start,end:r.end,en:val('editEn'),fr:val('editFr'),groups})
    if (updated.count !== groups.length) throw new Error('Check for repeated, overlapping or missing words.')
    if (JSON.stringify(updated.chunks) !== JSON.stringify(r.chunks)) {
      if (pendingFill === val('editFr')) updated.generated = 'fr'
      else if (r.generated && val(r.generated === 'fr' ? 'editFr' : 'editEn') ===
          r.chunks[r.generated === 'fr' ? 1 : 0].map(p=>p[0]).join('')) updated.generated = r.generated
      updated.reviewed = true
      rows[index] = updated
      dest = ''
    }
    $('editor').close()
    showPreview()
  } catch (e) { $('warning').textContent = e.message }
})

const appWindow = window.__TAURI__.window.getCurrentWindow()
appWindow.onCloseRequested(async e => {
  if (!busy && !completed.length && (!rows.length || dest)) return
  e.preventDefault()
  if (!$('confirm').open && await ask('Close Réplique?', 'Unsaved subtitles and progress will be lost.', 'Close anyway')) {
    await appWindow.destroy()
  }
})
for (const b of document.querySelectorAll('[data-close]')) {
  b.onclick = () => {
    const d = b.closest('dialog')
    if (d.id === 'config' && currentSettings().method === 'model' && !$('minScore').reportValidity()) return
    d.close()
  }
}
showPreview()
