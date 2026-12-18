import { act, render } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { SessionIdContext } from '../issue/markdown'
import { buildPreviewSrcDoc, InlinePreview } from './InlinePreview'

vi.mock('../../api/f1queries', () => ({ useSessionFileText: () => ({ isPending: false, isError: false, data: '<p>hi</p>' }) }))

afterEach(() => vi.restoreAllMocks())

describe('buildPreviewSrcDoc', () => {
  it('injects the theme, the bridge and the html', () => {
    const doc = buildPreviewSrcDoc('<p>x</p>', 'w1', { '--accent': '#f00' })
    expect(doc).toContain('--accent: #f00;')
    expect(doc).toContain('aidp:preview-send')
    expect(doc).toContain('aidp:preview-height')
    expect(doc).toContain('"w1"')
    expect(doc).toContain('<p>x</p>')
  })
})

describe('InlinePreview', () => {
  const setup = () => {
    const inserted = vi.fn()
    window.addEventListener('aidp:chat-insert', inserted)
    const view = render(<SessionIdContext.Provider value="s1"><InlinePreview file="a/page.html" /></SessionIdContext.Provider>)
    const frame = view.container.querySelector('iframe') as HTMLIFrameElement
    const id = JSON.parse(/id: ("[^"]*")/.exec(frame.getAttribute('srcdoc') ?? '')?.[1] ?? 'null') as string
    return { frame, id, inserted }
  }
  it('sandboxes with scripts only', () => {
    const { frame } = setup()
    expect(frame.getAttribute('sandbox')).toBe('allow-scripts')
  })
  it('accepts messages from its own frame and id only', () => {
    const { frame, id, inserted } = setup()
    const post = (source: unknown, data: unknown) => act(() => void window.dispatchEvent(new MessageEvent('message', { source: source as Window, data })))
    post(window, { type: 'aidp:preview-send', id, prompt: 'no' })
    post(frame.contentWindow, { type: 'aidp:preview-send', id: 'other', prompt: 'no' })
    expect(inserted).not.toHaveBeenCalled()
    post(frame.contentWindow, { type: 'aidp:preview-send', id, prompt: 'ok' })
    expect(inserted).toHaveBeenCalledTimes(1)
    expect((inserted.mock.calls[0]?.[0] as CustomEvent).detail).toEqual({ text: 'ok', fenced: false })
    post(frame.contentWindow, { type: 'aidp:preview-height', id, height: 5000 })
    expect(frame.style.height).toBe('1200px')
  })
})
