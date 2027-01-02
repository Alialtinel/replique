'use strict'

// Recompute from the displayed rows on every visit, including after review.
function showQuality(report) {
  const box = $('qualitySummary')
  box.replaceChildren()
  if (!report) return
  const {inputs, carried, generated, times} = report
  const missing = r => r.chunks.some(side => !side.some(([text]) => text.trim()))
  const pairs = rows.filter(r => !missing(r)).length
  function note(text) {
    const p = document.createElement('p')
    p.textContent = text
    box.append(p)
  }
  if (inputs) note('Input cues · English '+inputs[0]+' · French '+inputs[1])
  note(pairs+' bilingual pairs · '+rows.filter((_,i)=>carried?.[i]).length+
    ' carried translations · '+rows.filter((r,i)=>generated?.[i] || r.generated).length+' generated')
  function reason(label, test) {
    const hits = rows.flatMap((r,i) => test(r,i) ? [i] : [])
    const b = document.createElement('button')
    b.className = 'link'
    b.textContent = label+' · '+hits.length
    b.disabled = !hits.length
    b.onclick = () => {
      $('trackCheck').close()
      preview(hits.find(i => i > index) ?? hits[0])
    }
    box.append(b, document.createElement('br'))
  }
  reason('Missing counterpart',missing)
  reason('Translation check failed',r => r.failedCheck)
  reason('No matches',r => r.flagged && !r.failedCheck && !missing(r) && !r.count)
  reason('Reviewed',r => r.reviewed)
  note('Flags suggest review. Partial phrases and competing links have not been assessed.')
  if (report.sync?.changed && !report.sync.automatic) {
    const original = report.sync.original
    const a = original[0].start, b = original.at(-1).end
    const rate = (rows.at(-1).end - rows[0].start)/(b-a)
    note('Both tracks relative to original · ×'+rate.toFixed(5)+' · '+Math.round(rows[0].start-a*rate)+' ms')
  }
  if (times) {
    const labels = {auto:'Source lookup and retrieval',pair:'Pairing',match_local:'Local matching',
      translate:'Translation',check:'Translation check',align:'Provider alignment',verify:'Verification',
      export:'Export including file selection'}
    note(Object.keys(labels).filter(k=>times[k]!=null)
      .map(k=>labels[k]+' '+Math.round(times[k])+' ms').join(' · ') || 'Timing unavailable')
  }
}
