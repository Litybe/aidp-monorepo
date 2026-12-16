import { describe, expect, it } from 'vitest'
import type { StreamLine } from '../../api/types'
import { normalizeUrl, refusalOf, textWithFiles, textWithLinks, withPending } from './composerFiles'

const user = (id: number, text: string): StreamLine => ({ id, kind: 'user', text })

describe('links', () => {
  it('normalizes http(s) URLs and rejects the rest', () => {
    expect(normalizeUrl(' example.com/a ')).toBe('https://example.com/a')
    expect(normalizeUrl('http://example.com')).toBe('http://example.com/')
    expect(normalizeUrl('javascript://x.y')).toBeNull()
    expect(normalizeUrl('two words.com')).toBeNull()
    expect(normalizeUrl('')).toBeNull()
  })
  it('appends links to the message', () => {
    expect(textWithLinks('salut', ['https://a.io/'])).toBe('salut\n\nLiens :\n- https://a.io/')
    expect(textWithLinks('salut', [])).toBe('salut')
  })
})

describe('withPending', () => {
  it('shows a sent message at once, with its thumbnails', () => {
    const { lines, open } = withPending([user(1, 'a')], [{ id: 1, text: 'b', images: ['data:image/png;base64,AA'], base: 1 }])
    expect(open).toHaveLength(1)
    expect(lines.map((l) => l.kind)).toEqual(['user', 'user', 'image'])
  })
  it('drops it once the daemon echoes a user message', () => {
    const { lines, open } = withPending([user(1, 'a'), user(2, 'b')], [{ id: 1, text: 'b', images: [], base: 1 }])
    expect(open).toHaveLength(0)
    expect(lines).toHaveLength(2)
  })
  it('keeps the second of two pending messages until its own echo', () => {
    const pending = [
      { id: 1, text: 'b', images: [], base: 1 },
      { id: 2, text: 'c', images: [], base: 1 },
    ]
    expect(withPending([user(1, 'a'), user(2, 'b')], pending).open.map((p) => p.id)).toEqual([2])
  })
})

describe('attachments', () => {
  it('appends uploaded paths to the text', () => {
    expect(textWithFiles('hi', ['/x/a.txt'])).toBe('hi\n\nFichiers joints :\n- /x/a.txt')
    expect(textWithFiles('hi', [])).toBe('hi')
  })
  it('refuses a big image', () => {
    expect(refusalOf(new File([new Uint8Array(6 * 1024 * 1024)], 'a.png', { type: 'image/png' }))).toMatch(/5 Mo/)
  })
})
