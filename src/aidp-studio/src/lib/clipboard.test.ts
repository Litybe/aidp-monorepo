import { copyText } from './clipboard'

const setClipboard = (value: unknown) => Object.defineProperty(navigator, 'clipboard', { value, configurable: true })

describe('copyText', () => {
  const execCommand = vi.fn(() => true)
  beforeEach(() => {
    execCommand.mockClear().mockReturnValue(true)
    Object.defineProperty(document, 'execCommand', { value: execCommand, configurable: true })
  })
  afterEach(() => setClipboard(undefined))

  it('uses the clipboard API when there is one', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    setClipboard({ writeText })
    expect(await copyText('a')).toBe(true)
    expect(writeText).toHaveBeenCalledWith('a')
    expect(execCommand).not.toHaveBeenCalled()
  })

  it('falls back over plain http and gives the focus back', async () => {
    setClipboard(undefined)
    const button = document.body.appendChild(document.createElement('button'))
    button.focus()
    expect(await copyText('a')).toBe(true)
    expect(execCommand).toHaveBeenCalledWith('copy')
    expect(document.activeElement).toBe(button)
    expect(document.querySelector('textarea')).toBeNull()
    button.remove()
  })

  it('falls back when the write is refused, and says when nothing worked', async () => {
    setClipboard({ writeText: () => Promise.reject(new Error('denied')) })
    expect(await copyText('a')).toBe(true)
    execCommand.mockReturnValue(false)
    expect(await copyText('a')).toBe(false)
  })
})
