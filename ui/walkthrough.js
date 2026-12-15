const scenarios = {
  Atlas: {
    goal: 'Find a trail without a connection',
    requirement: 'Find Lake View with both “Lak” and “View”.',
    question: 'Which index should the offline map use?',
    options: [['Prefix index', 'Small download. Matches the start of a name.'], ['Full text', 'Search any word. Requires a larger download.']],
    evidence: ['Prefix search finds “Lake View” from “Lak”.', 'Full text also finds “Lake View” from “View”.']
  },
  Relay: {
    goal: 'Recover missed notifications',
    requirement: 'Deliver within 30 seconds of reconnection in both outages.',
    question: 'When should delivery retry?',
    options: [['30 seconds', 'Recover quickly during short outages.'], ['2 minutes', 'Reduce repeat requests during longer outages.']],
    evidence: ['The first connection returns at 25 seconds.', 'A second outage lasts 110 seconds.']
  },
  Prism: {
    goal: 'Compare color corrections',
    requirement: 'Keep each image at least 240 pixels wide on both screens.',
    question: 'How should the preview compare edits?',
    options: [['Split view', 'Keep both versions in sight at once.'], ['Overlay', 'Keep each image at full width and switch between them.']],
    evidence: ['The phone fixture has 360 pixels of width.', 'The desktop fixture has 1280 pixels of width.']
  }
}
const byId = id => document.getElementById(id)
function item(tag, text, style) {
  const el = document.createElement(tag)
  if (text !== null) el.textContent = text
  if (style) el.className = style
  return el
}
function button(label, run, selected) {
  const el = item('button', label)
  el.onclick = run
  if (selected !== undefined) el.setAttribute('aria-pressed', String(selected))
  return el
}
let state
let graph = false
let initialProject
let viewConflict = false
let busy = false
let offline = true
function phase(project) {
  if (project.choice === null) return project.paused ? 'Paused' : 'Needs a decision'
  const prefix = project.paused ? 'Paused · ' : ''
  if (!project.evidence) return prefix + 'Needs new evidence'
  return prefix + (project.evidence.passed ? 'Sample checks passed' : 'Check failed')
}
function action(label, project, command) {
  const el = button(label, () => sync({workspace: state.workspace, project: project.name, revision: project.revision, command}))
  el.dataset.action = 'true'
  el.disabled = offline || busy
  return el
}
function projectLink(name, label) {
  const link = item('a', label)
  link.href = '#' + name
  link.onclick = () => {
    if (location.hash === link.hash) jumpTo('focus')
  }
  return link
}
function eventLabel(name, event, choice) {
  const labels = {prototype: 'sample ready', paused: 'paused', resumed: 'resumed', reopened: 'decision reopened'}
  return event === 'chosen' ? scenarios[name].options[choice][0] + ' selected' : labels[event]
}
function renderInbox() {
  const waiting = state.projects.filter(p => !p.paused && !p.evidence?.passed)
  waiting.sort((a, b) => Number(a.choice === null) - Number(b.choice === null) || a.updated - b.updated)
  byId('jump').textContent = 'Inbox · ' + waiting.length
  const rows = waiting.map(p => {
    const row = item('li', null)
    const link = projectLink(p.name, p.name + ' · ' + phase(p))
    const failure = p.evidence?.checks.find(check => !check.passed)
    const reason = p.choice === null ? scenarios[p.name].question : failure?.criterion || 'Review the current criteria and choose again.'
    link.append(item('small', reason))
    if (failure) link.append(item('small', failure.observed, 'failed'))
    row.append(link)
    return row
  })
  byId('inbox').replaceChildren(...(rows.length ? rows : [item('li', 'No open decisions on active projects.')]))
}
let review
function selected() {
  const name = location.hash.slice(1) || initialProject
  return state.projects.find(p => p.name === name) || state.projects[0]
}
function providerName(name) {
  return name.charAt(0).toUpperCase() + name.slice(1)
}
function allocation(project) {
  const claim = state.capacity.recent.find(c => c.project === project && c.unit === 'prototype')
  const points = Object.entries(state.capacity.projects[project]).map(([provider, amount]) => amount + ' ' + providerName(provider) + ' points')
  const detail = item('details', null, 'allocation')
  detail.append(item('summary', points.join(' · ') + (claim?.fallback ? ' · Fallback' : ' · Allocation')))
  if (claim) {
    const route = claim.fallback ? 'Fallback provider' : 'Primary provider'
    detail.append(item('p', route + ' · ' + providerName(claim.provider) + ' · ' + claim.role + ' · policy r' + claim.revision))
    for (const skipped of claim.skipped || []) {
      detail.append(item('p', providerName(skipped.provider) + ' had ' + skipped.available + ' points available after reserving ' + skipped.reserved + '. This prototype needed ' + claim.points + '.'))
    }
    if (claim.fallback && !claim.skipped?.length) detail.append(item('p', 'Fallback reason unavailable.'))
  }
  detail.append(item('small', 'Simulated allocation at setup. Reopening a decision consumes no extra points.'))
  return detail
}
function age(seconds) {
  if (seconds < 0) return 'Check host clock'
  if (seconds < 60) return 'just now'
  if (seconds < 3600) return Math.floor(seconds / 60) + ' min ago'
  if (seconds < 86400) return Math.floor(seconds / 3600) + ' hr ago'
  const days = Math.floor(seconds / 86400)
  return days + (days === 1 ? ' day ago' : ' days ago')
}
function timestamp(seconds) {
  const date = new Date(seconds * 1000)
  const time = item('time', offline ? date.toLocaleString() : age(state.sampled_at - seconds))
  time.dateTime = date.toISOString()
  time.title = date.toLocaleString()
  return time
}
function renderFreshness() {
  if (!state) return
  for (const time of document.querySelectorAll('#projects time')) {
    const text = offline ? time.title : age(state.sampled_at - Date.parse(time.dateTime) / 1000)
    if (time.textContent !== text) time.textContent = text
  }
  const stamp = byId('stamp')
  stamp.classList.toggle('pending', offline)
  const date = new Date(state.sampled_at * 1000)
  stamp.textContent = offline ? 'Stale · last sync ' + date.toLocaleString() : 'Auto-refresh on · synced ' + date.toLocaleTimeString()
}
function newResult(project) {
  return project.evidence && project.decision_revision > project.revision - project.unread
}
function renderFleet() {
  const project = selected()
  const active = document.activeElement
  const list = active.closest('#activity, #projects, #inbox, #capacity')
  const position = list && [...list.querySelectorAll('a,button')].indexOf(active)
  renderInbox()
  byId('projects').replaceChildren(...state.projects.map(p => {
    const link = projectLink(p.name, null)
    if (p === project) link.setAttribute('aria-current', 'true')
    const failure = p.evidence?.checks.find(check => !check.passed)
    const style = failure ? 'failed' : p.paused ? 'muted' : p.evidence ? '' : 'pending'
    link.append(item('strong', p.name), item('span', scenarios[p.name].goal), item('b', phase(p), style))
    if (failure) link.append(item('small', failure.observed, 'failed'))
    if (p.evidence) {
      const result = item('small', (newResult(p) ? 'New result' : 'Last result') + ' · r' + p.decision_revision + ' · ')
      result.append(timestamp(p.checked_at))
      link.append(result)
    } else link.append(item('small', 'No current result'))
    const latest = eventLabel(p.name, p.latest, p.choice)
    const change = item('small', (p.unread ? p.unread + ' unread · ' : '') + latest)
    if (!p.evidence || p.latest !== 'chosen') change.append(' · ', timestamp(p.updated))
    link.append(change)
    return link
  }))
  byId('activity').replaceChildren(...state.activity.slice(0, 5).map(event => {
    const row = item('li', null)
    const link = projectLink(event.project, event.project + ' · ' + eventLabel(event.project, event.event, event.choice))
    link.dataset.event = event.id
    const when = timestamp(event.observed_at)
    when.textContent = when.title
    const project = state.projects.find(p => p.name === event.project)
    const inspect = button('Inspect r' + event.revision, () => openHistory(project, event))
    inspect.dataset.event = event.id
    inspect.setAttribute('aria-label', project.name + ' · ' + inspect.textContent)
    inspect.setAttribute('aria-haspopup', 'dialog')
    const change = item('div', null)
    change.append(link, when)
    row.append(change, inspect)
    return row
  }))
  byId('capacity').replaceChildren(...Object.entries(state.capacity.balances).map(([provider, pool]) => {
    const row = item('div', providerName(provider))
    const bar = item('meter', null)
    bar.max = 100
    bar.value = pool.used
    bar.setAttribute('aria-label', provider + ' used')
    row.append(bar, item('small', pool.used + ' used · ' + pool.reserved + ' reserved · ' + pool.available + ' free'))
    const projects = Object.entries(state.capacity.projects).filter(([, totals]) => totals[provider])
    for (const [name, totals] of projects) {
      const link = projectLink(name, name)
      link.append(item('small', totals[provider] + ' points'))
      row.append(link)
    }
    return row
  }))
  if (list) {
    const links = [...list.querySelectorAll('a,button')]
    const target = links.find(link => link.hash === active.hash && link.dataset.event === active.dataset.event)
    const replacement = target || links[position] || links.at(-1) || byId('decisions')
    replacement.focus()
  }
}
const reserveDialog = byId('reserve')
const provider = byId('provider')
const points = byId('points')
const cost = byId('cost')
const checkRoute = byId('check-route')
const routeResult = byId('route-result')
let routeRequest
let policy
let pendingReserve
let reserveMessage = ''
function previewReserve() {
  if (!reserveDialog.open) return
  const {used, reserved, available} = state.capacity.balances[provider.value]
  const stale = policy !== state.capacity.active_revision
  const valid = Number.isInteger(points.valueAsNumber) && points.valueAsNumber >= 0 && points.valueAsNumber <= 100 - used
  const changed = points.valueAsNumber !== reserved
  const save = byId('save-reserve')
  const reload = byId('reload-policy')
  provider.disabled = points.disabled = busy || stale || offline
  reload.hidden = !stale || offline
  save.disabled = busy || stale || offline || !valid || !changed
  if (stale || offline) clearRoute()
  checkRoute.disabled = busy || stale || offline || !valid || !cost.validity.valid
  let message = reserveMessage
  if (!byId('reload').hidden) message = 'Workspace changed. Close and reload the walkthrough.'
  else if (offline) message = 'Connection lost. Check the current reserve after reconnecting.'
  else if (stale) message = 'Policy changed. Current reserve is ' + reserved + '. Reload policy to edit.'
  else if (!valid) message = 'Enter a whole number from 0 to ' + points.max + '.'
  else if (!message) message = available + ' free → ' + (100 - used - points.valueAsNumber) + ' free'
  const preview = byId('preview')
  if (preview.textContent !== message) preview.textContent = message
  preview.classList.toggle('pending', offline || stale || !valid)
}
function clearRoute() {
  routeRequest?.abort()
  routeRequest = null
  checkRoute.removeAttribute('aria-busy')
  routeResult.replaceChildren()
}
cost.oninput = () => {
  clearRoute()
  previewReserve()
}
checkRoute.onclick = async () => {
  if (routeRequest) return
  const controller = new AbortController()
  routeRequest = controller
  checkRoute.setAttribute('aria-busy', 'true')
  routeResult.textContent = 'Checking…'
  try {
    const signal = AbortSignal.any([controller.signal, AbortSignal.timeout(5000)])
    const path = '/api/route/' + provider.value + '/' + points.valueAsNumber + '/' + cost.valueAsNumber
    const reply = await fetch(path, {signal})
    if (!reply.ok) throw Error()
    const data = await reply.json()
    if (controller.signal.aborted) return
    if (data.workspace !== state.workspace || data.policy !== policy) {
      routeResult.textContent = 'Workspace or policy changed. Close and refresh.'
      return
    }
    const {provider:name, fallback, skipped} = data.route
    const outcome = name ? (fallback ? 'Fallback · ' : 'Primary · ') + providerName(name) : 'No provider fits'
    routeResult.replaceChildren(item('strong', outcome, name ? 'passed' : 'pending'))
    for (const row of skipped) routeResult.append(item('small', providerName(row.provider) + ' has ' + row.available + ' free.'))
  } catch {
    if (!controller.signal.aborted) routeResult.textContent = 'Routing unavailable. Try again.'
  } finally {
    if (routeRequest === controller) {
      checkRoute.removeAttribute('aria-busy')
      if (document.activeElement === checkRoute) routeResult.scrollIntoView({block:'nearest'})
      routeRequest = null
      previewReserve()
    }
  }
}
function loadReserve(message = '') {
  clearRoute()
  policy = state.capacity.active_revision
  const pool = state.capacity.balances[provider.value]
  points.max = 100 - pool.used
  points.value = pool.reserved
  byId('limit').textContent = pool.used + ' used · ' + pool.reserved + ' reserved · ' + points.max + ' maximum'
  reserveMessage = message
  previewReserve()
}
byId('edit-reserve').onclick = () => {
  provider.replaceChildren(...Object.keys(state.capacity.balances).map(name => new Option(providerName(name), name)))
  reserveDialog.showModal()
  loadReserve()
}
reserveDialog.onclose = () => {
  clearRoute()
  byId('routing').open = false
}
byId('close-reserve').onclick = () => reserveDialog.close()
provider.onchange = () => loadReserve()
points.oninput = () => {
  clearRoute()
  reserveMessage = ''
  previewReserve()
}
byId('reload-policy').onclick = () => {
  loadReserve()
  points.focus()
}
byId('save-reserve').onclick = () => sync({workspace:state.workspace, provider:provider.value, policy, reserve:points.valueAsNumber})

let inspected
function workflow(project) {
  const {workflow: nodes, name, evidence, choice} = project
  const container = item('div', null, 'workflow')
  const view = item('div', null, graph ? 'graph' : 'board')
  view.setAttribute('role', 'group')
  view.setAttribute('aria-label', name + (graph ? ' · Log Pose' : ' · Board'))
  const info = item('div', null, 'inspection')
  info.setAttribute('aria-live', 'polite')
  const labels = ids => ids.map(id => nodes.find(node => node.id === id).label).join(', ')
  const requires = node => 'Requires ' + labels(node.requires)
  const blockers = node => 'Blocked by ' + labels(node.blockers)
  function inspect(node) {
    inspected = node?.id
    for (const el of view.children) el.setAttribute('aria-pressed', String(el.dataset.node === inspected))
    info.hidden = !node
    info.replaceChildren()
    if (!node) return
    const children = nodes.filter(other => other.requires.includes(node.id))
    info.append(item('strong', node.label + ' · ' + node.state))
    if (node.requires.length) info.append(item('small', requires(node)))
    if (children.length) info.append(item('small', 'Feeds ' + children.map(c => c.label).join(', ')))
    if (node.id === 'prototype') info.append(item('p', scenarios[name].goal + ' · fictional inputs'))
    if (node.id === 'decision') info.append(item('p', choice === null ? scenarios[name].question : scenarios[name].options[choice][0]))
    if (node.check !== undefined) {
      const check = evidence?.checks[node.check]
      info.append(item('p', check ? check.criterion + ' · ' + check.observed : scenarios[name].requirement))
    }
    if (node.blockers?.length) info.append(item('p', blockers(node), 'pending'))
    if (node.id === 'result' && !node.blockers.length) info.append(item('p', 'Both local checks passed for decision r' + project.decision_revision + '.'))
  }
  for (const node of nodes) {
    const el = button(node.label, () => inspect(inspected === node.id ? null : node))
    el.dataset.node = node.id
    if (node.requires.length) {
      const description = requires(node) + (node.blockers?.length ? '. ' + blockers(node) : '')
      el.setAttribute('aria-description', description)
    }
    const color = ['failed', 'expired', 'open'].includes(node.state) ? 'pending' : ['passed', 'ready', 'selected'].includes(node.state) ? 'passed' : 'muted'
    el.append(item('small', node.state, color))
    view.append(el)
  }
  inspect(nodes.find(node => node.id === inspected))
  container.append(view, info)
  return container
}
function checkRows(evidence) {
  return evidence.checks.map(check => {
    const row = item('p', check.criterion)
    row.append(item('small', (check.passed ? 'Pass' : 'Fail') + ' · ' + check.observed, check.passed ? 'passed' : 'pending'))
    return row
  })
}
function historyRow(project, event) {
  const row = item('li', null)
  const newAtOpen = event.revision > project.revision - project.unread
  const heading = 'r' + event.revision + ' · ' + eventLabel(project.name, event.event, event.choice)
  row.append(item('strong', heading))
  if (newAtOpen) row.append(item('b', 'New', 'new'))
  const date = timestamp(event.observed_at)
  date.textContent = date.title
  row.append(date)
  if (event.event === 'chosen') {
    if (!event.evidence) row.append(item('small', 'Evidence unavailable for this contract'))
    else {
      const failed = event.evidence.checks.filter(check => !check.passed)
      const detail = item('details', null)
      const label = failed.length ? 'Failed · ' + failed.map(c => c.observed).join(', ') : 'Both sample checks passed'
      detail.append(item('summary', label, failed.length ? 'pending' : 'passed'), ...checkRows(event.evidence))
      row.append(detail)
    }
  }
  return row
}
function updateHistoryNotice() {
  const dialog = byId('history')
  if (!dialog.open) return
  const current = state.projects.find(p => p.name === dialog.dataset.project)
  let message = ''
  if (!byId('reload').hidden) message = 'Workspace changed. Showing previous history.'
  else if (offline) message = 'Offline · History may be stale'
  else if (current.revision !== Number(dialog.dataset.revision)) message = 'Now r' + current.revision + ' · ' + phase(current)
  const notice = byId('history-notice')
  if (notice.textContent !== message) notice.textContent = message
}
async function historyPage(workspace, name, through, signal, decisions = false) {
  const suffix = decisions ? '/decisions' : ''
  const reply = await fetch('/api/history/' + name + '/' + through + suffix, {signal})
  if (!reply.ok) throw Error()
  const data = await reply.json()
  if (data.workspace !== workspace || !Array.isArray(data.events)) throw Error()
  if (decisions) {
    if (data.events.some(row => row.event !== 'chosen' || row.revision > through)) throw Error()
  } else if (data.events[0]?.revision !== through) throw Error()
  return data
}
function openHistory(project, change) {
  const dialog = byId('history')
  const controller = new AbortController()
  const workspace = state.workspace
  const through = change?.revision ?? project.revision
  const filter = byId('decisions-only')
  let filtered = false
  filter.setAttribute('aria-pressed', 'false')
  const pages = [through]
  let page = 0
  const events = byId('events')
  const retry = byId('retry-history')
  events.replaceChildren()
  byId('history-title').textContent = project.name + ' history'
  byId('history-summary').textContent = 'Through r' + through + ' · ' + project.unread + ' unread in project when opened'
  dialog.addEventListener('close', () => {
    controller.abort()
    if (change && !dialog.open && (document.activeElement === document.body || dialog.contains(document.activeElement))) {
      const trigger = document.querySelector('#activity button[data-event="' + change.id + '"]')
      const target = trigger || byId('recent')
      target.focus()
    }
  }, {once:true})
  dialog.dataset.project = project.name
  dialog.dataset.revision = through
  dialog.showModal()
  updateHistoryNotice()
  async function load(index, decisions = filtered) {
    const status = byId('page-status')
    const older = byId('older')
    const newer = byId('newer')
    retry.hidden = true
    filter.disabled = older.disabled = newer.disabled = true
    status.textContent = 'Loading changes…'
    try {
      const signal = AbortSignal.any([controller.signal, AbortSignal.timeout(5000)])
      const {events:rows, next} = await historyPage(workspace, project.name, pages[index], signal, decisions)
      if (controller.signal.aborted) return
      page = index
      filtered = decisions
      filter.setAttribute('aria-pressed', String(filtered))
      const last = rows.at(-1)?.revision
      events.replaceChildren(...rows.map(event => historyRow(project, event)))
      if (change && page === 0 && rows[0]?.revision === through) {
        const detail = events.querySelector('li:first-child details')
        if (detail) detail.open = true
      }
      events.scrollTop = 0
      if (document.activeElement === document.body) events.focus({preventScroll:true})
      status.textContent = !rows.length ? 'No decisions through r' + through :
        filtered && rows.length === 1 ? 'Decision r' + last :
        (filtered ? 'Decisions r' : 'Showing r') + rows[0].revision + ' through r' + last
      pages[page + 1] = next
      older.disabled = next == null
      newer.disabled = page === 0
    } catch {
      if (controller.signal.aborted) return
      status.textContent = 'Could not load through r' + pages[index] + '.'
      retry.onclick = () => load(index, decisions)
      retry.hidden = false
      if (document.activeElement === document.body) retry.focus()
    } finally {
      if (!controller.signal.aborted) filter.disabled = false
    }
  }
  filter.onclick = () => load(0, !filtered)
  byId('older').onclick = () => load(page + 1)
  byId('newer').onclick = () => load(page - 1)
  load(0)
}
byId('close-history').onclick = () => byId('history').close()

function renderReview(project) {
  const {name, revision, choice, paused, evidence} = project
  const scenario = scenarios[name]
  const head = item('div', null, 'row')
  const title = item('h2', name + ' · r' + revision)
  title.id = 'project-title'
  head.append(title, action(paused ? 'Resume' : 'Pause', project, paused ? 'resume' : 'pause'))
  const reading = project.unread ? action('Mark as read', project, 'seen') : item('small', 'Read through r' + revision)
  reading.id = 'reading'
  head.append(button('History', () => openHistory(review)), reading)
  const routing = allocation(name)
  const toggle = item('div', null, 'tabs')
  for (const [label, mode] of [['Board', false], ['Log Pose', true]]) {
    toggle.append(button(label, () => { graph = mode; renderReview(review); document.querySelector('.tabs [aria-pressed=true]').focus() }, graph === mode))
  }
  const save = button('Save start view', () => {
    const start_view = {layout: graph ? 'graph' : 'board', version: state.start_view.version}
    sync({workspace:state.workspace, project:name, revision, command:{start_view}})
  })
  save.id = 'save-view'
  const preference = item('small', null)
  preference.id = 'preference'
  preference.tabIndex = -1
  save.setAttribute('aria-describedby', 'preference')
  toggle.append(save)
  if (review?.name !== name || review?.revision !== revision) inspected = null
  const tasks = workflow(project)
  const decision = choice === null ? 'Decision pending' : scenario.options[choice][0] + ' selected'
  const detail = item('details', null)
  detail.append(item('summary', 'Inspect sample evidence'), ...scenario.evidence.map(text => item('p', text)), item('small', 'Local checks use fictional inputs. No agent runs.'))
  const focus = byId('review')
  detail.className = 'inputs'
  detail.open = review?.name === name && !!focus.querySelector('.inputs[open]')
  routing.open = review?.name === name && !!focus.querySelector('.allocation[open]')
  review = project
  const requirement = item('p', scenario.requirement, 'requirement')
  requirement.id = 'requirement'
  focus.replaceChildren(head, item('h3', scenario.question), requirement)
  byId('focus').setAttribute('aria-describedby', evidence ? 'results' : 'requirement')
  if (evidence) {
    const results = item('div', null, 'results')
    results.id = 'results'
    results.append(item('strong', evidence.checks.filter(c => c.passed).length + ' of ' + evidence.checks.length + ' checks passed'), item('small', 'Local sample · decision r' + project.decision_revision))
    results.append(...checkRows(evidence))
    focus.append(results)
  } else if (choice !== null) {
    focus.append(item('p', 'No current evidence. Reopen the decision and choose again to run the latest checks.', 'pending'))
  }
  if (paused) focus.append(item('p', 'Resume this project to change its decision.'))
  else if (choice !== null) focus.append(item('p', decision), action('Reopen decision', project, 'reopen'))
  else {
    const choices = item('div', null, 'choices')
    scenario.options.forEach(([label, note], index) => {
      const option = action(label, project, {choose: index})
      option.append(item('span', note))
      choices.append(option)
    })
    focus.append(choices)
  }
  focus.append(detail, routing, toggle, preference, tasks)
  updateControls()
}
const unresolved = new Map()
// One comparison per sample project. Never send a stored command to the server.
function pendingKey(name) {
  return 'grand-line.walkthrough.pending.' + state.workspace + '.' + name
}
function remember(name, payload) {
  if (state.temporary) return
  try {
    if (payload) {
      const {revision, command, provider, reserve} = payload
      sessionStorage.setItem(pendingKey(name), JSON.stringify({revision, command, provider, reserve}))
    } else sessionStorage.removeItem(pendingKey(name))
  } catch {
    // Storage can be disabled. The in-page comparison still works.
  }
}
function restorePending() {
  if (state.temporary) return
  for (const name of ['reserve', ...state.projects.map(p => p.name)]) {
    try {
      const saved = JSON.parse(sessionStorage.getItem(pendingKey(name)))
      if (!saved) continue
      if (name === 'reserve') {
        if (Object.hasOwn(state.capacity.balances, saved.provider) && Number.isInteger(saved.reserve)) pendingReserve = saved
        continue
      }
      const {revision, command} = saved
      if (!Number.isSafeInteger(revision) || revision < 1) continue
      if (!['pause','resume','reopen','seen'].includes(command) &&
          ![0,1].includes(command?.choose) && !['board','graph'].includes(command?.start_view?.layout)) continue
      unresolved.set(name, {workspace:state.workspace, project:name, revision, command})
    } catch {
      // Ignore unreadable tab storage.
    }
  }
}
async function recoverEvent(submission, background) {
  const {workspace, project, revision, command} = submission
  if (command.start_view || command === 'seen' || submission.event || submission.checking) return
  if (state.projects.find(p => p.name === project).revision <= revision) return
  const through = revision + 1
  submission.event = state.activity.find(row => row.project === project && row.revision === through)
  if (submission.event || (background && submission.failed)) return
  submission.checking = true
  try {
    const {events} = await historyPage(workspace, project, through, AbortSignal.timeout(5000))
    submission.event = events[0]
  } catch {
    submission.failed = true
  } finally {
    submission.checking = false
    if (submission === unresolved.get(project)) updateControls()
  }
}
function recoveryMessage(project, submission) {
  const {command, revision} = submission
  if (command.start_view) {
    const saved = state.start_view
    return saved.project === project.name && saved.layout === command.start_view.layout
      ? 'The saved start view matches your request.' : 'The start view differs from your request.'
  }
  if (command === 'seen') {
    const read = project.revision - project.unread >= revision
    return read ? 'The reading position covers r' + revision + '.' : 'The reading position still precedes r' + revision + '.'
  }
  if (project.revision === revision) return 'No change recorded since r' + revision + '.'
  const event = submission.event
  if (submission.checking) return 'Checking history for r' + (revision + 1) + '…'
  if (!event) return 'Could not verify r' + (revision + 1) + '. Refresh to check history again.'
  const label = eventLabel(project.name, event.event, event.choice)
  const expected = typeof command === 'object'
    ? event.event === 'chosen' && command.choose === event.choice
    : event.event === {pause:'paused', resume:'resumed', reopen:'reopened'}[command]
  return 'History shows “' + label + '” at r' + event.revision + '. ' +
    (expected ? 'This matches your request.' : 'A different action was recorded.')
}
function updateControls() {
  previewReserve()
  byId('edit-reserve').disabled = offline || busy
  updateHistoryNotice()
  const stale = review && (review.name !== selected().name || review.revision !== selected().revision)
  const active = document.activeElement
  const current = review && selected()
  const submission = review && unresolved.get(review.name)
  const switched = !byId('reload').hidden
  const notice = byId('notice')
  const latest = byId('latest')
  notice.hidden = !review || !(offline || stale || submission)
  if (!notice.hidden) {
    const parts = []
    if (switched) parts.push('The workspace changed. These controls belong to the previous walkthrough.')
    else if (offline) parts.push(submission ? 'Save unconfirmed. Nothing was retried.' : 'Connection lost. The displayed state may be old.')
    else {
      if (submission) parts.push(recoveryMessage(current, submission))
      if (stale) parts.push(review.name + ' changed to r' + current.revision + '. You’re viewing r' + review.revision + '.')
    }
    const reason = parts.join(' ')
    if (byId('reason').textContent !== reason) byId('reason').textContent = reason
    latest.textContent = switched ? 'Open current workspace' : offline ? 'Check connection' : stale ? 'Review latest' : 'Dismiss'
    latest.disabled = busy
  }
  for (const control of document.querySelectorAll('[data-action]')) {
    control.disabled = offline || busy || stale
  }
  if (review) {
    const saved = state.start_view
    const currentView = saved.project === review.name && (saved.layout === 'graph') === graph
    const save = byId('save-view')
    save.disabled = currentView || offline || busy || stale
    save.textContent = currentView ? 'Start view saved' : 'Save start view'
    const note = viewConflict ? 'Start view was not saved. ' : ''
    byId('preference').classList.toggle('pending', viewConflict)
    byId('preference').textContent = note + 'New tabs open ' + saved.project + ' in ' + (saved.layout === 'graph' ? 'Log Pose' : 'Board') + '.'
  }
  if (active === latest && notice.hidden) jumpTo('focus')
  if (!busy && active.matches('[data-action]:disabled, #save-view:disabled')) {
    if (stale || offline) latest.focus()
    else byId('preference').focus()
  }
}
function size(bytes, suffix = '') {
  if (!Number.isFinite(bytes)) return 'Unavailable'
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB']
  let index = 0
  while (bytes >= 1024 && index < units.length - 1) {
    bytes /= 1024
    index++
  }
  return Number(bytes.toFixed(1)) + ' ' + units[index] + suffix
}
function renderHost() {
  if (!state) return
  const host = state.host
  const cpu = host.cpu_percent == null ? 'Unavailable' : host.cpu_percent + '%'
  const ram = size(host.memory_available_bytes)
  const button = byId('host')
  button.disabled = false
  const label = offline ? 'Local host · stale' : 'Local host · CPU ' + (host.cpu_percent == null ? '—' : cpu) + (host.memory_available_bytes == null ? '' : ' · ' + ram + ' available')
  if (button.textContent !== label) button.textContent = label
  if (!byId('metrics').open) return
  const status = byId('metrics-status')
  status.classList.toggle('pending', offline)
  status.textContent = (offline ? 'Stale · last sample ' : 'Measured at ') + new Date(state.sampled_at * 1000).toLocaleString()
  const values = rows => rows.flatMap(([label, value]) => [item('dt', label), item('dd', value)])
  byId('machine').replaceChildren(...values([
    ['CPU utilization', cpu], ['Available RAM', ram], ['Available disk', size(host.disk_available_bytes)]
  ]))
  byId('process').replaceChildren(...values([
    ['Resident memory', size(host.process_rss_bytes)], ['Peak resident memory', size(host.process_peak_rss_bytes)],
    ['Storage writes', size(host.process_write_bytes_since_baseline)], ['Write rate', size(host.process_write_bytes_per_second, '/s')]
  ]))
}
byId('host').onclick = () => {
  byId('metrics').showModal()
  renderHost()
}
byId('close-metrics').onclick = () => byId('metrics').close()
let poll
let failedReads = 0
let nextPoll = 0
function showState(next, background, message) {
  if (state && state.workspace !== next.workspace) {
    offline = true
    byId('status').textContent = 'The local workspace or sample criteria changed. Reload to open the current walkthrough.'
    byId('reload').hidden = false
    renderHost()
    return
  }
  byId('reload').hidden = true
  const opening = !state
  const changed = opening || next.capacity.active_revision !== state.capacity.active_revision || JSON.stringify(next.projects) !== JSON.stringify(state.projects)
  const recovered = offline
  if (opening) {
    initialProject = next.start_view.project
    graph = next.start_view.layout === 'graph'
  }
  state = next
  if (opening) restorePending()
  byId('storage').textContent = next.temporary ? 'Temporary · discarded on server exit' : next.catch_up ? 'Catch-up · saved separately' : 'Saved on this machine'
  offline = false
  for (const submission of unresolved.values()) recoverEvent(submission, background)
  renderHost()
  if (changed || !background) renderFleet()
  if (!review || !background) renderReview(selected())
  else if (review.revision === selected().revision && review.unread && !selected().unread) {
    const focused = document.activeElement === byId('reading')
    const read = item('small', 'Read through r' + review.revision)
    read.id = 'reading'
    byId('reading').replaceWith(read)
    review = selected()
    if (focused) byId('focus').focus({preventScroll: true})
  }
  if (opening) {
    byId('dashboard').hidden = false
    byId('jump').disabled = false
  }
  if (opening && location.hash === '#' + review.name && document.activeElement === document.body) jumpTo('focus')
  if (pendingReserve) {
    const {provider: name, reserve} = pendingReserve
    const current = state.capacity.balances[name].reserved
    const result = current === reserve ? 'matches' : 'differs from'
    message = providerName(name) + ' reserve of ' + current + ' ' + result + ' your request for ' + reserve + '. No retry was sent. '
    if (reserveDialog.open) loadReserve(message)
    pendingReserve = null
    remember('reserve', null)
  }
  if (changed || recovered || !background || message) {
    renderStatus(message)
  }
}
function renderStatus(message = '') {
  const waiting = state.projects.filter(p => !p.paused && p.choice === null).length
  const reviewCount = state.projects.filter(p => !p.paused && p.choice !== null && !p.evidence?.passed).length
  const reminder = unresolved.size ? 'Check ' + [...unresolved.keys()].join(', ') + ' for the last action. No retry was sent. ' : ''
  const count = state.projects.filter(newResult).length
  const results = count ? ' · ' + count + (count === 1 ? ' new result' : ' new results') : ''
  byId('status').textContent = message + reminder + waiting + ' awaiting a decision · ' + reviewCount + ' for review' + results
}
async function sync(payload, background = false) {
  if (busy || (background && (poll || document.hidden))) return
  const started = performance.now()
  const version = background && !offline && state?.version
  let unchanged = false
  const savingView = payload?.command?.start_view
  const savingReserve = payload?.reserve !== undefined
  const initiator = document.activeElement
  const controller = new AbortController()
  const signal = AbortSignal.any([controller.signal, AbortSignal.timeout(5000)])
  if (background) poll = controller
  else {
    poll?.abort()
    busy = true
    updateControls()
    byId('refresh').disabled = true
    byId('status').textContent = !state ? 'Opening local workspace…' : payload ? 'Saving…' : 'Refreshing…'
  }
  try {
    if (payload) remember(payload.project || 'reserve', payload)
    let reply = payload
      ? await fetch('/api/action', {method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify(payload), signal})
      : await fetch('/api/state', {headers:version ? {'X-Grand-Line-Version':version} : {}, signal})
    const conflict = reply.status === 409
    if (conflict) reply = await fetch('/api/state', {signal})
    if (!reply.ok) throw Error()
    const next = await reply.json()
    if (controller.signal.aborted) return
    if (next.unchanged && version && next.version === version && next.host && Number.isInteger(next.sampled_at)) {
      state.host = next.host
      state.sampled_at = next.sampled_at
      renderHost()
      unchanged = true
      return
    }
    if (!next.workspace || !next.start_view || !next.host || !next.capacity ||
        !Array.isArray(next.activity) || !Array.isArray(next.projects) || !next.projects.length) {
      throw Error('Incomplete walkthrough snapshot')
    }
    if (savingView) viewConflict = conflict
    if (payload && next.workspace === payload.workspace) {
      if (payload.project) unresolved.delete(payload.project)
      remember(payload.project || 'reserve', null)
    }
    const saved = next.temporary ? 'Applied for this session. ' : 'Saved locally. '
    const message = conflict ? 'Action declined. Review the latest revision. ' : payload ? saved : ''
    const switchedProject = payload?.project && payload.project !== review?.name
    const preserveReview = offline || background || !!savingView || savingReserve || switchedProject
    showState(next, preserveReview, switchedProject ? payload.project + ' · ' + message : message)
    failedReads = 0
    nextPoll = 0
    if (savingReserve && !conflict && !offline) loadReserve(saved + 'Reserve updated at policy r' + next.capacity.active_revision + '.')
  } catch {
    if (controller.signal.aborted) return
    offline = true
    if (background) {
      failedReads++
      if (failedReads >= 3) nextPoll = started + 30000
    }
    if (savingReserve) pendingReserve = payload
    else if (payload) unresolved.set(payload.project, payload)
    if (!state) {
      const message = 'Waiting for the local workspace. Check that the server is running. Refresh now or wait for the next automatic check.'
      if (byId('status').textContent !== message) byId('status').textContent = message
      return
    }
    byId('status').textContent = payload
      ? 'Could not confirm the action on ' + (payload.project || providerName(payload.provider)) + '. No retry was sent.'
      : 'Could not confirm local state. Refresh before acting.'
    renderHost()
  } finally {
    if (background) poll = null
    else {
      busy = false
      byId('refresh').disabled = false
    }
    renderFreshness()
    if (!unchanged) updateControls()
    if (!background && document.activeElement === document.body) {
      if (initiator === byId('refresh')) initiator.focus()
      else if (initiator === byId('latest') && !byId('notice').hidden) initiator.focus()
      else if (initiator === byId('latest') || (payload && payload.project === review?.name)) {
        if (savingView && !offline) byId('preference').focus()
        else jumpTo('focus')
      }
    }
  }
}
window.addEventListener('hashchange', () => {
  if (!state) return
  renderFleet()
  if (review?.name !== selected().name) renderReview(selected())
  jumpTo('focus')
})
byId('reload').onclick = () => location.reload()
byId('latest').onclick = () => {
  if (!byId('reload').hidden) return location.reload()
  if (offline) return sync()
  if (unresolved.delete(review.name)) {
    remember(review.name, null)
    renderStatus()
  }
  renderReview(selected())
  jumpTo('focus')
}
function jumpTo(id) {
  const target = byId(id)
  target.focus({preventScroll: true})
  target.scrollIntoView({block: 'start'})
}
byId('jump').onclick = () => jumpTo('decisions')
byId('fleet').onclick = () => jumpTo('overview')
byId('return').onclick = () => jumpTo('decisions')
byId('refresh').onclick = () => sync()
document.addEventListener('visibilitychange', () => {
  if (document.hidden) poll?.abort()
  else sync(null, true)
})
window.addEventListener('online', () => {
  if (offline) sync(null, true)
})
setInterval(() => {
  if (performance.now() >= nextPoll) sync(null, true)
}, 5000)
sync()
