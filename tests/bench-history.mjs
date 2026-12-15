import assert from 'node:assert/strict'
import { DatabaseSync } from 'node:sqlite'
import { readFileSync, statSync } from 'node:fs'
import { resolve } from 'node:path'
import test from 'node:test'
import { walkthroughServer } from './walkthrough-server.mjs'

async function get(origin, path) {
  const response = await fetch(origin + path, {signal: AbortSignal.timeout(5000)})
  assert.equal(response.status, 200)
  return response.json()
}

test('ten concurrent readers with a long gap since the last decision', {timeout: 60000}, async t => {
  const {cwd, start, stop} = walkthroughServer(t, 'release')
  const {origin} = await start()
  const {workspace} = await get(origin, '/api/state')
  const answer = await fetch(origin + '/api/action', {
    method: 'POST', headers: {'Content-Type':'application/json', Origin: origin},
    body: JSON.stringify({workspace, project:'Atlas', revision:1, command:{choose:1}})
  })
  assert.equal((await answer.json()).projects[0].evidence.passed, true)
  await stop()
  const path = resolve(cwd, 'grand-line-walkthrough.sqlite')
  const db = new DatabaseSync(path)
  try {
    // Populate the disposable file in one transaction to avoid thousands of commits.
    db.exec(`
      BEGIN;
      WITH RECURSIVE revisions(r) AS (
        SELECT 3 UNION ALL SELECT r+1 FROM revisions WHERE r < 20002
      )
      INSERT INTO demo_activity(project,revision,event,choice)
      SELECT 'Atlas',r,CASE WHEN r % 2 THEN 'paused' ELSE 'resumed' END,1 FROM revisions;
      UPDATE demo_activity SET observed_at=1700000000 WHERE project='Atlas' AND revision=2;
      UPDATE demo_project SET revision=20002 WHERE project='Atlas';
      COMMIT;
    `)
  } finally {
    db.close()
  }
  await start()
  const before = await get(origin, '/api/state')
  const original = readFileSync(path)
  const modified = statSync(path, {bigint:true}).mtimeNs
  const times = []
  const run = async index => {
    for (let i = 0; i < 25; i++) {
      const decisions = index % 3 === 0
      const history = index % 3 === 1
      const cursor = 20002 - 800 * i
      const start = performance.now()
      const result = await get(origin, history || decisions ? '/api/history/Atlas/' + cursor + (decisions ? '/decisions' : '') : '/api/state')
      times.push(performance.now() - start)
      assert.equal(result.workspace, workspace)
      if (decisions) {
        assert.equal(result.events.length, 1)
        assert.equal(result.events[0].revision, 2)
        assert.equal(result.events[0].evidence.passed, true)
        assert.equal(result.next, null)
      } else if (history) {
        assert.equal(result.events.length, 10)
        assert.equal(result.events[0].revision, cursor)
      } else {
        assert.equal(result.projects[0].revision, 20002)
        assert.equal(result.projects[0].decision_revision, 2)
        assert.equal(result.projects[0].checked_at, 1700000000)
        assert.notEqual(result.projects[0].updated, result.projects[0].checked_at)
        assert.equal(result.projects[0].evidence.passed, true)
        assert.equal(result.activity.length, 32)
      }
    }
  }
  await Promise.all(Array.from({length: 10}, (_, i) => run(i)))
  const after = await get(origin, '/api/state')
  assert.deepEqual(after.projects, before.projects)
  assert.deepEqual(readFileSync(path), original)
  assert.equal(statSync(path, {bigint:true}).mtimeNs, modified)
  times.sort((a, b) => a - b)
  const writes = state => state.host.process_write_bytes_since_baseline
  t.diagnostic(JSON.stringify({
    requests: times.length, medianMs: times[124], p95Ms: times[237], p99Ms: times[247],
    databaseBytes: original.length, peakRssBytes: after.host.process_peak_rss_bytes,
    serverWriteBytes: writes(before) == null || writes(after) == null ? null : writes(after) - writes(before)
  }))
})
