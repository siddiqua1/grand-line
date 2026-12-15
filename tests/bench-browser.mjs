import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import test from 'node:test'
import { walkthroughServer } from './walkthrough-server.mjs'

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
