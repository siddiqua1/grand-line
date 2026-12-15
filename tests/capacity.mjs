import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'

test('capacity view distinguishes reserve shortfalls, fallback and stale data', async () => {
  const fields = {}
  const element = () => ({
    children: [], style: {}, setAttribute() {},
    append(...children) { this.children.push(...children) },
    replaceChildren(...children) { this.children = children }
  })
  const source = readFileSync(new URL('../ui/capacity.js', import.meta.url), 'utf8')
  const report = {
    host: { cpu_percent: null, memory_available_bytes: 2 ** 31, disk_available_bytes: 0,
      process_rss_bytes: 3 * 2 ** 20, process_peak_rss_bytes: 5 * 2 ** 20,
      process_write_bytes_since_baseline: 8192, process_write_bytes_per_second: null },
    simulation: '<test>', active_revision: 2,
    pending_handoffs: [{project: 'Atlas', unit: 'scan', revision: 1, git: true, contract: 4,
      policy_preview: {policy: 2, role: 'implementation', source: 'antigravity', blocker: null,
        routes: [{provider: 'opencode', available: 100, reserved: 0}, {provider: 'codex', available: 0, reserved: 50}]}},
      {project: 'Atlas', unit: 'verify', revision: 2, git: true, contract: 3, needs_evidence: true, verification: null},
      {project: 'Atlas', unit: 'mixed', revision: 2, git: true, inspection_failed: true, verification: {local: 1, reported: 2}},
      {project: 'Atlas', unit: 'manual', revision: 2, git: true, verification: {local: 0, reported: 1}},
      {project: 'Atlas', unit: 'label', revision: 1, reassessed: 2, git: false, verification: null, capacity_block: {requested: 20, routes: [{provider: 'codex', available: 8, shortfall: 12, retry_min: 1},
        {provider: 'pi', available: 4, shortfall: 16, retry_min: null},
        {provider: 'opencode', available: 9, shortfall: 11, retry_min: 9}]}},
      {project: 'Atlas', unit: 'last', revision: 2, git: true, capacity_block: {requested: 10, routes: []}}],
    probes: {git: {state: 'stale'}, opencode: {state: 'unavailable'}, codex: {state: 'passed', checked_at: 1700000000}},
    projects: { Atlas: { codex: 70 } },
    balances: { codex: { used: 70, reserved: 50, available: 0 } },
    recent: [{project: 'Atlas', unit: 'index', resumed_from: 'scan', role: 'review', provider: 'codex', points: 70, fallback: true, revision: 1,
      skipped: [{provider: 'opencode', available: 30, reserved: 50}]},
      {project: 'Atlas', unit: 'legacy', role: 'review', provider: 'codex', points: 1, fallback: true, revision: 1},
      {project: 'Atlas', unit: 'direct', role: 'review', provider: 'codex', points: 1, fallback: true, revision: 1, skipped: []}]
  }
  let available = true
  let tick
  await vm.runInNewContext(source, {
    document: { getElementById: id => fields[id] ??= element(), createElement: element },
    AbortSignal, clearTimeout() {}, setTimeout(fn) { tick = fn },
    fetch: async url => {
      assert.equal(url, '/report')
      return { ok: available, json: async () => report }
    }
  })
  const cli = () => fields.pools.children[0].children[3].textContent
  assert.match(cli(), /CLI version check passed/)
  assert.match(fields.git.textContent, /check expired/)
  assert.equal(fields.scenario.textContent, '<test>')
  assert.match(fields.pools.children[0].children.at(-1).textContent, /short by 20/)
  assert.match(fields.recent.children[0].children[0].textContent, /Resumed from scan/)
  assert.match(fields.recent.children[0].children[1].textContent, /Fallback · Policy 1/)
  assert.match(fields.recent.children[0].children[2].textContent, /Skipped at allocation.*opencode.*30 available, 50 reserved/)
  assert.equal(fields.recent.children[1].children[2].textContent, 'Routing history unavailable')
  assert.equal(fields.recent.children[2].children.length, 2)
  assert.match(fields.pending.children[0].children[1].textContent, /Git checkpoint.*Policy changed/)
  assert.match(fields.pending.children[1].children[1].textContent, /Refresh evidence for contract 3/)
  assert.match(fields.pending.children[1].className, /warning/)
  const details = fields.pending.children.map(row => row.children[1].textContent)
  assert.match(details[0], /Verification history unavailable/)
  assert.doesNotMatch(details[1], /verified locally|history unavailable/)
  assert.match(details[2], /Resume inspection failed/)
  assert.doesNotMatch(details[2], /Awaiting resume/)
  assert.match(fields.pending.children[2].className, /warning/)
  assert.match(details[2], /1 verified locally · 2 self-reported/)
  assert.match(details[3], /0 verified locally · 1 self-reported/)
  assert.doesNotMatch(details[4], /verified locally|history unavailable/)
  assert.match(details[4], /Policy 1 · Reassessed under policy 2/)
  assert.doesNotMatch(details[4], /Policy changed/)
  assert.match(details[4], /20 requested.*codex.*8 available.*12 short/)
  assert.match(fields.pending.children[4].className, /warning/)
  assert.match(details[5], /No later provider/)
  assert.doesNotMatch(details[5], /Awaiting resume/)
  const preview = () => fields.pending.children[4].children[2]?.textContent
  assert.equal(preview(), 'Retry preview (points) · 1–8 → codex (CLI version check passed) / 9 → opencode (CLI could not start)')
  const policyPreview = () => fields.pending.children[0].children[2]?.textContent
  assert.match(policyPreview(), /Contract 4 · Policy 2 preview.*implementation after antigravity.*opencode.*100 available.*→ codex.*0 available, 50 reserved/)
  assert.match(policyPreview(), /opencode.*CLI could not start.*codex.*CLI version check passed/)
  const summary = () => fields['handoff-summary'].textContent
  assert.equal(summary(), '6 pending · 5 flagged · 1 awaiting resume')
  fields.attention.checked = true
  fields.attention.onchange()
  assert.equal(fields.pending.children.length, 5)
  assert.ok(fields.pending.children.every(row => row.className.includes('warning')))
  fields.attention.checked = false
  fields.attention.onchange()
  assert.equal(fields.pending.children.length, 6)
  const project = fields.projects.children[0]
  assert.equal(fields.cpu.textContent, 'CPU unavailable')
  assert.equal(fields.memory.textContent, 'RAM 2.0 GiB available')
  assert.equal(fields.disk.textContent, 'Disk 0.0 GiB available')
  assert.equal(fields.rss.textContent, 'RSS 3.0 MiB')
  assert.equal(fields.peak.textContent, 'Peak 5.0 MiB')
  assert.equal(fields.writes.textContent, 'Writes 8 KiB since first sample')
  assert.equal(fields.rate.textContent, 'Write rate unavailable')
  report.host.process_write_bytes_per_second = 0
  report.host.cpu_percent = 0
  await tick()
  assert.equal(fields.cpu.textContent, 'CPU 0%')
  assert.equal(fields.projects.children[0], project)
  assert.equal(fields.rate.textContent, 'Write rate 0 B/s')
  available = false
  await tick()
  assert.match(fields.signal.textContent, /stale/)
  assert.match(summary(), /^Last known/)
  fields.attention.onchange()
  assert.match(summary(), /^Last known/)
  assert.equal(fields.projects.children[0], project)
  assert.match(cli(), /status stale/)
  assert.equal(fields.cpu.textContent, 'CPU unavailable')
  assert.equal(fields.memory.textContent, 'RAM unavailable')
  assert.equal(fields.rss.textContent, 'RSS unavailable')
  assert.equal(fields.writes.textContent, 'Writes unavailable')
  assert.equal(fields.rate.textContent, 'Write rate unavailable')
  report.host.process_write_bytes_per_second = 1536
  assert.equal(policyPreview(), undefined)
  assert.match(fields.pending.children[0].children[1].textContent, /refresh to review/)
  assert.equal(preview(), undefined)
  available = true
  await tick()
  assert.match(cli(), /version check passed/)
  assert.equal(fields.cpu.textContent, 'CPU 0%')
  assert.equal(fields.rate.textContent, 'Write rate 1.5 KiB/s')
  report.probes.codex = {state: 'unknown'}
  await tick()
  assert.match(cli(), /CLI unknown/)
  assert.match(preview(), /1–8 → codex/)
  assert.match(policyPreview(), /Policy 2 preview.*codex.*CLI unknown/)
  for (const [state, label] of [['timeout', 'CLI version check timed out'], ['stale', 'CLI check expired'], ['failed', 'CLI version check failed']]) {
    report.probes.opencode = {state}
    await tick()
    assert.ok(policyPreview().includes(label))
    assert.ok(preview().includes(label))
  }
  report.pending_handoffs[0].policy_preview.blocker = 'Source route is absent from the approved policy'
  report.pending_handoffs[0].policy_preview.routes = []
  await tick()
  assert.match(fields.pending.children[0].children[1].textContent, /Reassessment blocked/)
  assert.match(policyPreview(), /Source route is absent/)
  assert.doesNotMatch(policyPreview(), /opencode/)
  report.pending_handoffs[4].inspection_failed = true
  await tick()
  assert.equal(preview(), undefined)
  assert.equal(summary(), '6 pending · 5 flagged · 1 awaiting resume')
  report.pending_handoffs[4].inspection_failed = false
  report.pending_handoffs[4].capacity_block.routes = [{provider: 'codex', available: 0, shortfall: 20, retry_min: null}]
  await tick()
  assert.match(preview(), /No capacity available/)
  fields.attention.checked = true
  fields.attention.onchange()
  report.pending_handoffs = [report.pending_handoffs[3]]
  await tick()
  assert.equal(summary(), '1 pending · 0 flagged · 1 awaiting resume')
  assert.match(fields.pending.children[0].textContent, /No flagged/)
  report.pending_handoffs = []
  report.projects = {}
  report.recent = []
  await fields.refresh.onclick()
  assert.match(fields.signal.textContent, /read only/)
  assert.match(fields.projects.children[0].textContent, /No points/)
  assert.match(fields.pending.children[0].textContent, /No outstanding/)
  assert.equal(fields.refresh.disabled, false)
})
