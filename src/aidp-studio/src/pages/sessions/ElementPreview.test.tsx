import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { SessionElement } from '../../api/generated/SessionElement'
import { RunCommandContext } from '../issue/markdown'
import { openLocalFile } from '../../desk/native'
import { ElementPreview, openLink } from './ElementPreview'

vi.mock('../../desk/native', async (orig) => ({
  ...(await orig<typeof import('../../desk/native')>()),
  openExternal: vi.fn(() => Promise.resolve(false)),
  openLocalFile: vi.fn(() => Promise.resolve(true)),
}))
vi.mock('./localView', async (orig) => ({ ...(await orig<typeof import('./localView')>()), localViewUrl: vi.fn(() => Promise.resolve('http://127.0.0.1:3001/api/local-view/tok/a.html')) }))
vi.mock('../../api/base', async (orig) => ({
  ...(await orig<typeof import('../../api/base')>()),
  IS_DESK: true,
}))
vi.mock('../../api/f1queries', () => ({
  useSessionFileText: () => ({ isPending: false, isError: false, data: '```sh\nls -la\n```' }),
}))

afterEach(() => vi.restoreAllMocks())

describe('openLink', () => {
  it('falls back to window.open for http(s) only', async () => {
    const open = vi.spyOn(window, 'open').mockReturnValue(null)
    openLink('javascript:alert(1)')
    openLink('data:text/html,x')
    await Promise.resolve()
    await Promise.resolve()
    expect(open).not.toHaveBeenCalled()
    openLink('https://a.io/x')
    await Promise.resolve()
    await Promise.resolve()
    expect(open).toHaveBeenCalledWith('https://a.io/x', '_blank', 'noopener')
  })
})

describe('ElementPreview markdown', () => {
  it('never offers « Exécuter dans le terminal »', () => {
    const element = { kind: 'file', name: 'a.md', target: 'W:/a.md' } as SessionElement
    render(
      <RunCommandContext.Provider value={vi.fn()}>
        <ElementPreview sessionId="s" element={element} onClose={() => undefined} />
      </RunCommandContext.Provider>,
    )
    expect(screen.queryByRole('button', { name: 'Exécuter dans le terminal' })).toBeNull()
  })
})

describe('ElementPreview in the Desk', () => {
  it('shows ↗ for a local file and opens it through the shell command', () => {
    const element = { kind: 'file', name: 'a.md', target: 'W:/a.md' } as SessionElement
    render(<ElementPreview sessionId="s" element={element} onClose={() => undefined} />)
    fireEvent.click(screen.getByRole('button', { name: 'Ouvrir à l’extérieur' }))
    expect(openLocalFile).toHaveBeenCalledWith('W:/a.md')
  })
})

describe('ElementPreview rail actions', () => {
  it('toggles Rendu / Source, copies and downloads a .md', () => {
    const writeText = vi.fn(() => Promise.resolve())
    Object.assign(navigator, { clipboard: { writeText } })
    const element = { kind: 'file', name: 'a.md', target: 'W:/a.md' } as SessionElement
    render(<ElementPreview sessionId="s" element={element} onClose={() => undefined} />)
    expect(screen.getByRole('button', { name: 'Rendu' }).getAttribute('aria-pressed')).toBe('true')
    fireEvent.click(screen.getByRole('button', { name: 'Source' }))
    expect(screen.getByRole('button', { name: 'Source' }).getAttribute('aria-pressed')).toBe('true')
    expect(document.querySelector('pre')?.textContent).toContain('ls -la')
    fireEvent.click(screen.getByRole('button', { name: 'Copier' }))
    expect(writeText).toHaveBeenCalledWith('```sh\nls -la\n```')
    expect(screen.getByRole('button', { name: 'Télécharger' })).toBeTruthy()
  })
})

describe('ElementPreview html', () => {
  it('previews a .html file through its daemon view, with an Aperçu | Source toggle', async () => {
    const element = { kind: 'file', name: 'a.html', target: 'W:/a.html' } as SessionElement
    const { container } = render(<ElementPreview sessionId="s" element={element} onClose={() => undefined} />)
    const frame = await screen.findByTitle('a.html')
    expect(frame).toHaveAttribute('src', 'http://127.0.0.1:3001/api/local-view/tok/a.html')
    expect(frame).toHaveAttribute('sandbox', 'allow-scripts')
    expect(screen.getByRole('button', { name: 'Aperçu' })).toHaveAttribute('aria-pressed', 'true')
    fireEvent.click(screen.getByRole('button', { name: 'Source' }))
    expect(container.querySelector('iframe')).toBeNull()
    expect(container.querySelector('pre')).not.toBeNull()
  })
})
