import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'

test('approval hints disappear on disconnect and during replay', async () => {
  const fields = {}
  const element = () => ({
    classList: { toggle() {}, add() {} },
    append() {},
    replaceChildren(...children) { this.children = children }
  })
  const calls = []
  let tick, page
  const source = readFileSync(new URL('../ui/live.js', import.meta.url), 'utf8')
  const context = {
    AbortSignal,
    document: {
      getElementById: id => fields[id] ??= element(),
      createElement: element
    },
    fetch: async url => {
      calls.push(url)
      return { ok: !!page, json: async () => page }
    },
    setTimeout: next => { tick = next }
  }
  const event = (revision, state) => ({ revision, state, goal: 'fixture', observed_at: 100 })
  page = { reset: true, head: 1, events: [event(1, 'Awaiting decision')] }
  await vm.runInNewContext(source, context)
  assert.match(fields.next.textContent, /approve 1/)
  page = null
  await tick()
  assert.equal(fields.next.textContent, '')
  assert.match(fields.signal.textContent, /Disconnected/)
  page = { head: 3, events: [event(2, 'Ready for probe')] }
  await tick()
  assert.equal(fields.next.textContent, '')
  assert.match(fields.signal.textContent, /Catching up/)
  page = { head: 3, events: [event(3, 'Git probe started')] }
  await tick()
  assert.match(fields.next.textContent, /cancel 3/)
  assert.match(fields.next.textContent, /recover 3/)
  page = { head: 4, events: [event(4, 'Git version probe passed')] }
  await tick()
  assert.match(fields.evidence.textContent, /Verified/)
  assert.equal(fields.timeline.children.length, 4)
  assert.deepEqual(calls, ['/events', '/events?after=1', '/events?after=1', '/events?after=2', '/events?after=3'])
})
