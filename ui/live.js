const byId = id => document.getElementById(id)
function put(id, text) {
  if (byId(id).textContent !== text) byId(id).textContent = text
}
const when = row => new Date(row.observed_at * 1000).toLocaleString()
let cursor = null
let rows = []

function draw() {
  const latest = rows.at(-1)
  put('rev', 'Revision ' + (cursor ?? 0))
  put('goal', latest?.goal ?? 'Waiting for a local goal')
  put('phase', latest?.state ?? '')
  put('time', latest ? 'Last transition · ' + when(latest) : '')
  put('evidence', latest?.state === 'Git version probe passed'
    ? 'Verified at ' + when(latest) + ' · Git reported its version. Goal completion remains unverified.'
    : 'No passing probe for this goal.')
  byId('timeline').replaceChildren(...rows.slice().reverse().map(row => {
    const item = document.createElement('li')
    const detail = document.createElement('small')
    item.textContent = '#' + row.revision + ' · ' + row.state
    detail.textContent = when(row) + ' · ' + row.goal
    item.append(detail)
    return item
  }))
}

function command() {
  const run = 'cargo run -- checkpoint '
  switch (rows.at(-1)?.state) {
    case 'Awaiting decision': return run + 'approve ' + cursor + '\n' + run + 'decline ' + cursor
    case 'Ready for probe': return run + 'verify ' + cursor
    case 'Git probe started': return 'If the supervisor exited, mark this outcome unknown with:\n' + run + 'recover ' + cursor
    case 'Git probe outcome unknown': return 'Check for a surviving Git process. Propose a fresh goal after reconciliation.'
    default: return ''
  }
}

async function update() {
  let delay = 3000
  try {
    const response = await fetch(cursor === null ? '/events' : '/events?after=' + cursor,
      {cache: 'no-store', signal: AbortSignal.timeout(6000)})
    if (!response.ok) throw Error()
    const {events, reset, head} = await response.json()
    if (reset || events.length) {
      rows = (reset ? [] : rows).concat(events).slice(-8)
      cursor = rows.at(-1)?.revision ?? 0
      draw()
    }
    const caughtUp = cursor === head
    if (!caughtUp) delay = 100
    byId('signal').classList.toggle('stale', !caughtUp)
    put('signal', caughtUp ? 'Connected' : 'Catching up · displayed evidence may be stale')
    put('heartbeat', 'Last server response · ' + new Date().toLocaleTimeString())
    put('next', caughtUp ? command() : '')
  } catch {
    byId('signal').classList.add('stale')
    put('signal', 'Disconnected · displayed evidence may be stale')
    put('next', '')
  }
  setTimeout(update, delay)
}
update()
