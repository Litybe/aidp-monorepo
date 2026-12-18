import { describe, expect, it } from 'vitest'
import type { DiffFile } from '../../api/generated/DiffFile'
import type { DiffLine } from '../../api/generated/DiffLine'
import { alertsByPath, ALERT_LABELS, baseName, commentTargetOfLine, buildFileTree, groupFilesByDir, parseDiffSearch, prRepoFromUrl, toSplitRows } from './diffModel'

describe('diffModel alerts', () => {
  it('groups alert kinds by path', () => {
    const map = alertsByPath([
      { path: 'a', kind: 'missingMeta' },
      { path: 'a', kind: 'conflictMarker' },
    ])
    expect(map.get('a')).toEqual(['missingMeta', 'conflictMarker'])
    expect(alertsByPath(undefined).size).toBe(0)
    expect(ALERT_LABELS.duplicateGuid).toContain('GUID')
  })
})

describe('diffModel', () => {
  it('parses search params cleanly', () => {
    expect(parseDiffSearch({ repo: 'org/game', number: '42', file: 'src/a.ts' })).toEqual({
      repo: 'org/game',
      number: 42,
      sessionId: undefined,
      key: undefined,
      file: 'src/a.ts',
    })
    expect(parseDiffSearch({ number: 'abc', sessionId: 's1' })).toEqual({
      repo: undefined,
      number: undefined,
      sessionId: 's1',
      key: undefined,
      file: undefined,
    })
  })

  it('extracts repo from GitHub PR url', () => {
    expect(prRepoFromUrl('https://github.com/Litybe/PixelHood/pull/91')).toBe('Litybe/PixelHood')
    expect(prRepoFromUrl('https://github.com/Litybe/PixelHood/issues/91')).toBeNull()
    expect(prRepoFromUrl(null)).toBeNull()
  })

  it('groups files by parent directory', () => {
    const mk = (path: string): DiffFile => ({
      path,
      previousPath: null,
      status: 'modified',
      additions: 1,
      deletions: 0,
      viewed: false,
      binary: false,
      tooLarge: false,
      hunks: [],
    })
    const groups = groupFilesByDir([mk('Assets/Scripts/A.cs'), mk('Assets/Scripts/B.cs'), mk('README.md')])
    expect(groups.map((g) => [g.dir, g.files.map((f) => baseName(f.path))])).toEqual([
      ['Assets/Scripts', ['A.cs', 'B.cs']],
      ['.', ['README.md']],
    ])
  })

  it('computes inline comment targets and split rows', () => {
    const lines: DiffLine[] = [
      { kind: 'context', oldLine: 1, newLine: 1, text: 'a' },
      { kind: 'del', oldLine: 2, newLine: null, text: 'b' },
      { kind: 'add', oldLine: null, newLine: 2, text: 'c' },
      { kind: 'add', oldLine: null, newLine: 3, text: 'd' },
      { kind: 'note', oldLine: null, newLine: null, text: '\\ No newline' },
    ]
    expect(commentTargetOfLine(lines[1]!)).toEqual({ line: 2, side: 'LEFT' })
    expect(commentTargetOfLine(lines[2]!)).toEqual({ line: 2, side: 'RIGHT' })
    expect(commentTargetOfLine(lines[4]!)).toBeNull()

    const split = toSplitRows(lines)
    expect(split).toHaveLength(4)
    expect(split[1]?.left?.text).toBe('b')
    expect(split[1]?.right?.text).toBe('c')
    expect(split[2]?.left).toBeNull()
    expect(split[2]?.right?.text).toBe('d')
  })
})

describe('buildFileTree', () => {
  const file = (path: string) => ({ path, additions: 1, deletions: 0 }) as DiffFile
  it('nests files under folders, folders first', () => {
    const tree = buildFileTree([file('b.ts'), file('src/a/x.ts'), file('src/y.ts')])
    expect(tree.map((n) => n.name)).toEqual(['src', 'b.ts'])
    const src = tree[0]
    expect(src?.children.map((n) => n.name)).toEqual(['a', 'y.ts'])
    expect(src?.children[0]?.children[0]?.file?.path).toBe('src/a/x.ts')
  })
})
