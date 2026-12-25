import { fireEvent, render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { OpenLocalFileContext, renderInline, SessionBrowserContext, type SessionBrowser } from './markdown'

const state = vi.hoisted(() => ({ desk: true }))
const openExternal = vi.hoisted(() => vi.fn())

vi.mock('@tanstack/react-router', () => ({ Link: ({ to, children }: { to: string; children: React.ReactNode }) => <a href={to}>{children}</a> }))
vi.mock('../../api/base', async (original) => ({
  ...(await original<object>()),
  get IS_DESK() {
    return state.desk
  },
}))
vi.mock('../../desk/native', async (original) => ({ ...(await original<object>()), openExternal }))

const URL_LINK = '[doc](https://a.io/x)'

function setup(source: string) {
  const open = vi.fn()
  const openFile = vi.fn()
  const browser: SessionBrowser = { open, localViewUrl: vi.fn() }
  const view = render(
    <OpenLocalFileContext.Provider value={openFile}>
      <SessionBrowserContext.Provider value={browser}>
        <p>{renderInline(source)}</p>
      </SessionBrowserContext.Provider>
    </OpenLocalFileContext.Provider>,
  )
  return { open, openFile, anchor: view.container.querySelector('a') }
}

describe('http link in a session page', () => {
  beforeEach(() => {
    state.desk = true
    openExternal.mockClear()
  })
  it('opens the session browser on a plain click in the Desk', () => {
    const { open, anchor } = setup(URL_LINK)
    expect(fireEvent.click(anchor as Element)).toBe(false)
    expect(open).toHaveBeenCalledWith('https://a.io/x')
  })
  it('leaves Ctrl and Cmd clicks to the system browser', () => {
    const { open, anchor } = setup(URL_LINK)
    fireEvent.click(anchor as Element, { ctrlKey: true })
    fireEvent.click(anchor as Element, { metaKey: true })
    expect(open).not.toHaveBeenCalled()
  })
  it('opens the system browser on a middle click', () => {
    const { open, anchor } = setup(URL_LINK)
    fireEvent(anchor as Element, new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 1 }))
    expect(openExternal).toHaveBeenCalledWith('https://a.io/x')
    expect(open).not.toHaveBeenCalled()
  })
  it('stays a plain target=_blank link outside the Desk', () => {
    state.desk = false
    const { open, anchor } = setup(URL_LINK)
    expect(fireEvent.click(anchor as Element)).toBe(true)
    expect(open).not.toHaveBeenCalled()
    expect(anchor?.getAttribute('target')).toBe('_blank')
    expect(anchor?.hasAttribute('data-session-browser')).toBe(false)
  })
})

describe('local file link in a session page', () => {
  it('shows an HTML or SVG file in the browser tab', () => {
    const { open, openFile } = setup('[page](/work/out/page.html)')
    fireEvent.click(screen.getByTitle('Ouvrir dans le navigateur'))
    expect(open).toHaveBeenCalledWith('/work/out/page.html')
    expect(openFile).not.toHaveBeenCalled()
  })
  it('keeps the side panel for any other file', () => {
    const { open, openFile } = setup('[notes](/work/out/notes.md)')
    fireEvent.click(screen.getByTitle("Ouvrir l'aperçu"))
    expect(openFile).toHaveBeenCalledWith('/work/out/notes.md')
    expect(open).not.toHaveBeenCalled()
  })
  it.each([
    ['inline code', 'Voir `W:\\wt\\out\\page.html`', 'W:\\wt\\out\\page.html'],
    ['bare path, full stop left out', 'Page : W:/wt/out/page.html.', 'W:/wt/out/page.html'],
    ['bare file:// address', 'file:///W:/wt/out/page.html#dark,pc', 'W:/wt/out/page.html#dark,pc'],
    ['bold code', '**`docs/page.html`**', 'docs/page.html'],
    ['bold link', '**[page](file:///W:/a%20b.html)**', 'W:/a b.html'],
    ['folder with a space', '`C:\\Mes docs\\page.html`', 'C:\\Mes docs\\page.html'],
    ['page alone', '`index.html`', 'index.html'],
  ])('opens a page cited as %s in the browser tab', (_name, source, path) => {
    const { open } = setup(source)
    fireEvent.click(screen.getByTitle('Ouvrir dans le navigateur'))
    expect(open).toHaveBeenCalledWith(path)
  })
  it.each([
    ['css', '`W:/out/site.css`', 'W:/out/site.css'],
    ['js', 'W:\\out\\app.js', 'W:\\out\\app.js'],
    ['typescript with lines', '`src/lib/a.ts:42-50`', 'src/lib/a.ts'],
    ['tsx', '`src/pages/App.tsx`', 'src/pages/App.tsx'],
    ['php', '`W:/out/index.php`', 'W:/out/index.php'],
  ])('opens a %s source in the side panel', (_name, source, path) => {
    const { openFile } = setup(source)
    fireEvent.click(screen.getByTitle("Ouvrir l'aperçu"))
    expect(openFile).toHaveBeenCalledWith(path)
  })
  it.each(['`npm run build.js`', '`D:/bin/node.exe W:/a.js`', '`src/**/*.ts`', '`W:/…/a.html`', '`package.json`', '`e.target`', '`https://a.io/x.js`', '/api/x.json', 'W:/a.html.bak'])('leaves %s as text', (source) => {
    const { openFile, open } = setup(source)
    expect(screen.queryAllByRole('button')).toHaveLength(0)
    expect(openFile).not.toHaveBeenCalled()
    expect(open).not.toHaveBeenCalled()
  })
})
