const field = id => document.getElementById(id)
function node(tag, text, style) {
  const element = document.createElement(tag)
  if (text !== null) element.textContent = text
  if (style) element.className = style
  return element
}

function writeSize(bytes, suffix) {
  if (!Number.isFinite(bytes)) return 'unavailable'
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB']
  let index = 0
  while (bytes >= 1024 && index < units.length - 1) {
    bytes /= 1024
    index++
  }
  return Number(bytes.toFixed(1)) + ' ' + units[index] + suffix
}

function drawHost(host) {
  const space = bytes => Number.isFinite(bytes) ? (bytes / 2 ** 30).toFixed(1) + ' GiB available' : 'unavailable'
  field('cpu').textContent = 'CPU ' + (Number.isFinite(host?.cpu_percent) ? host.cpu_percent + '%' : 'unavailable')
  field('memory').textContent = 'RAM ' + space(host?.memory_available_bytes)
  field('disk').textContent = 'Disk ' + space(host?.disk_available_bytes)
  const rss = bytes => Number.isFinite(bytes) ? (bytes / 2 ** 20).toFixed(1) + ' MiB' : 'unavailable'
  field('rss').textContent = 'RSS ' + rss(host?.process_rss_bytes)
  field('peak').textContent = 'Peak ' + rss(host?.process_peak_rss_bytes)
  field('writes').textContent = 'Writes ' + writeSize(host?.process_write_bytes_since_baseline, ' since first sample')
  field('rate').textContent = 'Write rate ' + writeSize(host?.process_write_bytes_per_second, '/s')
}

function probeStatus(probe) {
  const labels = {passed: 'version check passed', failed: 'version check failed', unavailable: 'could not start', timeout: 'version check timed out', stale: 'check expired'}
  return 'CLI ' + (labels[probe?.state] || 'unknown')
}

function probeLabel(probe, offline) {
  if (offline) return 'CLI status stale · reconnect to refresh'
  const time = probe?.checked_at ? ' · ' + new Date(probe.checked_at * 1000).toLocaleString() : ''
  return probeStatus(probe) + time
}

function pool([provider, { used, reserved, available }], probe, offline) {
  const card = node('section', null)
  const strip = node('div', null, 'strip')
  strip.setAttribute('aria-hidden', 'true')
  for (const [style, points] of [['spent', used], ['held', Math.min(100 - used, reserved)], ['unused', available]]) {
    const segment = node('span', null, style)
    segment.style.width = points + '%'
    strip.append(segment)
  }
  const numbers = node('div', null, 'row')
  numbers.append(node('span', used + ' used'), node('span', reserved + ' reserved', 'warning'),
    node('span', available + ' available', 'free'))
  card.append(node('h3', provider), strip, numbers)
  card.append(node('small', probeLabel(probe, offline), offline || probe?.state !== 'passed' ? 'warning' : ''))
  if (used + reserved > 100) {
    card.append(node('p', 'Earlier claims leave the reserve short by ' + (used + reserved - 100) + ' points.', 'warning'))
  }
  return card
}

function line(title, detail) {
  const row = node('div', null, 'line')
  row.append(node('b', title), node('small', detail))
  return row
}

function drawPending(report, stale = false) {
  const pending = []
  const total = report.pending_handoffs.length
  const onlyWarnings = field('attention').checked
  let flagged = 0
  for (const item of report.pending_handoffs) {
    const changed = (item.reassessed ?? item.revision) !== report.active_revision
    const policy = item.reassessed ? item.revision + ' · Reassessed under policy ' + item.reassessed : item.revision
    const reasons = []
    if (changed && stale) reasons.push('Policy changed · refresh to review')
    else if (changed) reasons.push(item.policy_preview?.blocker
      ? 'Policy changed · Reassessment blocked'
      : 'Policy changed · reassess before resuming')
    if (item.needs_evidence) reasons.push(item.contract ? 'Refresh evidence for contract ' + item.contract : 'Approve a contract and refresh evidence')
    if (item.inspection_failed) reasons.push('Resume inspection failed · Check the repository and retry')
    if (item.capacity_block) {
      const { requested, routes } = item.capacity_block
      const detail = routes.map(route => route.provider + ' · ' + route.available + ' available · ' + route.shortfall + ' short')
      reasons.push('Resume blocked · ' + requested + ' requested · ' + (detail.join(' / ') || 'No later provider in policy'))
    }
    if (reasons.length) flagged++
    else if (onlyWarnings) continue
    const action = reasons.join(' · ') || 'Awaiting resume'
    let history = ''
    if (item.git && !item.needs_evidence) {
      history = item.verification
        ? ' · At checkpoint · ' + item.verification.local + ' verified locally · ' + item.verification.reported + ' self-reported'
        : ' · Verification history unavailable'
    }
    const row = line(item.project + ' / ' + item.unit,
      (item.git ? 'Git checkpoint' : 'Label checkpoint') + ' · Policy ' + policy + ' · ' + action + history)
    if (reasons.length) row.className = 'line warning'
    if (!stale && changed && item.policy_preview) {
      const { policy, role, source, routes, blocker } = item.policy_preview
      const order = routes.map(r => r.provider + ' (' + r.available + ' available, ' + r.reserved + ' reserved, ' + probeStatus(report.probes?.[r.provider]) + ')')
      const contract = item.contract ? 'Contract ' + item.contract + ' · ' : ''
      row.append(node('small', contract + 'Policy ' + policy + ' preview · ' + role + ' after ' + source + ' · ' + (blocker || order.join(' → '))))
    }
    if (!stale && !changed && !item.needs_evidence && !item.inspection_failed && item.capacity_block?.routes.length) {
      const ranges = item.capacity_block.routes
        .filter(route => route.retry_min != null)
        .map(({ provider, retry_min, available }) => {
          const size = retry_min === available ? retry_min : retry_min + '–' + available
          return size + ' → ' + provider + ' (' + probeStatus(report.probes?.[provider]) + ')'
        })
      row.append(node('small', ranges.length ? 'Retry preview (points) · ' + ranges.join(' / ') : 'No capacity available for a retry'))
    }
    pending.push(row)
  }
  const summary = (stale ? 'Last known · ' : '') + total + ' pending · ' + flagged + ' flagged · ' + (total - flagged) + ' awaiting resume'
  if (field('handoff-summary').textContent !== summary) field('handoff-summary').textContent = summary
  const empty = total ? 'No flagged handoffs. Clear the filter to see all pending work.' : 'No outstanding handoffs.'
  field('pending').replaceChildren(...(pending.length ? pending : [node('p', empty)]))
}

function drawPools(report, offline = false) {
  field('git').textContent = 'Git · ' + probeLabel(report.probes?.git, offline)
  field('pools').replaceChildren(...Object.entries(report.balances).map(entry => pool(entry, report.probes?.[entry[0]], offline)))
}

function draw(report) {
  field('scenario').textContent = report.simulation
  drawPools(report)
  drawPending(report)
  const projects = Object.entries(report.projects).map(([project, totals]) => {
    const detail = Object.entries(totals).map(([provider, points]) => provider + ' · ' + points).join('   /   ')
    return line(project, detail)
  })
  field('projects').replaceChildren(...(projects.length ? projects : [node('p', 'No points used yet.')]))
  const claims = report.recent.map(c => {
    const row = line(c.project + ' / ' + c.unit + (c.resumed_from ? ' · Resumed from ' + c.resumed_from : ''),
      [c.role, c.provider, c.points + ' points', c.fallback ? 'Fallback' : 'Primary', 'Policy ' + c.revision].join(' · '))
    if (c.fallback && !c.skipped) row.append(node('small', 'Routing history unavailable'))
    if (c.skipped?.length) {
      const reasons = c.skipped.map(r => r.provider + ' (' + r.available + ' available, ' + r.reserved + ' reserved)')
      row.append(node('small', 'Skipped at allocation · ' + reasons.join(' / ')))
    }
    return row
  })
  field('recent').replaceChildren(...(claims.length ? claims : [node('p', 'No successful claims.')]))
}

let timer
let last
async function update() {
  clearTimeout(timer)
  field('refresh').disabled = true
  try {
    const response = await fetch('/report', { cache: 'no-store', signal: AbortSignal.timeout(6000) })
    if (!response.ok) throw Error()
    const { host, ...report } = await response.json()
    drawHost(host)
    const content = JSON.stringify(report)
    if (content !== last) draw(report)
    else if (field('signal').className === 'stale') {
      drawPools(report)
      drawPending(report)
    }
    last = content
    field('stamp').textContent = 'Policy ' + report.active_revision + ' · Checked ' + new Date().toLocaleTimeString()
    field('signal').className = ''
    field('signal').textContent = 'Local simulation · read only'
  } catch {
    drawHost(null)
    if (last && field('signal').className !== 'stale') {
      const previous = JSON.parse(last)
      drawPools(previous, true)
      drawPending(previous, true)
    }
    field('signal').className = 'stale'
    field('signal').textContent = last ? 'Refresh failed · displayed balances may be stale' : 'Report unavailable · check the server and active settings'
    if (!last) field('scenario').textContent = 'Capacity simulation'
  } finally {
    field('refresh').disabled = false
    timer = setTimeout(update, 5000)
  }
}
field('attention').onchange = () => {
  if (last) drawPending(JSON.parse(last), field('signal').className === 'stale')
}
field('refresh').onclick = update
update()
