import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { AnsiText, hasAnsi } from './ansi'

const html = (text: string) => render(<pre><AnsiText text={text} /></pre>).container.innerHTML

describe('ansi', () => {
  it('detects escape sequences', () => {
    expect(hasAnsi('\x1b[1mx')).toBe(true)
    expect(hasAnsi('plain')).toBe(false)
  })

  it('leaves plain text unchanged', () => {
    expect(html('a < b')).toBe('<pre>a &lt; b</pre>')
  })

  it('maps bold, colour and reset to spans', () => {
    const out = html('\x1b[1;31mfail\x1b[0m ok')
    expect(out).toContain('class="text-err font-bold">fail</span>')
    expect(out.endsWith(' ok</pre>')).toBe(true)
  })

  it('strips OSC and other CSI sequences', () => {
    expect(html('\x1b]0;title\x07a\x1b[2Kb\x1b[?25lc')).toBe('<pre>abc</pre>')
  })
})
