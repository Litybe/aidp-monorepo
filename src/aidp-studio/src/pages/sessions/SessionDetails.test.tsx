import { fireEvent, render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { resetUiPrefs, setHideCodeDiffs } from '../../api/uiPrefs'
import type { StreamLine, ToolCall } from '../../api/types'
import { SubAgentLine, ToolLine } from './SessionDetails'

const line = (tool: Partial<ToolCall>): StreamLine => ({ id: 1, kind: 'tool', text: 'Edit · f.ts', tool: { name: 'Edit', role: 'tool', label: '', inputText: '{}', ...tool } })
const show = (l: StreamLine) => {
  render(<ul><ToolLine line={l} tool={l.tool as ToolCall} /></ul>)
  fireEvent.click(screen.getByRole('button', { name: /Edit/ }))
}

beforeEach(() => {
  localStorage.clear()
  resetUiPrefs()
})

describe('ToolPanel', () => {
  it('shows a +N -M badge and the diff, or a folded « Diff masqué »', () => {
    const l = line({ input: { old_string: 'a', new_string: 'b' }, result: { text: 'ok', isError: false } })
    show(l)
    expect(screen.getByText('+1')).toBeInTheDocument()
    expect(screen.getAllByText('-1').length).toBeGreaterThan(0)
    expect(screen.queryByText('Diff masqué')).toBeNull()
  })

  it('folds the diff when the preference says so', () => {
    setHideCodeDiffs(true)
    show(line({ input: { old_string: 'a', new_string: 'b' }, result: { text: 'ok', isError: false } }))
    expect(screen.getByText(/Diff masqué/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Afficher' }))
    expect(screen.queryByText(/Diff masqué/)).toBeNull()
  })

  it('switches to the raw text and expands a cut result', () => {
    show(line({ input: { path: 'p' }, result: { text: 'cut…', rawText: 'the full output', isError: false } }))
    fireEvent.click(screen.getByRole('button', { name: 'Afficher tout' }))
    expect(screen.getByText('the full output')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Afficher tout' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Brut' }))
    expect(screen.getByRole('button', { name: 'Brut' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByText(/the full output/)).toBeInTheDocument()
  })
})

describe('image generation placeholder', () => {
  const ratioOf = () => {
    const [width = NaN, height = 1] = (screen.getByTestId('image-skeleton') as HTMLElement).style.aspectRatio.split('/').map(Number)
    return width / height
  }
  const generating = (name: string, input: unknown, result?: ToolCall['result']) => {
    const l = line({ name, input, ...(result ? { result } : {}) })
    render(<ul><ToolLine line={l} tool={l.tool as ToolCall} /></ul>)
  }
  it('shows a skeleton at the requested ratio while the tool runs', () => {
    generating('mcp__pixellab__create_image_pro', { image_size: { width: 200, height: 100 } })
    expect(screen.getByText(/Génération d'image/)).toBeInTheDocument()
    expect(ratioOf()).toBe(2)
  })
  it('reads an aspect_ratio and defaults to a square', () => {
    generating('generate_image', { aspect_ratio: '16:9' })
    expect(ratioOf()).toBeCloseTo(16 / 9)
  })
  it('shows nothing once finished or for another tool', () => {
    generating('generate_image', {}, { text: 'ok', isError: false })
    generating('Read', {})
    expect(screen.queryByTestId('image-skeleton')).toBeNull()
  })
})

describe('SubAgentLine', () => {
  it('shows the resolved model when tool.input carries none', () => {
    const l = line({ id: 'sa-1', name: 'delegate_task', role: 'agent', label: 'Lire code', input: {} })
    render(<ul><SubAgentLine line={l} tool={l.tool as ToolCall} agent="hermes" model="claude-haiku-5-5 · low" /></ul>)
    expect(screen.getByText('claude-haiku-5-5 · low')).toBeInTheDocument()
  })

  it('opens the split panel handler when clicked and shows the activity preview', () => {
    const onOpen = vi.fn()
    const l = line({ id: 'sa-2', name: 'delegate_task', role: 'agent', label: 'Cartographier', input: {} })
    render(<ul><SubAgentLine line={l} tool={l.tool as ToolCall} agent="hermes" model="claude-sonnet-5-6" activity="read_file SessionPage.tsx" selected onOpen={onOpen} /></ul>)
    expect(screen.getByText('read_file SessionPage.tsx')).toBeInTheDocument()
    expect(screen.getByText('Ouvrir →')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button'))
    expect(onOpen).toHaveBeenCalledTimes(1)
  })
})
