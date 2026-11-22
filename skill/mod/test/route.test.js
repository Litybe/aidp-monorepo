import test from 'node:test'
import assert from 'node:assert/strict'
import { decide } from '../hooks/route.js'

const cfg = { enabled: true, model: 'haiku', agents: ['Explore', 'web-fetch'] }
const sub = (o = {}) => ({ agentId: 'a1', model: 'opus', ...o })

test('main thread is never routed', () => {
  assert.equal(decide({ model: 'opus' }, new Map(), cfg, undefined), undefined)
  assert.equal(decide({ model: 'opus' }, new Map(), cfg, 'Explore'), undefined)
})

test('allow-listed subagent routed, sticky across steps', () => {
  const s = new Map()
  assert.equal(decide(sub(), s, cfg, 'Explore'), 'haiku')
  // type no longer matches and model changed: decision stays
  assert.equal(decide(sub({ model: 'sonnet' }), s, cfg, 'other'), 'haiku')
})

test('non-listed subagent not routed, and stays unrouted', () => {
  const s = new Map()
  assert.equal(decide(sub(), s, cfg, 'general-purpose'), undefined)
  assert.equal(decide(sub(), s, cfg, 'Explore'), undefined)
})

test('already-haiku untouched', () => {
  assert.equal(decide(sub({ model: 'claude-haiku-4-5' }), new Map(), cfg, 'Explore'), undefined)
})

test('kill switch', () => {
  assert.equal(decide(sub(), new Map(), { ...cfg, enabled: false }, 'Explore'), undefined)
})
