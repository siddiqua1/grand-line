import assert from 'node:assert/strict'
import { readFileSync, statSync } from 'node:fs'
import { resolve } from 'node:path'
import { execFileSync } from 'node:child_process'
import { createRequire } from 'node:module'
import test from 'node:test'
import { cpuTicks, walkthroughServer } from './walkthrough-server.mjs'

const { chromium } = createRequire(import.meta.url)('playwright')

test('warm navigation to usable fleet and decision controls', {timeout: 60000}, async t => {
  const {origin} = await walkthroughServer(t, 'release').start()
  const browser = await chromium.launch()
  t.after(() => browser.close())
  for (const width of [390, 1280]) {
    const page = await browser.newPage({viewport: {width, height: 860}})
    page.setDefaultTimeout(3000)
    const times = []
    for (let i = 0; i <= 20; i++) {
      await page.goto(origin, {waitUntil: 'domcontentloaded'})
      const ready = await page.evaluate(async () => {
        const usable = () => document.querySelectorAll('#projects a').length === 3 &&
          document.querySelectorAll('#inbox li').length === 3 &&
          document.querySelectorAll('.choices button:enabled').length === 2
        while (!usable()) {
          if (performance.now() > 3000) throw Error('Dashboard did not become usable')
          await new Promise(requestAnimationFrame)
        }
        await new Promise(requestAnimationFrame)
        return performance.now()
      })
      assert.ok(await page.getByRole('button', {name: /Prefix index/}).isEnabled())
      if (i > 0) times.push(ready)
    }
    times.sort((a, b) => a - b)
    t.diagnostic(JSON.stringify({width, opens: times.length, medianMs: times[9], p95Ms: times[18], maxMs: times[19]}))
    await page.close()
  }
})

test('idle dashboard with saved catch-up state', {timeout:90000}, async t => {
  const {cwd,start} = walkthroughServer(t, 'release')
  const {origin,pid} = await start(cwd, '--catch-up')
  const browser = await chromium.launch()
  t.after(() => browser.close())
  const page = await browser.newPage()
  await page.goto(origin)
  await page.getByText('Atlas · r3').waitFor()
  const path = resolve(cwd, 'grand-line-catch-up.sqlite')
  const original = readFileSync(path)
  const modified = statSync(path, {bigint:true}).mtimeNs
  const hz = process.platform === 'linux' ? Number(execFileSync('getconf', ['CLK_TCK'])) : null
  const startTicks = hz && cpuTicks(pid)
  const before = await (await fetch(origin + '/api/state')).json()
  await page.evaluate(() => {
    window.mutations = {}
    new MutationObserver(rows => {
      for (const row of rows) {
        const key = row.target.id || row.target.tagName
        mutations[key] = (mutations[key] || 0) + 1
      }
    }).observe(document.body, {childList:true, subtree:true})
  })
  const startTime = performance.now()
  const sizes = []
  for (let i = 0; i < 12; i++) {
    const response = await page.waitForResponse(origin + '/api/state', {timeout:12000})
    const body = await response.body()
    assert.equal(JSON.parse(body).unchanged, true)
    sizes.push(body.length)
  }
  const elapsed = performance.now() - startTime
  const cpuPercent = hz && (cpuTicks(pid) - startTicks) * 100000 / hz / elapsed
  const after = await (await fetch(origin + '/api/state')).json()
  const mutations = await page.evaluate(() => window.mutations)
  for (const id of ['machine','process','projects','review','preference','save-view']) {
    assert.equal(mutations[id], undefined, id + ' changed during idle polling')
  }
  assert.deepEqual(after.projects, before.projects)
  assert.deepEqual(readFileSync(path), original)
  assert.equal(statSync(path, {bigint:true}).mtimeNs, modified)
  const writes = state => state.host.process_write_bytes_since_baseline
  t.diagnostic(JSON.stringify({
    seconds:elapsed/1000, polls:sizes.length, responseBytes:sizes.reduce((a,b) => a+b,0),
    mutations, cpuPercent, ticksPerSecond:hz, serverRssBytes:after.host.process_rss_bytes,
    serverWriteBytes:writes(after) == null || writes(before) == null ? null : writes(after) - writes(before)
  }))
})
