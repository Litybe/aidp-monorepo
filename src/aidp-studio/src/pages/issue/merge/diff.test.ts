import { describe, expect, it } from 'vitest'
import { buildUnifiedDiff, countAddDel, parseDiff } from './diff'

describe('diff', () => {
  it('numbers lines from the hunk header', () => {
    const lines = parseDiff('--- a/f\n+++ b/f\n@@ -10,2 +20,3 @@\n ctx\n-old\n+new\n+more')
    expect(lines.slice(3).map((l) => [l.oldLine, l.newLine])).toEqual([[10, 20], [11, null], [null, 21], [null, 22]])
    expect(lines[0]?.oldLine).toBeUndefined()
  })

  it('counts additions and deletions, not the file headers', () => {
    expect(countAddDel('--- a\n+++ b\n@@ -1 +1 @@\n-a\n+b\n+c')).toEqual({ additions: 2, deletions: 1 })
  })

  it('builds a unified diff around the changed lines', () => {
    const patch = buildUnifiedDiff('1\n2\n3\n4\n5\n6\n7', '1\n2\n3\n4\nX\n6\n7')
    expect(patch).toBe('@@ -2,6 +2,6 @@\n 2\n 3\n 4\n-5\n+X\n 6\n 7')
    expect(buildUnifiedDiff('a', 'a')).toBe('')
    expect(buildUnifiedDiff('', 'a')).toBe('@@ -0,0 +1,1 @@\n+a')
  })
})
