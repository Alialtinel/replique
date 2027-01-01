'use strict'

// Stage both settings and rows until Apply succeeds. The dialog has its own
// controls so Cancel never changes a saved preference or a playback path.
{
  const dialog = $('tuning'), score = $('tuneScore'), apply = $('tuneApply')
  const grouping = $('tuneGrouping'), info = $('tuneInfo')
  const presets = dialog.querySelectorAll('[data-cutoff]')
  for (const option of $('grouping').options) grouping.append(option.cloneNode(true))
  let ticket = 0, sample = null

  function settings() {
    return {method:'model', minScore:score.valueAsNumber, grouping:grouping.value}
  }
  function protectedReason(row) {
    if (row.reviewed) return 'Manual edits on this line will be kept.'
    if (row.failedCheck) return 'This line needs translation review and will be kept.'
    if (row.missing) return 'This line has no French text and will be kept.'
    return ''
  }
  function input(row) {
    const [en,fr] = row.chunks.map(chunks => chunks.map(([text]) => text).join(''))
    return {start:row.start, end:row.end, en, fr}
  }
  function display(row, note, error = false) {
    renderLines($('tuneLines'),row.chunks)
    $('tuneCount').textContent = row.count+' '+(row.count === 1 ? 'group' : 'groups')
    info.classList.toggle('error',error)
    info.textContent = note
  }
  function active(id) {
    return dialog.open && ticket === id
  }
  async function refresh() {
    const id = ++ticket, draft = settings(), row = rows[index]
    const changed = JSON.stringify(draft) !== savedSettings
    const keep = protectedReason(row)
    apply.disabled = true
    for (const b of presets) b.setAttribute('aria-pressed',String(+b.dataset.cutoff === draft.minScore))
    if (!score.checkValidity()) {
      display(row,'Use a score from 0 to 1 in steps of 0.01.',true)
      return
    }
    sample = row
    if (changed && !keep) {
      info.textContent = 'Matching this line…'
      try {
        const [match] = await call('match_local',{...draft,preview:true,rows:[input(row)]})
        if (!active(id)) return
        sample = match
      } catch (e) {
        if (active(id)) display(row,e.message,true)
        return
      }
    }
    display(sample,keep || 'Applies to all lines. Edits and saved files stay intact.')
    apply.disabled = !changed
  }
  for (const b of presets) b.onclick = () => { score.value = b.dataset.cutoff; refresh() }
  score.oninput = grouping.onchange = refresh
  on('tune', () => {
    const saved = JSON.parse(savedSettings)
    score.value = saved.minScore.toFixed(2)
    grouping.value = saved.grouping
    $('tuneTitle').textContent = 'Local matching · Line '+(index+1)
    dialog.showModal()
    dialog.scrollTop = 0
    refresh()
  })
  dialog.onclose = () => {
    ticket++
    sample = null
    $('tuneLines').replaceChildren()
    $('tuneFields').disabled = false
  }
  on('tuneApply', async () => {
    const id = ++ticket, draft = settings()
    apply.disabled = $('tuneFields').disabled = true
    const next = rows.slice()
    if (sample !== rows[index]) next[index] = {...rows[index], ...sample}
    try {
      // The on-screen cue is already matched. Process only the other eligible
      // lines from this result, even when the user has edited the input tracks.
      for (let start = 0; start < rows.length; start += 200) {
        const indices = []
        for (let i = start; i < Math.min(start+200,rows.length); i++) {
          if (i !== index && !protectedReason(rows[i])) indices.push(i)
        }
        if (!indices.length) continue
        info.textContent = 'Applying local matches · '+start+' / '+rows.length
        const matches = await call('match_local',{...draft,rows:indices.map(i => input(rows[i]))})
        if (!active(id)) return
        if (matches.length !== indices.length) throw new Error('Incomplete matches. Try again.')
        indices.forEach((i,n) => { next[i] = {...rows[i], ...matches[n]} })
      }
      if (next.some((r,i) => r !== rows[i] && JSON.stringify(r.chunks) !== JSON.stringify(rows[i].chunks))) {
        dest = ''
      }
      rows = next
      savedSettings = JSON.stringify(draft)
      $('minScore').value = draft.minScore.toFixed(2)
      $('grouping').value = draft.grouping
      $('grouping').onchange()
      dialog.close()
      $('config').close()
      showPreview()
    } catch (e) {
      if (active(id)) {
        apply.disabled = $('tuneFields').disabled = false
        display(sample,e.message,true)
      }
    }
  })
}
