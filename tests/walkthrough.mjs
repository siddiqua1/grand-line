import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync, statSync } from 'node:fs'
import { createRequire } from 'node:module'
import { resolve } from 'node:path'
import test from 'node:test'

const { chromium } = createRequire(import.meta.url)('playwright')
const origin = 'http://127.0.0.1:4783'

test('walkthrough keeps the winning answer across a stale tab and server restart', {timeout: 30000}, async t => {
  const cwd = mkdtempSync(resolve('target/walkthrough-'))
  let child
  async function start(directory = cwd) {
    child = spawn(resolve('target/debug/grand-line'), ['walkthrough'], { cwd: directory })
    const [line] = await once(child.stdout, 'data', {signal: AbortSignal.timeout(3000)})
    assert.match(String(line), /Grand Line walkthrough/)
  }
  async function stop() {
    if (child?.exitCode === null && !child.signalCode) {
      const done = once(child, 'exit')
      child.kill()
      await done
    }
  }
  let browser
  t.after(async () => {
    await browser?.close()
    await stop()
    rmSync(cwd, {recursive: true})
  })
  await start()
  browser = await chromium.launch()
  const errors = []
  const page = await browser.newPage()
  const stale = await browser.newPage()
  for (const tab of [page, stale]) {
    await tab.clock.install({time: new Date('2026-01-01T00:00:00Z')})
    await tab.clock.pauseAt(new Date('2026-01-01T00:01:00Z'))
    tab.on('pageerror', error => errors.push(error.message))
    tab.setDefaultTimeout(3000)
    await tab.goto(origin)
    await tab.getByText('3 awaiting', {exact:false}).waitFor()
  }
  const separate = mkdtempSync(resolve(cwd, 'second-'))
  await stop()
  await start(separate)
  await stale.getByRole('button', {name: /Prefix index/}).click()
  await stale.getByText(/workspace or sample criteria changed/).waitFor()
  assert.ok(await stale.getByText('Pause', {exact:true}).isDisabled())
  const untouched = await (await fetch(origin + '/api/state')).json()
  assert.equal(untouched.projects[0].revision, 1)
  assert.equal(untouched.projects[0].choice, null)
  await stale.getByText('Reload walkthrough').click()
  await stale.getByText(/3 awaiting/).waitFor()
  await stop()
  await start()
  await stale.clock.fastForward(5000)
  await stale.getByText(/workspace or sample criteria changed/).waitFor()
  await stale.getByText('Reload walkthrough').click()
  await stale.getByText(/3 awaiting/).waitFor()
  await page.getByText('Mark as read').click()
  await page.getByText('Read through r1').waitFor()
  assert.equal(await page.locator('#inbox li').count(), 3)
  await page.getByText('Log Pose').click()
  await page.getByText('Inspect sample evidence').click()
  await page.getByText(/Full text also/).waitFor()
  for (const width of [320, 390, 768, 1024, 1440]) {
    await page.setViewportSize({width, height: 800})
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'overflow at ' + width)
  }
  await page.getByRole('button', {name:/Prefix index/}).click()
  await page.getByText(/Saved locally/).waitFor()
  await page.getByText('Fail · No match').waitFor()
  await page.getByText(/1 for review/).waitFor()
  await stale.getByRole('button', {name:/Full text/}).click()
  await stale.getByText(/Action declined/).waitFor()
  await stale.getByText('Prefix index selected', {exact:true}).first().waitFor()
  await stop()
  await page.getByText('Refresh', {exact:true}).click()
  await page.getByText(/Could not confirm/).waitFor()
  assert.ok(await page.getByText('Reopen decision').isDisabled())
  await start()
  await page.reload()
  await page.getByText('Atlas · r2').waitFor()
  await page.getByText('Fail · No match').waitFor()
  await page.getByText('Reopen decision').click()
  await page.getByText('Atlas · r3').waitFor()
  assert.equal(await page.locator('.results').count(), 0)
  await page.getByRole('button', {name:/Full text/}).click()
  await page.getByText('2 of 2 checks passed').waitFor()
  assert.equal(await page.locator('.results .passed').count(), 2)
  await page.locator('nav a[href="#Relay"]').click()
  await page.getByText('Pause', {exact:true}).click()
  await page.getByText('Resume', {exact:true}).click()
  await page.getByText('Relay · r3').waitFor()
  await page.getByRole('button', {name: /2 minutes/}).click()
  await page.getByText(/Fail · Delivered/).waitFor()
  await page.getByText('Mark as read').click()
  await page.getByText('Read through r4').waitFor()
  await page.reload()
  await page.getByText('Read through r4').waitFor()
  assert.match(await page.locator('#inbox li').first().innerText(), /Relay · Check failed/)
  await page.setViewportSize({width: 320, height: 720})
  await page.getByRole('button', {name: 'Inbox · 2'}).click()
  assert.equal(await page.evaluate(() => document.activeElement.id), 'decisions')
  const prism = page.locator('#inbox a[href="#Prism"]')
  await prism.focus()
  await page.keyboard.press('Enter')
  await page.getByText('Prism · r1').waitFor()
  assert.equal(await page.evaluate(() => document.activeElement.id), 'focus')
  await stale.getByText('Inspect sample evidence').click()
  await stale.clock.fastForward(5000)
  await stale.getByText(/Atlas changed to r4/).waitFor()
  assert.ok(await stale.getByText('Reopen decision').isDisabled())
  await stale.getByText('Log Pose').click()
  assert.ok(await stale.getByText('Reopen decision').isDisabled())
  await stale.getByText('Review latest').click()
  await stale.getByText('Atlas · r4').waitFor()
  assert.equal(await stale.locator('details[open]').count(), 1)
  await stale.getByText('Reopen decision').focus()
  await page.getByRole('button', {name: /Overlay/}).click()
  await page.getByText('2 of 2 checks passed').waitFor()
  await stale.clock.fastForward(5000)
  await stale.locator('nav a[href="#Prism"]').getByText('Sample checks passed').waitFor()
  assert.equal(await stale.evaluate(() => document.activeElement.textContent), 'Reopen decision')
  assert.equal(await stale.locator('details[open]').count(), 1)
  const path = resolve(cwd, 'grand-line-walkthrough.sqlite')
  const bytes = readFileSync(path)
  const modified = statSync(path, {bigint: true}).mtimeNs
  for (let i = 0; i < 25; i++) {
    const response = await fetch(origin + '/api/state')
    assert.equal((await response.json()).projects[0].revision, 4)
  }
  assert.deepEqual(readFileSync(path), bytes)
  assert.equal(statSync(path, {bigint: true}).mtimeNs, modified)
  await stop()
  await stale.clock.fastForward(5000)
  await stale.getByText(/Could not confirm/).waitFor()
  assert.ok(await stale.getByText('Reopen decision').isDisabled())
  await start()
  await stale.clock.fastForward(5000)
  await stale.getByText(/Auto-refresh on/).waitFor()
  assert.ok(await stale.getByText('Reopen decision').isEnabled())
  let reads = 0
  stale.on('request', request => {
    if (request.url() === origin + '/api/state') reads++
  })
  const visibility = hidden => stale.evaluate(value => {
    Object.defineProperty(document, 'hidden', {value, configurable: true})
    document.dispatchEvent(new Event('visibilitychange'))
  }, hidden)
  await visibility(true)
  await stale.clock.fastForward(15000)
  assert.equal(reads, 0)
  const [response] = await Promise.all([stale.waitForResponse(origin + '/api/state'), visibility(false)])
  assert.equal(response.status(), 200)
  assert.equal(reads, 1)
  await response.finished()
  const held = Promise.withResolvers()
  const intercepted = Promise.withResolvers()
  await stale.route('**/api/state', async route => {
    const old = await route.fetch()
    intercepted.resolve()
    await held.promise
    await route.fulfill({response: old})
  }, {times: 1})
  await stale.clock.fastForward(5000)
  await intercepted.promise
  await stale.getByText('Reopen decision').click()
  await stale.getByText('Atlas · r5').waitFor()
  held.resolve()
  await stale.clock.fastForward(5000)
  await stale.getByText('Atlas · r5').waitFor()
  assert.equal(await stale.locator('#notice').isVisible(), false)
  assert.deepEqual(errors, [])
})
