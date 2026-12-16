import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { DeskTitleBar } from './DeskTitleBar'

describe('DeskTitleBar', () => {
  it('drives the native window', async () => {
    const win = { setTitle: vi.fn(), minimize: vi.fn(), toggleMaximize: vi.fn(), close: vi.fn(), isMaximized: vi.fn().mockResolvedValue(false), onResized: vi.fn().mockResolvedValue(() => undefined) }
    vi.stubEnv('MODE', 'desk')
    ;(window as unknown as { __TAURI__: unknown }).__TAURI__ = { core: {}, window: { getCurrentWindow: () => win } }
    render(<DeskTitleBar />)
    fireEvent.click(screen.getByRole('button', { name: 'Réduire' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Agrandir' }))
    fireEvent.click(screen.getByRole('button', { name: 'Fermer' }))
    expect([win.minimize, win.toggleMaximize, win.close].map((fn) => fn.mock.calls.length)).toEqual([1, 1, 1])
    delete (window as unknown as { __TAURI__?: unknown }).__TAURI__
    vi.unstubAllEnvs()
  })
})
