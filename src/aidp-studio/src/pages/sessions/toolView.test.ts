import { describe, expect, it } from 'vitest'
import type { ToolCall } from '../../api/types'
import { extractToolDiff, inputRows, isReadOnlyTool, resultRows } from './toolView'

describe('toolView', () => {
  it('shows a delegate_task input as one line per task', () => {
    const rows = inputRows({
      content: [{ content: { text: 'Delegating 1 tasks', type: 'text' }, type: 'content' }],
      kind: 'execute',
      locations: [],
      tasks: [{ goal: 'Diagnostiquer', context: 'ctx' }],
      title: 'delegate_task: 1 tasks',
    })
    expect(rows).toEqual([
      { label: 'Tâche 1 › Objectif', text: 'Diagnostiquer', code: false },
      { label: 'Tâche 1 › Contexte', text: 'ctx', code: false },
    ])
  })

  it('shows a terminal command as code without the prompt', () => {
    const rows = inputRows({ content: [{ content: { text: '$ git status', type: 'text' }, type: 'content' }], kind: 'execute', locations: [], title: 't' })
    expect(rows).toEqual([{ label: 'Commande', text: 'git status', code: true }])
  })

  it('unfolds a Bash JSON output with a coloured exit code', () => {
    const rows = resultRows(JSON.stringify({ output: 'a\nb', exit_code: 1, error: null }))
    expect(rows).toEqual([
      { label: 'Sortie', text: 'a\nb', code: true },
      { label: 'Code', text: '1', code: false, tone: 'err' },
    ])
  })

  it('splits the ACP key list of a terminal result', () => {
    const rows = resultRows('terminal result\n- **output:** x\ny\n- **exit_code:** 0')
    expect(rows.map((row) => [row.label, row.text, row.tone])).toEqual([
      ['Sortie', 'x\ny', undefined],
      ['Code', '0', 'ok'],
    ])
  })

  it('unfolds nested JSON and leaves plain text alone', () => {
    expect(resultRows('{"a":{"b":[1,2],"c":"d"}}')).toEqual([
      { label: 'a › b', text: '1, 2', code: false },
      { label: 'a › c', text: 'd', code: false },
    ])
    expect(resultRows('just text')).toEqual([{ label: '', text: 'just text', code: false }])
  })

  const call = (input: unknown): ToolCall => ({ name: 'Edit', role: 'tool', label: '', inputText: '', input })

  it('extracts a diff from old_string/new_string and from a patch', () => {
    expect(extractToolDiff(call({ old_string: 'a\nb', new_string: 'a\nc' }))).toMatchObject({ additions: 1, deletions: 1 })
    expect(extractToolDiff(call({ patch: '@@ -1 +1 @@\n-x\n+y\n+z' }))).toMatchObject({ additions: 2, deletions: 1 })
    expect(extractToolDiff(call({ diff: 'no hunk' }))).toBeNull()
    expect(extractToolDiff(call({ old_string: 'same', new_string: 'same' }))).toBeNull()
  })

  it('omits the diff keys on demand', () => {
    const input = { file_path: 'a.ts', old_string: 'a', new_string: 'b' }
    expect(inputRows(input).map((row) => row.label)).toContain('Avant')
    expect(inputRows(input, { omitDiffKeys: true }).map((row) => row.label)).toEqual(['Fichier'])
  })

  it('cuts long values unless expanded', () => {
    const long = 'x'.repeat(2000)
    expect(inputRows({ path: long })[0]).toMatchObject({ truncated: true })
    expect(inputRows({ path: long }, { expanded: true })[0]).toEqual({ label: 'Chemin', text: long, code: false })
  })

  it('knows read-only tools', () => {
    expect(isReadOnlyTool('Read')).toBe(true)
    expect(isReadOnlyTool('Bash')).toBe(false)
  })
})
