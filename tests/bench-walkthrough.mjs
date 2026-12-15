import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync, statSync } from 'node:fs'
import { resolve } from 'node:path'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { walkthroughServer } from './walkthrough-server.mjs'

async function sample(origin) {
  const response = await fetch(origin + '/api/state', {signal: AbortSignal.timeout(3000)})
  assert.equal(response.status, 200)
  return response.json()
}

function cpuTicks(pid) {
  const stat = readFileSync('/proc/' + pid + '/stat', 'utf8')
  const fields = stat.slice(stat.lastIndexOf(')') + 2).split(' ')
  return Number(fields[11]) + Number(fields[12])
}

test('measure release walkthrough using a disposable saved database', {timeout: 60000}, async t => {
  const {cwd, start} = walkthroughServer(t, 'release')
  const {pid, origin} = await start()
  for (let i = 0; i < 10; i++) await sample(origin)
  const path = resolve(cwd, 'grand-line-walkthrough.sqlite')
  const original = readFileSync(path)
  const modified = statSync(path, {bigint:true}).mtimeNs
  const before = await sample(origin)
  const hz = process.platform === 'linux' ? Number(execFileSync('getconf', ['CLK_TCK'])) : null
  const ticks = hz && cpuTicks(pid)
  const idleStart = performance.now()
  await delay(5000)
  const elapsed = performance.now() - idleStart
  const idlePercent = hz && (cpuTicks(pid) - ticks) * 100000 / hz / elapsed
  const times = []
  for (let i = 0; i < 1000; i++) {
    const start = performance.now()
    const snapshot = await sample(origin)
    times.push(performance.now() - start)
    assert.equal(snapshot.workspace, before.workspace)
  }
  const after = await sample(origin)
  assert.deepEqual(after.projects, before.projects)
  assert.deepEqual(readFileSync(path), original)
  assert.equal(statSync(path, {bigint:true}).mtimeNs, modified)
  times.sort((a, b) => a - b)
  const writes = state => state.host.process_write_bytes_since_baseline
  t.diagnostic(JSON.stringify({
    idleSeconds: elapsed / 1000, idlePercent, ticksPerSecond: hz,
    requests: times.length, medianMs: times[499], p95Ms: times[949], p99Ms: times[989],
    serverRssBytes: after.host.process_rss_bytes, peakRssBytes: after.host.process_peak_rss_bytes,
    serverWriteBytes: writes(before) == null || writes(after) == null ? null : writes(after) - writes(before)
  }))
})
