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
    simulation: '<test>', active_revision: 2,
    pending_handoffs: [{project: 'Atlas', unit: 'scan', revision: 1, git: true},
      {project: 'Atlas', unit: 'verify', revision: 2, git: true, contract: 3, needs_evidence: true}],
    projects: { Atlas: { codex: 70 } },
    balances: { codex: { used: 70, reserved: 50, available: 0 } },
    recent: [{project: 'Atlas', unit: 'index', resumed_from: 'scan', role: 'review', provider: 'codex', points: 70, fallback: true, revision: 1}]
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
  assert.equal(fields.scenario.textContent, '<test>')
  assert.match(fields.pools.children[0].children.at(-1).textContent, /short by 20/)
  assert.match(fields.recent.children[0].children[0].textContent, /Resumed from scan/)
  assert.match(fields.recent.children[0].children[1].textContent, /Fallback · Policy 1/)
  assert.match(fields.pending.children[0].children[1].textContent, /Git checkpoint.*Policy changed/)
  assert.match(fields.pending.children[1].children[1].textContent, /Refresh evidence for contract 3/)
  assert.match(fields.pending.children[1].className, /warning/)
  const project = fields.projects.children[0]
  available = false
  await tick()
  assert.match(fields.signal.textContent, /stale/)
  assert.equal(fields.projects.children[0], project)
  available = true
  report.pending_handoffs = []
  report.projects = {}
  report.recent = []
  await fields.refresh.onclick()
  assert.match(fields.signal.textContent, /read only/)
  assert.match(fields.projects.children[0].textContent, /No points/)
  assert.match(fields.pending.children[0].textContent, /No outstanding/)
  assert.equal(fields.refresh.disabled, false)
})
