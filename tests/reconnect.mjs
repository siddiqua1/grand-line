import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { readFileSync, statSync } from 'node:fs'
import { resolve } from 'node:path'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { walkthroughServer } from './walkthrough-server.mjs'

const { chromium } = createRequire(import.meta.url)('playwright')
const minutes = Number(process.env.GRAND_LINE_OUTAGE_MINUTES ?? 1)
assert.ok(Number.isInteger(minutes) && minutes >= 1 && minutes <= 120)

test('an open review reconciles a committed answer across a real outage', {timeout:(minutes + 2) * 60000}, async t => {
  const {cwd, start, stop} = walkthroughServer(t, 'release')
  const {origin} = await start(cwd, '--catch-up')
  const path = resolve(cwd, 'grand-line-catch-up.sqlite')
  const browser = await chromium.launch()
  t.after(() => browser.close())
  const reader = await browser.newPage({viewport:{width:390,height:844}})
  reader.setDefaultTimeout(10000)
  let posts = 0
  let reads = 0
  const errors = []
  reader.on('pageerror', e => errors.push(e.message))
  reader.on('request', req => {
    if (req.method() === 'POST') posts++
    if (req.url() === origin + '/api/state') reads++
  })
  await reader.goto(origin + '/#Relay')
  await reader.getByRole('button', {name:'Log Pose'}).click()
  await reader.getByRole('button', {name:'Sample result blocked'}).click()
  await reader.getByText('Blocked by 25 s outage').waitFor()
  // The server commits, but the tab never receives its reply.
  await reader.route('**/api/action', async route => {
    const reply = await route.fetch()
    assert.equal(reply.status(), 200)
    assert.equal((await reply.json()).projects[1].revision, 3)
    await stop('SIGKILL')
    await route.abort()
  }, {times:1})
  await reader.getByRole('button', {name:'Reopen decision'}).click()
  await reader.getByText(/Save unconfirmed/).waitFor()
  const before = readFileSync(path)
  const modified = statSync(path, {bigint:true}).mtimeNs
  const startReads = reads
  for (let minute = 1; minute <= minutes; minute++) {
    await delay(60000)
    assert.equal(posts, 1)
    assert.ok(await reader.getByRole('button', {name:'Reopen decision'}).isDisabled())
    assert.equal(statSync(path, {bigint:true}).mtimeNs, modified)
    const retries = reads - startReads
    assert.ok(retries > 0 && retries <= 3 + minute * 2)
    if (minute % 10 === 0 || minute === minutes) console.log({minute, retries, posts})
  }
  assert.deepEqual(readFileSync(path), before)
  await start(cwd, '--catch-up')
  const writer = await browser.newPage()
  writer.setDefaultTimeout(10000)
  await writer.goto(origin + '/#Relay')
  await writer.getByText('Relay · r3').waitFor()
  await writer.getByRole('button', {name:/30 seconds/}).click()
  await writer.getByText('2 of 2 checks passed').waitFor()
  await reader.locator('#reason').getByText(/decision reopened.*r3.*matches your request.*changed to r4/).waitFor({timeout:45000})
  await reader.getByText('Blocked by 25 s outage').waitFor()
  assert.ok(await reader.getByRole('button', {name:'Reopen decision'}).isDisabled())
  await reader.getByRole('button', {name:'Review latest'}).click()
  await reader.getByText('Relay · r4').waitFor()
  await reader.getByText('2 of 2 checks passed').waitFor()
  assert.equal(posts, 1)
  assert.deepEqual(errors, [])
  await stop('SIGKILL')
  await start(cwd, '--catch-up')
  await reader.reload()
  await reader.getByText('Relay · r4').waitFor()
  await reader.getByText('2 of 2 checks passed').waitFor()
  assert.equal(posts, 1)
  assert.equal(await reader.locator('#notice').isVisible(), false)
})
