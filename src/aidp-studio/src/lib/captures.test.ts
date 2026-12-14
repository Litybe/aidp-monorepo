import { describe, expect, it } from 'vitest'
import { captureLabel, orderCaptures } from './captures'

describe('captures', () => {
  it('keeps PNG and GIF, GIF first, original order inside each group', () => {
    const files = [
      { path: 'a.png', kind: 'png' },
      { path: 'notes.md', kind: 'md' },
      { path: 'run.gif', kind: 'gif' },
      { path: 'b.png', kind: 'png' },
      { path: 'other.gif', kind: 'gif' },
    ]
    expect(orderCaptures(files).map((file) => file.path)).toEqual(['run.gif', 'other.gif', 'a.png', 'b.png'])
  })

  it('labels a capture by its file name', () => {
    expect(captureLabel('issue-2-ca1/after.png')).toBe('after.png')
    expect(captureLabel('solo.gif')).toBe('solo.gif')
  })
})
