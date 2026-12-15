const scenarios = {
  Atlas: {
    goal: 'Find a trail without a connection',
    question: 'Which index should the offline map use?',
    options: [['Prefix index', 'Small download. Matches the start of a name.'], ['Full text', 'Search any word. Requires a larger download.']],
    evidence: ['Prefix search finds “Lake View” from “Lak”.', 'Full text also finds “Lake View” from “View”.']
  },
  Relay: {
    goal: 'Recover missed notifications',
    question: 'When should delivery retry?',
    options: [['30 seconds', 'Recover quickly during short outages.'], ['2 minutes', 'Reduce repeat requests during longer outages.']],
    evidence: ['The first connection returns at 25 seconds.', 'A second outage lasts 110 seconds.']
  },
  Prism: {
    goal: 'Compare color corrections',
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
  return project.choice === null ? 'Needs a decision' : 'Choice saved'
}
function action(label, project, command) {
  const el = button(label, () => sync({project: project.name, revision: project.revision, command}))
  el.disabled = offline || busy
  return el
}
function render() {
  if (!state) return
  const project = state.projects.find(p => p.name === location.hash.slice(1)) || state.projects[0]
  const {name, revision, choice, paused} = project
  const scenario = scenarios[name]
  byId('projects').replaceChildren(...state.projects.map(p => {
    const link = item('a', null)
    link.href = '#' + p.name
    if (p === project) link.setAttribute('aria-current', 'true')
    link.append(item('strong', p.name), item('span', scenarios[p.name].goal), item('b', phase(p), p.paused || p.choice !== null ? '' : 'pending'))
    return link
  }))
  const head = item('div', null, 'row')
  head.append(item('h2', name + ' · r' + revision), action(paused ? 'Resume' : 'Pause', project, paused ? 'resume' : 'pause'))
  const points = Object.entries(state.capacity.projects[name]).map(([provider, amount]) => amount + ' ' + provider + ' points')
  const toggle = item('div', null, 'tabs')
  for (const [label, mode] of [['Board', false], ['Log Pose', true]]) {
    toggle.append(button(label, () => { graph = mode; render(); document.querySelector('[aria-pressed=true]').focus() }, graph === mode))
  }
  const tasks = item('div', null, graph ? 'graph' : 'board')
  const sources = item('div', null, 'sources')
  sources.append(...scenario.options.map(([label]) => item('div', label + ' · fixture')))
  const decision = choice === null ? 'Decision pending' : scenario.options[choice][0] + ' selected'
  tasks.append(sources, item('div', decision), item('div', choice === null ? 'Verification blocked' : 'Verification pending'))
  const detail = item('details', null)
  detail.append(item('summary', 'Inspect sample evidence'), ...scenario.evidence.map(text => item('p', text)), item('small', 'Illustrative inputs only. No agent or check has run.'))
  const focus = byId('focus')
  focus.replaceChildren(head, item('p', points.join(' · ')), toggle, tasks, detail, item('h3', scenario.question))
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
    const labels = {prototype: 'sample ready', paused: 'paused', resumed: 'resumed', reopened: 'decision reopened', chosen: scenarios[event.project].options[event.choice]?.[0] + ' selected'}
    const row = item('li', null)
    const link = item('a', event.project + ' · ' + labels[event.event])
    link.href = '#' + event.project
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
    status.textContent = (conflict ? 'Action declined. Review the latest revision. ' : payload ? 'Saved locally. ' : '') + waiting + ' awaiting a decision · Updated ' + new Date().toLocaleTimeString()
  } catch {
    offline = true
    status.textContent = 'Could not confirm local state. Refresh before acting.'
  } finally {
    busy = false
    byId('refresh').disabled = false
    render()
  }
}
window.addEventListener('hashchange', render)
byId('refresh').onclick = () => sync()
sync()
