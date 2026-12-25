import { act, fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { Markdown, SessionBrowserContext, SessionIdContext, type SessionBrowser } from '../issue/markdown'

vi.mock('@tanstack/react-router', () => ({ Link: ({ to, children }: { to: string; children: React.ReactNode }) => <a href={to}>{children}</a> }))

const VIEW_URL = 'http://127.0.0.1:3001/api/local-view/tok/page.html'
const HEIGHT_MESSAGE = 'aidp-local-view-height'

function setup(source: string) {
  const browser: SessionBrowser = { open: vi.fn(), localViewUrl: vi.fn(() => Promise.resolve(VIEW_URL)) }
  const view = render(
    <SessionBrowserContext.Provider value={browser}>
      <SessionIdContext.Provider value="s1">
        <Markdown source={source} chat />
      </SessionIdContext.Provider>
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
    await screen.findByTitle('page.html')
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
    await screen.findByTitle('p.html')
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
  it('shows one card per page of a message, however it is cited', () => {
    setup('Page : `W:\\out\\a.html`\n\n- [la même](file:///W:/out/a.html)\n- W:/out/b.html\n- `src/index.html`')
    expect(screen.getAllByRole('button', { name: 'Afficher ici' })).toHaveLength(2)
  })
  it.each(['::preview{file="W:/out/a.html"}', 'MEDIA:W:/out/a.html'])('takes %s as a page', async (source) => {
    const { browser } = setup(source)
    if (source.startsWith('MEDIA')) fireEvent.click(screen.getByRole('button', { name: 'Afficher ici' }))
    await screen.findByTitle('a.html')
    expect(browser.localViewUrl).toHaveBeenCalledWith('W:/out/a.html')
  })
  it('puts in the composer what its own page sends', async () => {
    const inserted = vi.fn()
    window.addEventListener('aidp:chat-insert', inserted)
    const { view } = setup('::preview{file="W:/out/a.html"}')
    await screen.findByTitle('a.html')
    const send = (source: MessageEventSource | null) => act(() => void window.dispatchEvent(new MessageEvent('message', { data: { type: 'aidp-local-view-send', prompt: 'ok' }, source })))
    send(window)
    expect(inserted).not.toHaveBeenCalled()
    send(frameOf(view.container).contentWindow)
    expect((inserted.mock.calls[0]?.[0] as CustomEvent).detail).toEqual({ text: 'ok', fenced: false })
    window.removeEventListener('aidp:chat-insert', inserted)
  })
  it('says when the page is refused', async () => {
    const browser: SessionBrowser = { open: vi.fn(), localViewUrl: vi.fn(() => Promise.reject(new Error('403'))) }
    render(<SessionBrowserContext.Provider value={browser}><Markdown source="[p](/a/p.html)" chat /></SessionBrowserContext.Provider>)
    fireEvent.click(screen.getByRole('button', { name: 'Afficher ici' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Fichier introuvable ou non autorisé.')
  })
  it('has no card for other files nor outside a session', () => {
    expect(setup('[n](/a/notes.md)').view.container.querySelector('[title="notes.md"]')).toBeNull()
    const { container } = render(<Markdown source="[p](/a/p.html)" chat />)
    expect(container.textContent).not.toContain('Afficher ici')
  })
})
