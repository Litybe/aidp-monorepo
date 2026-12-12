import { describe, expect, it } from 'vitest'
import { inputRows, resultRows } from './toolView'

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
})
