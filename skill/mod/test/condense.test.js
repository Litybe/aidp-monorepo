import test from 'node:test'
import assert from 'node:assert/strict'
import { condense } from '../hooks/condense.js'

const lines = n => Array.from({ length: n }, (_, i) => `line ${i}`)
const long = lines(500).map((l, i) => (i === 250 ? 'error[E0308]: mismatched types' : l)).join('\n')

test('short text untouched', () => assert.equal(condense('a\nb', { max: 100 }), 'a\nb'))

test('long text condensed', () => {
  const out = condense(long, { max: 100, rawPath: '/x/raw.log' })
  assert.ok(out.length < long.length)
  assert.match(out, /error\[E0308\]/)
  assert.match(out, /line 499/)
  assert.match(out, /lines omitted/)
  assert.match(out, /500 lines total; full output in \/x\/raw\.log/)
})

test('order preserved', () => {
  const out = condense(long, { max: 100 })
  const nums = [...out.matchAll(/^line (\d+)$/gm)].map(m => +m[1])
  assert.deepEqual(nums, [...nums].sort((a, b) => a - b))
  assert.ok(out.indexOf('line 0') < out.indexOf('error[E0308]'))
  assert.ok(out.indexOf('error[E0308]') < out.indexOf('line 499'))
})
