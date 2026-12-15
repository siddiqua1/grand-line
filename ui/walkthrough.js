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
let busy = false
let offline = true
function phase(project) {
  if (project.paused) return 'Paused'
  if (project.choice === null) return 'Needs a decision'
  if (!project.evidence) return 'Needs new evidence'
  return project.evidence.passed ? 'Sample checks passed' : 'Check failed'
}
function action(label, project, command) {
  const el = button(label, () => sync({project: project.name, revision: project.revision, command}))
  el.disabled = offline || busy
  return el
}
function projectLink(name, label) {
  const link = item('a', label)
  link.href = '#' + name
  link.onclick = () => {
    if (location.hash === link.hash) focusProject()
  }
  return link
}
function focusProject() {
  byId('focus').focus({preventScroll: true})
  byId('focus').scrollIntoView({block: 'nearest'})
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
    row.append(link)
    return row
  })
  byId('inbox').replaceChildren(...(rows.length ? rows : [item('li', 'No open decisions on active projects.')]))
}
function render() {
  if (!state) return
  const project = state.projects.find(p => p.name === location.hash.slice(1)) || state.projects[0]
  const {name, revision, choice, paused, evidence} = project
  const scenario = scenarios[name]
  renderInbox()
  byId('projects').replaceChildren(...state.projects.map(p => {
    const link = projectLink(p.name, null)
    if (p === project) link.setAttribute('aria-current', 'true')
    link.append(item('strong', p.name), item('span', scenarios[p.name].goal), item('b', phase(p), p.paused ? 'muted' : p.evidence?.passed ? '' : 'pending'))
    const latest = eventLabel(p.name, p.latest, p.choice)
    link.append(item('small', (p.unread ? p.unread + ' new · ' : '') + latest + ' · ' + new Date(p.updated * 1000).toLocaleTimeString()))
    return link
  }))
  const head = item('div', null, 'row')
  head.append(item('h2', name + ' · r' + revision), action(paused ? 'Resume' : 'Pause', project, paused ? 'resume' : 'pause'))
  if (project.unread) head.append(action('Mark as read', project, 'seen'))
  else head.append(item('small', 'Read through r' + revision))
  const points = Object.entries(state.capacity.projects[name]).map(([provider, amount]) => amount + ' ' + provider + ' points')
  const toggle = item('div', null, 'tabs')
  for (const [label, mode] of [['Board', false], ['Log Pose', true]]) {
    toggle.append(button(label, () => { graph = mode; render(); document.querySelector('[aria-pressed=true]').focus() }, graph === mode))
  }
  const tasks = item('div', null, graph ? 'graph' : 'board')
  const sources = item('div', null, 'sources')
  sources.append(...scenario.options.map(([label]) => item('div', label + ' · fixture')))
  const decision = choice === null ? 'Decision pending' : scenario.options[choice][0] + ' selected'
  tasks.append(sources, item('div', decision), item('div', choice === null ? 'Waiting for a choice' : evidence ? (evidence.passed ? '2 of 2 checks passed' : 'Sample check failed') : 'Evidence expired'))
  const detail = item('details', null)
  detail.append(item('summary', 'Inspect sample evidence'), ...scenario.evidence.map(text => item('p', text)), item('small', 'Local checks use fictional inputs. No agent runs.'))
  const focus = byId('focus')
  focus.replaceChildren(head, item('p', points.join(' · ')), toggle, tasks, detail, item('h3', scenario.question), item('p', scenario.requirement, 'requirement'))
  if (evidence) {
    const results = item('div', null, 'results')
    results.append(item('strong', 'Local sample checks · decision r' + project.decision_revision))
    for (const check of evidence.checks) {
      const row = item('p', check.criterion)
      row.append(item('small', (check.passed ? 'Pass' : 'Fail') + ' · ' + check.observed, check.passed ? 'passed' : 'pending'))
      results.append(row)
    }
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
  byId('activity').replaceChildren(...state.activity.slice(0, 5).map(event => {
    const row = item('li', null)
    const link = projectLink(event.project, event.project + ' · ' + eventLabel(event.project, event.event, event.choice))
    row.append(link, item('small', new Date(event.observed_at * 1000).toLocaleString()))
    return row
  }))
  byId('capacity').replaceChildren(...Object.entries(state.capacity.balances).map(([provider, pool]) => {
    const row = item('div', provider)
    const bar = item('meter', null)
    bar.max = 100
    bar.value = pool.used
    bar.setAttribute('aria-label', provider + ' used')
    row.append(bar, item('small', pool.used + ' used · ' + pool.reserved + ' reserved · ' + pool.available + ' free'))
    return row
  }))
  const {cpu_percent: cpu, memory_available_bytes: ram} = state.host
  byId('host').textContent = offline ? 'Host offline' : 'Local host · CPU ' + (cpu == null ? '—' : cpu + '%') + (ram == null ? '' : ' · ' + (ram / 2 ** 30).toFixed(1) + ' GiB free')
}
async function sync(payload) {
  if (busy) return
  busy = true
  byId('refresh').disabled = true
  const status = byId('status')
  status.textContent = payload ? 'Saving…' : 'Refreshing…'
  try {
    let reply = payload ? await fetch('/api/action', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(payload)}) : await fetch('/api/state')
    const conflict = reply.status === 409
    if (conflict) reply = await fetch('/api/state')
    if (!reply.ok) throw Error()
    state = await reply.json()
    offline = false
    const waiting = state.projects.filter(p => !p.paused && p.choice === null).length
    const review = state.projects.filter(p => !p.paused && p.choice !== null && !p.evidence?.passed).length
    status.textContent = (conflict ? 'Action declined. Review the latest revision. ' : payload ? 'Saved locally. ' : '') + waiting + ' awaiting a decision · ' + review + ' for review · Updated ' + new Date().toLocaleTimeString()
  } catch {
    offline = true
    status.textContent = 'Could not confirm local state. Refresh before acting.'
  } finally {
    busy = false
    byId('refresh').disabled = false
    render()
    if (payload) byId('focus').focus({preventScroll: true})
  }
}
window.addEventListener('hashchange', () => { render(); focusProject() })
byId('jump').onclick = () => byId('decisions').focus()
byId('refresh').onclick = () => sync()
sync()
