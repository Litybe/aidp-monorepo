import test from 'node:test'
import assert from 'node:assert/strict'
import { logDir, logLine } from '../hooks/log.js'

test('logDir precedence', () => {
  assert.equal(logDir({ override: '/o', scratchpad: '/s', temp: '/t', tmpdir: '/m' }), '/o')
  assert.equal(logDir({ scratchpad: '/s', temp: '/t', tmpdir: '/m' }), '/s/aidp-mod')
  assert.equal(logDir({ temp: '/t', tmpdir: '/m' }), '/t/aidp-mod')
  assert.equal(logDir({ tmpdir: '/m' }), '/m/aidp-mod')
})

test('logDir never falls back to /tmp', () => assert.equal(logDir({}), undefined))

test('logLine carries the common fields', () => {
  const o = JSON.parse(logLine('usage', { sessionId: 's', cwd: '/c', run: 'r' }, { input_tokens: 3 }))
  assert.equal(o.kind, 'usage')
  assert.equal(o.sessionId, 's')
  assert.equal(o.cwd, '/c')
  assert.equal(o.run, 'r')
  assert.equal(o.stage, null)
  assert.equal(o.input_tokens, 3)
  assert.ok(o.ts)
})
