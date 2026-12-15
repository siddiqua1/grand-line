import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { statSync } from 'node:fs'
import { createRequire } from 'node:module'
import { resolve } from 'node:path'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { cpuTicks, walkthroughServer } from './walkthrough-server.mjs'

const { chromium } = createRequire(import.meta.url)('playwright')
const minutes = Number(process.env.GRAND_LINE_SOAK_MINUTES || 10)
assert.ok(Number.isInteger(minutes) && minutes >= 1 && minutes <= 60)

// Inject the visibility transition because headless pages can stay visible together.
async function visibility(page, hidden) {
  await page.evaluate(value => {
    Object.defineProperty(document, 'hidden', {value, configurable:true})
    document.dispatchEvent(new Event('visibilitychange'))
  }, hidden)
}

async function retained(session) {
  await session.send('HeapProfiler.collectGarbage')
  const {usedSize} = await session.send('Runtime.getHeapUsage')
  const {nodes, jsEventListeners} = await session.send('Memory.getDOMCounters')
  return {heapBytes:usedSize, nodes, jsEventListeners}
}

test('open review survives changing activity and a sleeping client', {timeout:(minutes + 1) * 60000}, async t => {
  const {cwd, start, stop} = walkthroughServer(t, 'release')
  const {origin, pid} = await start(cwd, '--catch-up')
  const db = resolve(cwd, 'grand-line-catch-up.sqlite')
  const browser = await chromium.launch()
  t.after(() => browser.close())
  const desktop = await browser.newPage()
  const phone = await browser.newPage({viewport:{width:390,height:844}})
  const errors = []
  const sessions = []
  for (const page of [desktop,phone]) {
    page.setDefaultTimeout(10000)
    page.on('pageerror', error => errors.push(error.message))
    await page.goto(origin + '/#Relay')
    await page.getByText('Inspect sample evidence').click()
    await page.getByRole('button', {name:'Log Pose'}).click()
    await page.getByRole('button', {name:'Sample result blocked'}).click()
    sessions.push(await page.context().newCDPSession(page))
  }
  const get = async () => {
    const reply = await fetch(origin + '/api/state', {signal:AbortSignal.timeout(5000)})
    assert.equal(reply.status, 200)
    return reply.json()
  }
  const initial = await get()
  const hz = process.platform === 'linux' ? Number(execFileSync('getconf', ['CLK_TCK'])) : null
  const baseline = hz && cpuTicks(pid)
  let phoneReads = 0
  let activeReads = 0
  phone.on('request', req => { if (req.url() === origin + '/api/state') phoneReads++ })
  desktop.on('request', req => { if (req.url() === origin + '/api/state') activeReads++ })
  const startTime = performance.now()
  let lastPeak = 0
  const sample = async minute => {
    const {host} = await get()
    if (host.process_peak_rss_bytes != null) {
      assert.ok(host.process_peak_rss_bytes >= lastPeak)
      assert.ok(host.process_peak_rss_bytes >= (host.process_rss_bytes ?? 0))
      lastPeak = host.process_peak_rss_bytes
    }
    const [active, sleeping] = await Promise.all(sessions.map(retained))
    const seconds = (performance.now() - startTime) / 1000
    console.log(JSON.stringify({minute, seconds, activeReads, phoneReads, active, sleeping,
      serverRss:host.process_rss_bytes, peakRss:host.process_peak_rss_bytes,
      serverCpuSeconds:hz && (cpuTicks(pid) - baseline) / hz,
      serverWrites:host.process_write_bytes_since_baseline, dbBytes:statSync(db).size}))
  }
  await sample(0)
  let revision = initial.projects[0].revision
  for (let minute = 1; minute <= minutes; minute++) {
    await visibility(phone, true)
    const reads = phoneReads
    const target = startTime + minute * 60000
    for (const [i, command] of ['pause','resume'].entries()) {
      await delay(Math.max(0, target - 50000 + i * 30000 - performance.now()))
      const reply = await fetch(origin + '/api/action', {
        method:'POST', headers:{Origin:origin,'Content-Type':'application/json'},
        body:JSON.stringify({workspace:initial.workspace,project:'Atlas',revision,command}),
        signal:AbortSignal.timeout(5000)
      })
      assert.equal(reply.status, 200)
      revision++
      await desktop.locator('#projects a[href="#Atlas"]').getByText(command === 'pause' ? /paused/ : /resumed/).waitFor()
    }
    await delay(Math.max(0, target - 3000 - performance.now()))
    assert.equal(phoneReads, reads)
    await visibility(phone, false)
    for (const page of [desktop,phone]) {
      await page.locator('#projects a[href="#Atlas"]').getByText(new RegExp((revision-1) + ' unread')).waitFor()
      assert.equal(await page.locator('.inputs[open]').count(), 1)
      await page.getByText('Blocked by 25 s outage').waitFor()
    }
    await delay(Math.max(0, target - performance.now()))
    await sample(minute)
    assert.deepEqual(errors, [])
  }
  await browser.close()
  await stop()
  await start(cwd, '--catch-up')
  const restored = await get()
  assert.equal(restored.workspace, initial.workspace)
  assert.equal(restored.projects[0].revision, revision)
  assert.deepEqual(restored.projects.slice(1), initial.projects.slice(1))
  assert.deepEqual(restored.capacity, initial.capacity)
})
