#!/usr/bin/env node
/**
 * Studio smoke test through the Chrome DevTools Protocol of the dev Desk.
 * Usage: node scripts/smoke.mjs [--port 9222] [--out DIR]
 * Visits each route, collects exceptions and console errors, saves a PNG, prints a JSON summary on stdout.
 * Non-GET requests are refused (Fetch domain), so the smoke test never writes to the daemon.
 * Exit code 1 when a route threw an exception, 2 when the Desk is not reachable.
 */
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROUTES = ['/', '/board', '/diff', '/inbox', '/agents', '/terminals', '/dev', '/sessions', '/search', '/unity', '/budget', '/memory', '/art', '/atelier', '/settings']
const SETTLE_MS = 1500
const LOAD_TIMEOUT_MS = 20000
const CALL_TIMEOUT_MS = 15000
const SELF_BLOCKED = 'ERR_BLOCKED_BY_CLIENT'
const WORKTREE = resolve(dirname(fileURLToPath(import.meta.url)), '..')

function option(name, fallback) {
  const at = process.argv.indexOf(`--${name}`)
  return at >= 0 && process.argv[at + 1] ? process.argv[at + 1] : fallback
}
const port = Number(option('port', '9222'))
const outDir = resolve(option('out', join(WORKTREE, '.aidp-dev', 'smoke')))

const log = (text) => process.stderr.write(`${text}\n`)
const sleep = (ms) => new Promise((done) => setTimeout(done, ms))

async function connect() {
  const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()
  const page = targets.find((t) => t.type === 'page' && !t.url.startsWith('devtools:'))
  if (!page) throw new Error('no page target')
  const socket = new WebSocket(page.webSocketDebuggerUrl)
  await new Promise((done, fail) => {
    socket.onopen = done
    socket.onerror = () => fail(new Error('websocket error'))
  })
  return { socket, url: page.url }
}

function session(socket) {
  let next = 0
  const pending = new Map()
  const listeners = []
  socket.onmessage = (message) => {
    const data = JSON.parse(message.data)
    if (data.id !== undefined) {
      const wait = pending.get(data.id)
      pending.delete(data.id)
      if (wait) data.error ? wait.fail(new Error(data.error.message)) : wait.done(data.result)
    } else {
      for (const listener of listeners) listener(data.method, data.params)
    }
  }
  const send = (method, params = {}) =>
    new Promise((done, fail) => {
      const id = ++next
      const timer = setTimeout(() => (pending.delete(id), fail(new Error(`${method} timed out`))), CALL_TIMEOUT_MS)
      pending.set(id, { done: (r) => (clearTimeout(timer), done(r)), fail: (e) => (clearTimeout(timer), fail(e)) })
      socket.send(JSON.stringify({ id, method, params }))
    })
  return { send, on: (listener) => listeners.push(listener) }
}

const slug = (route) => (route === '/' ? 'home' : route.slice(1).replace(/[^A-Za-z0-9]+/g, '-'))

async function main() {
  let connection
  try {
    connection = await connect()
  } catch (error) {
    log(`Desk dev not reachable on CDP port ${port}: ${error.message}`)
    process.exit(2)
  }
  const { send, on } = session(connection.socket)
  const origin = new URL(connection.url).origin
  mkdirSync(outDir, { recursive: true })

  let errors = []
  let blocked = []
  let loaded = () => {}
  on((method, params) => {
    if (method === 'Runtime.exceptionThrown') {
      const details = params.exceptionDetails
      errors.push({ kind: 'exception', text: details.exception?.description ?? details.text })
    } else if (method === 'Log.entryAdded' && params.entry.level === 'error') {
      if (!params.entry.text.includes(SELF_BLOCKED)) errors.push({ kind: 'console', text: params.entry.text })
    } else if (method === 'Runtime.consoleAPICalled' && params.type === 'error') {
      const text = params.args.map((arg) => arg.value ?? arg.description ?? '').join(' ')
      if (!text.includes(SELF_BLOCKED)) errors.push({ kind: 'console', text })
    } else if (method === 'Page.loadEventFired') {
      loaded()
    } else if (method === 'Fetch.requestPaused') {
      const { requestId, request } = params
      if (request.method === 'GET') {
        send('Fetch.continueRequest', { requestId }).catch(() => {})
      } else {
        blocked.push(`${request.method} ${request.url}`)
        send('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' }).catch(() => {})
      }
    }
  })
  for (const domain of ['Page', 'Runtime', 'Log']) await send(`${domain}.enable`)
  await send('Fetch.enable', { patterns: [{ urlPattern: '*' }] })

  const results = []
  for (const route of ROUTES) {
    errors = []
    blocked = []
    const loadedPromise = new Promise((done) => (loaded = done))
    try {
      const navigated = await send('Page.navigate', { url: `${origin}${route}` })
      if (!navigated.errorText) await Promise.race([loadedPromise, sleep(LOAD_TIMEOUT_MS)])
      await sleep(SETTLE_MS)
      const shot = await send('Page.captureScreenshot', { format: 'png' })
      const screenshot = join(outDir, `${slug(route)}.png`)
      writeFileSync(screenshot, Buffer.from(shot.data, 'base64'))
      if (navigated.errorText) errors.push({ kind: 'exception', text: `navigation failed: ${navigated.errorText}` })
      results.push({ route, ok: !errors.some((e) => e.kind === 'exception'), errors: [...errors], blocked: [...blocked], screenshot })
    } catch (error) {
      results.push({ route, ok: false, errors: [{ kind: 'exception', text: error.message }], blocked: [...blocked], screenshot: null })
    }
    const last = results[results.length - 1]
    log(`${last.ok ? 'ok  ' : 'FAIL'} ${route} (${last.errors.length} error(s), ${last.blocked.length} blocked)`)
  }
  connection.socket.close()
  process.stdout.write(`${JSON.stringify(results, null, 2)}\n`)
  process.exit(results.every((r) => r.ok) ? 0 : 1)
}

main().catch((error) => {
  log(error.stack ?? String(error))
  process.exit(2)
})
