'use strict'

// Provider keys live only in this window. OpenSubtitles uses the native credential store.
const presets = {
  local:['',''], ollama:['http://127.0.0.1:11434','qwen3:4b'],
  cloud:['https://api.openai.com','gpt-4.1-mini'], custom:['','']
}
for (const [i,name] of ['Translation','Phrase alignment','Independent checks'].entries()) {
  const box = document.createElement('div')
  box.innerHTML = `<label for="m${i}">${name}</label>
    <select id="m${i}">
      ${i ? '<option value="same">Use translation provider</option>' : ''}
      <option value="local">Local model · llama.cpp</option>
      <option value="ollama">Ollama</option>
      <option value="cloud">OpenAI</option>
      <option value="custom">Custom chat completions API</option>
      ${i ? '' : '<option value="plain">Paired files only · no colors</option>'}
    </select>
    <div hidden id="f${i}">
      <label for="u${i}">Chat completions URL</label><input id="u${i}">
      <label for="n${i}">Model</label><input id="n${i}">
      <label for="k${i}">API key</label><input id="k${i}" type="password" autocomplete="off">
      <label><input type="checkbox" checked id="j${i}"> Request JSON mode</label>
    </div>`
  $('providers').append(box)
  $('m'+i).onchange = () => {
    const mode = val('m'+i), [url,model] = presets[mode] || ['','']
    $('f'+i).hidden = ['same','plain','local'].includes(mode)
    $('k'+i).value = ''
    $('u'+i).value = url ? url+'/v1/chat/completions' : ''
    $('n'+i).value = model
    updateSettings()
  }
}
function provider(i) {
  const mode = val('m'+i)
  if (mode === 'same') return provider(0)
  return {mode,url:val('u'+i).trim(),key:val('k'+i),model:val('n'+i).trim(),json:$('j'+i).checked}
}
// Store only the grouping identifier. Provider credentials and cue text stay out of web storage.
const groupingKey = 'replique.grouping'
try {
  const saved = localStorage.getItem(groupingKey)
  if ([...$('grouping').options].some(o => o.value === saved)) $('grouping').value = saved
} catch { /* The preference still works in this window if storage is unavailable. */ }
$('grouping').onchange = () => {
  try { localStorage.setItem(groupingKey,val('grouping')) } catch { /* Session only. */ }
  updateSettings()
}
function updateSettings() {
  const {method,minScore,grouping} = currentSettings()
  $('method').disabled = method === 'plain'
  const live = rows.length && savedSettings && !$('previewPage').hidden && method === 'model'
    && JSON.parse(savedSettings).method === 'model'
  $('tune').hidden = !live
  $('modelSettings').hidden = method !== 'model' || live
  $('m1').parentNode.hidden = method !== 'llm'
  $('m2').parentNode.hidden = method === 'plain'
  for (const b of document.querySelectorAll('[data-score]')) {
    b.setAttribute('aria-pressed',String(+b.dataset.score === minScore))
  }
  $('hint').textContent = {
    model:{
      model:'A higher score leaves more uncertain words uncolored.',
      grammar:'Show the parts of a few known phrases. The score filters other matches.',
      expressions:'Group a few known phrases as a whole. The score filters other matches.'
    }[grouping],
    dictionary:'Colors known expressions and dictionary matches locally.',
    llm:'Checks and aligns dialogue with your providers. This can take hours.',
    plain:'Combines complete tracks without colors. Choose a translation provider below to enable matching.'
  }[method]
}
for (const b of document.querySelectorAll('[data-score]')) {
  b.onclick = () => { $('minScore').value = b.dataset.score; updateSettings() }
}
$('method').onchange = $('minScore').oninput = updateSettings
on('settings', () => {
  updateSettings()
  $('config').showModal()
  $('config').scrollTop = 0
})
$('config').onclose = () => {
  if (!$('minScore').checkValidity()) $('minScore').value = '0.80'
  updateSettings()
  if (rows.length && !$('previewPage').hidden) preview(index)
}
updateSettings()

let request = 0, retryOnSave = false
function wipeFields() {
  for (const id of ['api','username','password']) $(id).value = ''
}
function accountState(a) {
  $('accountState').textContent = a.saved
    ? (a.account ? 'Account and API key saved on this PC.' : 'API key saved. Add an account for signed-in downloads.')+
      ' Leave fields blank to keep saved details.'
    : 'Save an API key once to enable automatic search.'
  $('accountFields').open = !a.saved || $('lookup').hidden
  $('forget').hidden = !a.saved
  $('find').disabled = !a.saved
}
async function openAccount(search, retry = false) {
  const ticket = ++request
  retryOnSave = retry && (video || titleChoice) && !hasBoth()
  $('lookup').hidden = !search
  $('lang').value = selected
  $('accountError').textContent = $('results').textContent = ''
  $('accountState').textContent = 'Checking saved account…'
  $('store').textContent = retryOnSave ? 'Save and retry' : 'Save and enable'
  $('forget').hidden = $('find').disabled = true
  $('accountFields').open = false
  $('online').showModal()
  $('online').scrollTop = 0
  try {
    const a = await call('account')
    if (ticket !== request) return
    accountState(a)
    if (search && a.saved && val('query').trim()) await lookup()
  } catch (e) {
    if (ticket === request) $('accountError').textContent = e.message
  }
}
on('manage', () => openAccount(false))
on('account', () => openAccount(false,true))
on('search', () => openAccount(true))
$('online').onclose = () => { request++; wipeFields() }
async function changeAccount(action) {
  if (action === 'forget' && !await ask('Forget OpenSubtitles?', 'Remove the saved API key and account from this PC?', 'Forget')) return
  const ticket = ++request
  $('store').disabled = $('forget').disabled = $('find').disabled = true
  $('accountError').textContent = $('results').textContent = ''
  try {
    const data = action === 'save'
      ? {action,api:val('api'),username:val('username'),password:val('password')} : {action}
    const a = await call('account',data)
    if (ticket !== request) return
    wipeFields()
    accountState(a)
    if (a.saved && action === 'save' && $('titles').open) {
      $('online').close()
    } else if (a.saved && retryOnSave) {
      $('online').close()
      await obtain()
    } else if (a.saved && !$('lookup').hidden && val('query').trim()) await lookup()
  } catch (e) {
    if (ticket === request) {
      $('accountError').textContent = e.message
      $('find').disabled = $('forget').hidden
    }
  } finally { $('store').disabled = $('forget').disabled = false }
}
on('store', () => changeAccount('save'))
on('forget', () => changeAccount('forget'))

// Discard late responses when the user changes language, edits the title or leaves.
function invalidateSearch() {
  request++
  $('results').textContent = $('accountError').textContent = ''
  $('find').disabled = $('forget').hidden
}
$('lang').onchange = $('query').oninput = invalidateSearch
$('lookup').onsubmit = e => { e.preventDefault(); lookup() }
async function lookup() {
  const opt = {query:val('query').trim(),lang:val('lang')}
  if (titleChoice && opt.query === titleChoice.title) opt.choice = titleChoice
  if (!opt.query || $('find').disabled) return
  if (!opt.choice && /^(?:tt\d+$|https?:\/\/|(?:www\.|m\.)?(?:imdb\.com|themoviedb\.org)\/)/i.test(opt.query)) {
    $('online').close()
    openTitles(opt.query)
    return
  }
  const ticket = ++request
  const box = $('results')
  $('find').disabled = true
  $('accountError').textContent = ''
  box.textContent = 'Looking for '+langs[opt.lang]+' subtitles…'
  try {
    const list = await call('search',opt)
    if (ticket !== request) return
    box.replaceChildren()
    for (const {attributes:a} of list) {
      for (const file of a.files || []) {
        if (!file.file_id || (a.language && a.language !== opt.lang)) continue
        const b = document.createElement('button')
        b.type = 'button'
        b.textContent = file.file_name || a.release || 'Release '+file.file_id
        b.title = a.release || b.textContent
        b.onclick = async () => {
          if (ticket !== request) return
          const label = b.textContent
          $('accountError').textContent = ''
          for (const child of box.children) child.disabled = true
          $('find').disabled = true
          b.textContent = 'Downloading…'
          try {
            const cues = await call('search',{...opt,file:+file.file_id})
            if (ticket !== request) return
            if (!cues?.length) throw new Error('This release is empty. Choose another.')
            $('online').close()
            await acceptTrack(opt.lang,cues,label)
          } catch (e) {
            if (ticket === request) $('accountError').textContent = e.message
          } finally {
            if (ticket === request) {
              b.textContent = label
              for (const child of box.children) child.disabled = false
              $('find').disabled = false
            }
          }
        }
        box.append(b)
      }
    }
    if (!box.children.length) box.textContent = 'No releases found. Try a different title or import an .srt file.'
  } catch (e) {
    if (ticket === request) box.textContent = e.message
  } finally {
    if (ticket === request) $('find').disabled = false
  }
}
