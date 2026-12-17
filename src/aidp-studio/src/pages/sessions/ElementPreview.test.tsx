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
