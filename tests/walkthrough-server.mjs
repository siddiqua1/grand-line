import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, rmSync } from 'node:fs'
import { resolve } from 'node:path'

export const origin = 'http://127.0.0.1:4783'

export function walkthroughServer(t, profile) {
  const cwd = mkdtempSync(resolve('target/walkthrough-'))
  let child
  async function start(directory = cwd, ...options) {
    child = spawn(resolve('target', profile, 'grand-line'), ['walkthrough', ...options], {cwd: directory})
    const signal = AbortSignal.timeout(5000)
    const ready = await Promise.race([
      once(child.stdout, 'data', {signal}).then(([line]) => String(line).includes('Grand Line walkthrough at ' + origin)),
      once(child, 'exit', {signal}).then(() => false)
    ])
    if (!ready) throw Error('Walkthrough startup failed. Check that port 4783 is free.')
    return child.pid
  }
  async function stop(signal = 'SIGTERM') {
    if (child?.exitCode === null && !child.signalCode) {
      const done = once(child, 'exit')
      child.kill(signal)
      await done
    }
  }
  t.after(async () => {
    await stop()
    rmSync(cwd, {recursive: true})
  })
  return {cwd, start, stop}
}
