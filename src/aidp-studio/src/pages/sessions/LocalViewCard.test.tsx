import { act, fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { Markdown, SessionBrowserContext, type SessionBrowser } from '../issue/markdown'

vi.mock('@tanstack/react-router', () => ({ Link: ({ to, children }: { to: string; children: React.ReactNode }) => <a href={to}>{children}</a> }))

const VIEW_URL = 'http://127.0.0.1:3001/api/local-view/tok/page.html'
const HEIGHT_MESSAGE = 'aidp-local-view-height'

function setup(source: string) {
  const browser: SessionBrowser = { open: vi.fn(), localViewUrl: vi.fn(() => Promise.resolve(VIEW_URL)) }
  const view = render(
    <SessionBrowserContext.Provider value={browser}>
      <Markdown source={source} chat />
    </SessionBrowserContext.Provider>,
  )
  return { browser, view }
}

const frameOf = (container: HTMLElement) => container.querySelector('iframe') as HTMLIFrameElement

const report = (source: MessageEventSource | null, h: number) => act(() => void window.dispatchEvent(new MessageEvent('message', { data: { type: HEIGHT_MESSAGE, h }, source })))

describe('local view card', () => {
  it('is folded, then shows the daemon view in a script-only sandbox', async () => {
    const { browser, view } = setup('Voir [la page](/work/out/page.html)')
    expect(view.container.querySelector('iframe')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Afficher ici' }))
    await screen.findByRole('button', { name: 'Replier' })
    expect(browser.localViewUrl).toHaveBeenCalledWith('/work/out/page.html')
    const frame = frameOf(view.container)
    expect(frame.getAttribute('src')).toBe(VIEW_URL)
    expect(frame.getAttribute('sandbox')).toBe('allow-scripts')
    fireEvent.click(screen.getByRole('button', { name: 'Ouvrir dans le navigateur' }))
    expect(browser.open).toHaveBeenCalledWith('/work/out/page.html')
  })
  it('follows the height of its own frame only, within bounds', async () => {
    const { view } = setup('[p](/a/p.html)')
    fireEvent.click(screen.getByRole('button', { name: 'Afficher ici' }))
    await screen.findByRole('button', { name: 'Replier' })
    const frame = frameOf(view.container)
    report(frame.contentWindow, 300)
    expect(frame.style.height).toBe('300px')
    report(window, 700)
    expect(frame.style.height).toBe('300px')
    report(frame.contentWindow, 5000)
    expect(frame.style.height).toBe('1200px')
    report(frame.contentWindow, 1)
    expect(frame.style.height).toBe('40px')
  })
  it('has no card for other files nor outside a session', () => {
    expect(setup('[n](/a/notes.md)').view.container.querySelector('[title="notes.md"]')).toBeNull()
    const { container } = render(<Markdown source="[p](/a/p.html)" chat />)
    expect(container.textContent).not.toContain('Afficher ici')
  })
})
