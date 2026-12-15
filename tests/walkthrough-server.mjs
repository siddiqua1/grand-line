import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { resolve } from 'node:path'

export function cpuTicks(pid) {
  const stat = readFileSync('/proc/' + pid + '/stat', 'utf8')
  const fields = stat.slice(stat.lastIndexOf(')') + 2).split(' ')
  return Number(fields[11]) + Number(fields[12])
}

export function walkthroughServer(t, profile) {
  const cwd = mkdtempSync(resolve('target/walkthrough-'))
  let child
  let port = 0
  async function start(directory = cwd, ...options) {
    child = spawn(resolve('target', profile, 'grand-line'), ['walkthrough', '--port', String(port), ...options], {cwd: directory})
    const signal = AbortSignal.timeout(5000)
    const ready = await Promise.race([
      once(child.stdout, 'data', {signal}).then(([line]) => String(line).match(/^Grand Line walkthrough at http:\/\/127\.0\.0\.1:(\d+)\//)),
      once(child, 'exit', {signal}).then(() => false)
    ])
    if (!ready || (port && port !== Number(ready[1]))) throw Error('Walkthrough startup failed')
    port = Number(ready[1])
    return {pid: child.pid, origin: 'http://127.0.0.1:' + port}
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
