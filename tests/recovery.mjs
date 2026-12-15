import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { DatabaseSync } from 'node:sqlite'
import { resolve } from 'node:path'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { walkthroughServer } from './walkthrough-server.mjs'

async function snapshot(origin) {
  const reply = await fetch(origin + '/api/state', {signal: AbortSignal.timeout(3000)})
  assert.equal(reply.status, 200)
  const {projects, activity, capacity, workspace} = await reply.json()
  return {projects, activity, capacity, workspace}
}

function submit(origin, workspace, choice) {
  return fetch(origin + '/api/action', {
    method: 'POST', headers: {Origin:origin, 'Content-Type':'application/json'},
    body: JSON.stringify({workspace, project:'Atlas', revision:1, command:{choose:choice}}),
    signal: AbortSignal.timeout(8000)
  })
}

// In rollback journal mode the pending writer excludes new readers while an
// existing reader holds the old snapshot. This lets us interrupt a real save.
async function waitForPendingWriter(reader) {
  const deadline = performance.now() + 3000
  while (performance.now() < deadline) {
    try {
      reader.prepare('SELECT revision FROM demo_project').get()
    } catch (error) {
      if (error.errcode === 5) return // SQLITE_BUSY
      throw error
    }
    await delay(5)
  }
  assert.fail('No writer reached the commit barrier')
}

test('recover an interrupted decision before and after commit', {timeout: 20000}, async t => {
  const {cwd, start, stop} = walkthroughServer(t, 'debug')
  const {origin} = await start()
  const before = await snapshot(origin)
  const path = resolve(cwd, 'grand-line-walkthrough.sqlite')
  // Separate processes keep SQLite from sharing locks between the two readers.
  const held = spawn(process.execPath, ['--input-type=module', '-e', `
    import { DatabaseSync } from 'node:sqlite'
    const db = new DatabaseSync('grand-line-walkthrough.sqlite', {readOnly:true})
    db.exec('BEGIN')
    db.prepare('SELECT revision FROM demo_project').get()
    console.log('ready')
    process.stdin.resume()
  `], {cwd})
  const observer = new DatabaseSync(path)
  try {
    await once(held.stdout, 'data', {signal:AbortSignal.timeout(3000)})
    assert.equal(observer.prepare('PRAGMA journal_mode').get().journal_mode, 'delete')
    observer.exec('PRAGMA busy_timeout = 0')
    const pending = submit(origin, before.workspace, 0).then(response => response.status, () => 'disconnected')
    await waitForPendingWriter(observer)
    await stop('SIGKILL')
    assert.equal(await pending, 'disconnected')
  } finally {
    observer.close()
    if (held.exitCode === null) {
      const done = once(held, 'exit')
      held.stdin.end()
      await done
    }
  }
  await start()
  assert.deepEqual(await snapshot(origin), before)
  const fault = new DatabaseSync(path)
  try {
    fault.exec("CREATE TRIGGER reject_event BEFORE INSERT ON demo_activity BEGIN SELECT RAISE(ABORT, 'forced write failure'); END")
    const failed = await submit(origin, before.workspace, 1)
    assert.equal(failed.status, 503)
    assert.equal(await failed.text(), '')
    assert.deepEqual(await snapshot(origin), before)
    fault.exec('DROP TRIGGER reject_event')
  } finally {
    fault.close()
  }
  const replies = await Promise.all([submit(origin, before.workspace, 0), submit(origin, before.workspace, 1)])
  assert.deepEqual(replies.map(r => r.status).sort(), [200,409])
  const winner = replies.findIndex(r => r.ok)
  await Promise.all(replies.map(r => r.arrayBuffer()))
  await stop('SIGKILL')
  await start()
  const after = await snapshot(origin)
  assert.equal(after.projects[0].revision, 2)
  assert.equal(after.projects[0].choice, winner)
  assert.equal(after.projects[0].evidence.passed, winner === 1)
  assert.equal(after.activity.length, before.activity.length + 1)
  assert.equal(after.activity[0].choice, winner)
  assert.deepEqual(after.capacity, before.capacity)
  const verify = new DatabaseSync(path, {readOnly:true})
  try {
    assert.equal(verify.prepare('PRAGMA integrity_check').get().integrity_check, 'ok')
    assert.equal(verify.prepare('SELECT count(*) AS n FROM demo_evidence').get().n, 1)
  } finally {
    verify.close()
  }
})

test('conditional polling invalidates on local and external commits and server restart', async t => {
  const {cwd, start, stop} = walkthroughServer(t, 'debug')
  const {origin} = await start()
  const read = async version => {
    const headers = version ? {'X-Grand-Line-Version':version} : {}
    const response = await fetch(origin + '/api/state', {headers})
    assert.equal(response.status, 200)
    return response.json()
  }
  const initial = await read()
  assert.ok(initial.version)
  const same = await read(initial.version)
  assert.equal(same.unchanged, true)
  assert.equal(same.version, initial.version)
  assert.equal(same.projects, undefined)
  assert.ok(same.host)
  assert.ok(Number.isInteger(same.sampled_at))
  assert.equal((await read('unknown')).projects.length, 3)
  const local = await fetch(origin + '/api/action', {
    method:'POST', headers:{Origin:origin,'Content-Type':'application/json'},
    body:JSON.stringify({workspace:initial.workspace,project:'Atlas',revision:1,command:'seen'})
  })
  assert.equal(local.status, 200)
  const seen = await read(initial.version)
  assert.equal(seen.projects[0].unread, 0)
  assert.notEqual(seen.version, initial.version)
  const writer = new DatabaseSync(resolve(cwd, 'grand-line-walkthrough.sqlite'))
  try {
    writer.exec("UPDATE demo_start_view SET project='Relay', version=version+1")
  } finally {
    writer.close()
  }
  const modified = await read(seen.version)
  assert.equal(modified.start_view.project, 'Relay')
  assert.notEqual(modified.version, seen.version)
  assert.equal((await read(modified.version)).unchanged, true)
  await stop()
  await start()
  const restored = await read(modified.version)
  assert.equal(restored.workspace, initial.workspace)
  assert.deepEqual(restored.projects, modified.projects)
  assert.notEqual(restored.version, modified.version)
})

test('retry guidance keeps the selected mode when the port is busy', async t => {
  const {cwd,start} = walkthroughServer(t, 'debug')
  const {origin} = await start(cwd, '--catch-up')
  const before = await snapshot(origin)
  for (const mode of [[], ['--catch-up'], ['--scratch']]) {
    const command = ['walkthrough', ...mode, '--port']
    const blocked = spawnSync(resolve('target', 'debug', 'grand-line'), [...command, new URL(origin).port],
      {cwd, encoding:'utf8', timeout:3000})
    assert.ok(blocked.status > 0)
    assert.ok(blocked.stderr.includes([...command, '0'].join(' ')), blocked.stderr)
  }
  const alternate = walkthroughServer(t, 'debug')
  const second = await alternate.start(cwd, '--catch-up')
  assert.notEqual(second.origin, origin)
  assert.deepEqual(await snapshot(second.origin), before)
  await alternate.stop()
})
