'use strict'

// One title pins both languages. Only explicit selections start downloads here.
let titleRequest = 0, pendingSeries = null

function titleLabel(t) {
  const name = t.title + (t.year ? ' ('+t.year+')' : '')
  return t.episode != null && t.season != null ? name+' · S'+t.season+' E'+t.episode : name
}
function showPoster(img, url) {
  img.hidden = true
  img.referrerPolicy = 'no-referrer'
  img.onload = () => { img.hidden = false }
  img.onerror = () => { img.hidden = true }
  if (/^https:\/\/s\d+\.osdb\.link\/features\/[\d/]+\.jpg$/.test(url)) {
    img.src = url
    if (img.complete && img.naturalWidth) img.hidden = false
  } else img.removeAttribute('src')
}
function showIdentity(id) {
  const result = id === 'previewPage' && rows.length
  const t = result ? resultCheck?.identity : id === 'processing' ? titleChoice : null
  const summary = $('identitySummary')
  summary.hidden = !t
  document.querySelector('header .identity').hidden = !!t
  document.querySelector('header .mark').hidden = !!t
  if (!t) return
  summary.disabled = !result
  summary.title = titleLabel(t)+(result ? ' · Change title' : '')
  $('identityName').textContent = t.title
  $('identityMeta').textContent = [t.year, t.episode != null ? 'S'+t.season+' E'+t.episode : '',
    result ? 'Change title' : 'Processing'].filter(Boolean).join(' · ')
  showPoster($('identityArt'), t.poster)
}
on('identitySummary', () => openTitles(resultCheck.identity.title))

function catalogMessage(text, error = false) {
  $('catalogStatus').className = error ? 'error' : 'muted'
  $('catalogStatus').textContent = text
}
function resetResults() {
  titleRequest++
  pendingSeries = null
  $('episodeForm').hidden = true
  $('titleResults').hidden = false
  $('findTitle').disabled = false
  $('titleResults').replaceChildren()
  catalogMessage('')
}
function openTitles(query = '', hint = '', resume = false) {
  const returning = resume && val('titleText').trim()
  if (!returning) {
    resetResults()
    $('titleText').value = query
    const episode = nameOf(video).match(/(?:^|[\s._-])s(\d+)e(\d+)(?:[\s._-]|$)/i)
    $('season').value = titleChoice?.season ?? episode?.[1] ?? ''
    $('episode').value = titleChoice?.episode ?? episode?.[2] ?? ''
  }
  $('titleHeading').textContent = video ? 'Identify video' : 'Without a video'
  $('titleHint').textContent = hint || (video
    ? 'Select the movie or episode for this file. Réplique remembers the choice on this PC.'
    : 'Find English and French subtitles for a streaming player. Timing may vary by edition.')
  $('titles').showModal()
  $('titles').scrollTop = 0
  if (query && !returning) searchTitles()
}

async function selectTitle(t) {
  if (titleChoice?.id === t.id && titleChoice.kind === t.kind &&
      (t.kind !== 'series' || (titleChoice.season === t.season && titleChoice.episode === t.episode))) {
    $('titles').close()
    showSources(selected)
    return
  }
  // Preserve any manually imported or individually chosen releases on retry.
  // Never mix an automatic release from a previous choice into the new search.
  const replace = ['en','fr'].filter(k => sources[k].length && !manualTracks.has(k))
  if (replace.length && !await ask('Replace automatic tracks?',
    'Search again for '+replace.map(k=>langs[k]).join(' and ')+'. Your imported files will stay selected.', 'Search again')) return
  if (!await canRestart()) return
  for (const k of replace) {
    sources[k] = []
    names[k] = ''
    delete origins[k]
  }
  clearProgress()
  titleChoice = t
  $('query').value = t.title
  $('titles').close()
  await obtain()
}

function titleCard(t) {
  const b = document.createElement('button')
  b.type = 'button'
  const cover = document.createElement('span')
  cover.className = 'cover'
  cover.setAttribute('aria-hidden','true')
  cover.textContent = t.title.slice(0,1).toUpperCase()
  if (t.poster && /^https:\/\/s\d+\.osdb\.link\/features\/[\d/]+\.jpg$/.test(t.poster)) {
    const img = document.createElement('img')
    img.alt = ''
    img.referrerPolicy = 'no-referrer'
    img.loading = 'lazy'
    img.onerror = () => { cover.textContent = t.title.slice(0,1).toUpperCase() }
    img.src = t.poster
    cover.replaceChildren(img)
  }
  const name = document.createElement('span')
  name.className = 'grow'
  name.textContent = t.title
  const meta = document.createElement('small')
  const kind = {movie:'Movie',series:'TV series',episode:'Episode'}[t.kind]
  const number = t.kind === 'episode' && t.episode ? 'S'+t.season+' E'+t.episode : ''
  meta.textContent = [t.year,kind,number].filter(Boolean).join(' · ')
  name.append(meta)
  b.append(cover,name,document.createTextNode('›'))
  b.onclick = () => {
    if (t.kind !== 'series') return selectTitle(t)
    pendingSeries = {title:t, button:b}
    $('seriesName').textContent = t.title
    $('episodeForm').hidden = false
    $('titleResults').hidden = true
    catalogMessage('Choose an episode or go back to the titles.')
    $('titles').scrollTop = 0
    $('season').focus({preventScroll:true})
  }
  return b
}
async function searchTitles() {
  const query = val('titleText').trim()
  if (!query || $('findTitle').disabled) return
  resetResults()
  const ticket = titleRequest
  $('findTitle').disabled = true
  catalogMessage('Finding titles…')
  try {
    const state = await call('account')
    if (ticket !== titleRequest) return
    if (!state.saved) {
      catalogMessage('Save your OpenSubtitles API key to search, or import .srt files.', true)
      $('titleAccount').focus()
      return
    }
    const results = await call('titles',{query})
    if (ticket !== titleRequest) return
    if (!results.length) return catalogMessage('No titles found. Try a different name or paste the IMDb link.')
    catalogMessage('Choose a title to download subtitles. Downloads use your quota.')
    $('titleResults').replaceChildren(...results.map(titleCard))
  } catch (e) {
    if (ticket === titleRequest) catalogMessage(e.message,true)
  } finally {
    if (ticket === titleRequest) $('findTitle').disabled = false
  }
}

// Keep this job's catalog in the dialog. Back, including Escape, returns to
// the choices already loaded. Late requests cannot fill a closed dialog.
function returnToTitles() {
  if (!pendingSeries) return false
  const {button} = pendingSeries
  pendingSeries = null
  $('episodeForm').hidden = true
  $('titleResults').hidden = false
  catalogMessage('Choose a title to download subtitles. Downloads use your quota.')
  if ($('titles').open) button.focus()
  return true
}
on('titleBack', () => { if (!returnToTitles()) $('titles').close() })
$('titles').oncancel = e => { if (returnToTitles()) e.preventDefault() }
$('titles').onclose = () => {
  titleRequest++
  if ($('findTitle').disabled) catalogMessage('Choose Search to try again.')
  $('findTitle').disabled = false
  returnToTitles()
}
$('titleText').oninput = resetResults
$('catalog').onsubmit = e => { e.preventDefault(); searchTitles() }
$('episodeForm').onsubmit = e => {
  e.preventDefault()
  if (pendingSeries) selectTitle({...pendingSeries.title,season:$('season').valueAsNumber,episode:$('episode').valueAsNumber})
}
on('stream', async () => {
  if (video) {
    if (!await canLeave()) return
    clearVideo()
    showPreview()
  }
  openTitles('', '', true)
})
on('chooseTitle', () => openTitles(titleChoice?.title || val('query'), '', true))
on('titleImport', () => {
  $('titles').close()
  showSources(missing())
})
on('titleAccount', async () => {
  resetResults()
  $('online').addEventListener('close', () => {
    if ($('titles').open && val('titleText').trim()) searchTitles()
  }, {once:true})
  await openAccount(false)
})
