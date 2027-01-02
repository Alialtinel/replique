'use strict'

const recentKey = 'replique.recent.v1'
function readRecent() {
  try {
    const data = JSON.parse(localStorage.getItem(recentKey) || '[]')
    if (Array.isArray(data)) return data
  } catch { /* Local storage can be unavailable. */ }
  return null
}
function writeRecent(entries) {
  try { localStorage.setItem(recentKey, JSON.stringify(entries)) }
  catch { $('recentMessage').textContent = 'Local history is unavailable.' }
}
function rememberResult() {
  const entries = readRecent()
  if (!entries) return
  const entry = {
    poster:resultCheck?.identity?.poster,
    title:resultCheck?.identity ? titleLabel(resultCheck.identity) : video ? nameOf(video) : names.en || names.fr,
    video, path:dest, format:savedFormat, settings:JSON.parse(savedSettings || '{}'),
    inputs:['en','fr'].map(k => inputPaths[k] || names[k] || '')
  }
  writeRecent([entry,...entries.filter(e => e.path !== dest)].slice(0,12))
}

function renderRecent() {
  const entries = readRecent()
  $('remember').checked = !!entries
  $('clearRecent').disabled = !entries?.length
  const list = $('recentList')
  list.textContent = entries?.length ? '' : entries ? 'No saved results yet.' : 'History is off.'
  for (const e of entries || []) {
    const item = document.createElement('section')
    const title = document.createElement('strong')
    title.textContent = e.title
    const path = document.createElement('div')
    path.className = 'muted'
    path.textContent = e.path
    path.title = e.inputs.join(' / ')
    const actions = document.createElement('div')
    actions.className = 'row'
    const cover = document.createElement('img')
    cover.width = 30
    cover.height = 42
    cover.alt = ''
    showPoster(cover,e.poster)
    item.append(cover,title,path,actions)
    list.append(item)
    function action(text, fn) {
      const b = document.createElement('button')
      b.className = 'link'
      b.textContent = text
      b.onclick = async () => {
        $('recentMessage').textContent = ''
        try { await fn() }
        catch (err) { $('recentMessage').textContent = err.message+' Choose the video or import the tracks again from Home.' }
      }
      actions.append(b)
    }
    action('Open text', () => call('open_subtitle',{path:e.path}))
    action('Show in folder', () => call('reveal',{path:e.path}))
    if (e.video) action('VLC', () => call('play',{path:e.video,sub:e.path}))
    action('Remove', () => {
      writeRecent(entries.filter(x => x !== e))
      renderRecent()
    })
  }
}
on('recent', () => {
  $('recentMessage').textContent = ''
  renderRecent()
  $('recents').showModal()
})
on('clearRecent', () => { writeRecent([]); renderRecent() })
$('remember').onchange = () => {
  writeRecent($('remember').checked ? [] : null)
  renderRecent()
}
