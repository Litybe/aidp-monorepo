import { fireEvent, render, screen } from '@testing-library/react'
import type { StreamLine, ToolCall } from '../../api/types'
import { ToolGroup, ToolLine } from './SessionDetails'
import { blocksOf } from './SessionPage'

const tool = (id: number, name: string, result?: ToolCall['result'], parent?: string): StreamLine => ({
  id,
  kind: 'tool',
  text: `${name} · cible-${id}`,
  parent,
  tool: { id: `t${id}`, name, role: name === 'Task' ? 'agent' : 'tool', label: '', inputText: '{}', result },
})

describe('blocksOf', () => {
  it('folds two or more consecutive plain tool calls, never a lone call, a sub-agent or its own calls', () => {
    const lines: StreamLine[] = [{ id: 1, kind: 'text', text: 'a' }, tool(2, 'Read'), tool(3, 'Grep'), { id: 4, kind: 'text', text: 'b' }, tool(5, 'Bash'), tool(6, 'Task'), tool(7, 'Read', undefined, 't6'), tool(8, 'Read', undefined, 't6')]
    expect(blocksOf(lines).map((block) => (block.type === 'tools' ? `tools:${block.items.length}` : `line:${block.line.id}`))).toEqual(['line:1', 'tools:2', 'line:4', 'line:5', 'line:6', 'line:7', 'line:8'])
  })
})

describe('tool rows', () => {
  it('keeps a failed call folded by default and lets the user open then fold it', () => {
    const line = tool(1, 'Bash', { text: 'boom', isError: true })
    render(<ul><ToolLine line={line} tool={line.tool as ToolCall} /></ul>)
    const row = screen.getByRole('button', { name: /Bash/ })
    expect(row).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByText('boom')).toBeNull()
    expect(screen.getByRole('img', { name: 'échec' })).toBeInTheDocument()
    fireEvent.click(row)
    expect(screen.getByText('boom')).toBeInTheDocument()
    fireEvent.click(row)
    expect(screen.queryByText('boom')).toBeNull()
  })

  it('keeps a group of calls folded, even one holding a failure', () => {
    const ok = [tool(1, 'Read', { text: 'x', isError: false }), tool(2, 'Grep', { text: 'y', isError: false })]
    const items = (lines: StreamLine[]) => lines.map((line) => ({ line, tool: line.tool as ToolCall }))
    const { unmount } = render(<ul><ToolGroup lines={items(ok)} /></ul>)
    expect(screen.getByRole('button', { name: /2 appels outils/ })).toHaveAttribute('aria-expanded', 'false')
    unmount()
    render(<ul><ToolGroup lines={items([ok[0] as StreamLine, tool(3, 'Bash', { text: 'no', isError: true })])} /></ul>)
    expect(screen.getByRole('button', { name: /2 appels outils/ })).toHaveAttribute('aria-expanded', 'false')
    expect(screen.getByText('1 échec')).toBeInTheDocument()
  })
})
