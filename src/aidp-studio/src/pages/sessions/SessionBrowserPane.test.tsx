import { act, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest'
import { SessionBrowserContext } from '../issue/markdown'
import { SessionBrowserPane } from './SessionBrowserPane'

vi.mock('@tanstack/react-router', () => ({ Link: () => null }))

type Bridge = { open: Mock; resize: Mock; navigate: Mock; close: Mock }
type Holder = { AidpBrowser?: Bridge; __aidpBrowser?: (url: string) => void }
const holder = window as unknown as Holder

describe('SessionBrowserPane in the APK', () => {
  let bridge: Bridge
  beforeEach(() => {
    vi.stubEnv('MODE', 'android')
    vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
    bridge = { open: vi.fn(), resize: vi.fn(), navigate: vi.fn(), close: vi.fn() }
    holder.AidpBrowser = bridge
  })
  afterEach(() => {
    vi.unstubAllEnvs()
    vi.unstubAllGlobals()
    delete holder.AidpBrowser
  })

  it('lays the overlay WebView over the pane instead of an iframe', () => {
    const view = render(<SessionBrowserPane target={{ url: 'https://docs.unity3d.com/x', n: 1 }} />)
    expect(bridge.open).toHaveBeenCalledWith('https://docs.unity3d.com/x', expect.any(Number), expect.any(Number), expect.any(Number), expect.any(Number))
    expect(screen.queryByTitle('Navigateur')).toBeNull()
    expect(screen.queryByText(/refusent l'affichage intégré/)).toBeNull()
    view.unmount()
    expect(bridge.close).toHaveBeenCalled()
  })

  it('follows the overlay address, reloads it, and navigates on a new one', () => {
    render(<SessionBrowserPane target={{ url: 'https://a.fr/', n: 1 }} />)
    act(() => holder.__aidpBrowser?.('https://a.fr/next'))
    const input = screen.getByLabelText('Adresse')
    expect(input).toHaveValue('https://a.fr/next')
    fireEvent.submit(input)
    expect(bridge.navigate).toHaveBeenLastCalledWith('reload', '')
    fireEvent.change(input, { target: { value: 'https://a.fr/' } })
    fireEvent.submit(input)
    expect(bridge.navigate).toHaveBeenLastCalledWith('url', 'https://a.fr/')
  })
})

describe('SessionBrowserPane on the web', () => {
  it('keeps the iframe and its hint', () => {
    render(<SessionBrowserPane target={{ url: 'https://a.fr/', n: 1 }} />)
    expect(screen.getByTitle('Navigateur')).toHaveAttribute('src', 'https://a.fr/')
    expect(screen.getByText(/refusent l'affichage intégré/)).toBeInTheDocument()
  })
  it.each([
    ['W:\\out\\page.html', 'W:\\out\\page.html'],
    ['"C:\\Mes docs\\page.html"', 'C:\\Mes docs\\page.html'],
    ['file:///W:/out/page.html#dark', 'W:/out/page.html#dark'],
  ])('opens the local file %s instead of searching it', (typed, path) => {
    const open = vi.fn()
    render(<SessionBrowserContext.Provider value={{ open, localViewUrl: vi.fn() }}><SessionBrowserPane /></SessionBrowserContext.Provider>)
    const input = screen.getByLabelText('Adresse')
    fireEvent.change(input, { target: { value: typed } })
    fireEvent.submit(input)
    expect(open).toHaveBeenCalledWith(path)
    expect(screen.getByTitle('Navigateur')).toHaveAttribute('src', 'https://www.google.com')
  })
})
