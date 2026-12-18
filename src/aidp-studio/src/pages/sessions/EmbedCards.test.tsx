import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { EmbedCard, parseEmbedUrl } from './EmbedCards'

describe('parseEmbedUrl', () => {
  it('recognises the supported services', () => {
    expect(parseEmbedUrl('https://www.youtube.com/watch?v=abcdef12345')).toMatchObject({ provider: 'youtube', id: 'abcdef12345' })
    expect(parseEmbedUrl('https://youtu.be/abcdef12345')?.provider).toBe('youtube')
    expect(parseEmbedUrl('https://youtube.com/shorts/abcdef12345')?.provider).toBe('youtube')
    expect(parseEmbedUrl('https://open.spotify.com/album/7abc')).toMatchObject({ provider: 'spotify', kind: 'album', id: '7abc' })
    expect(parseEmbedUrl('https://twitter.com/u/status/123')?.provider).toBe('x')
    expect(parseEmbedUrl('https://www.instagram.com/reel/Cx_1/')?.provider).toBe('instagram')
    expect(parseEmbedUrl('https://example.com/watch?v=abcdef12345')).toBeNull()
  })
})

describe('EmbedCard', () => {
  it('loads no iframe before consent, then a sandboxed no-referrer one', () => {
    const embed = parseEmbedUrl('https://youtu.be/abcdef12345')
    if (!embed) throw new Error('embed')
    const { container } = render(<EmbedCard embed={embed} />)
    expect(container.querySelector('iframe')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: "Charger l'aperçu" }))
    const frame = container.querySelector('iframe')
    expect(frame?.getAttribute('src')).toBe('https://www.youtube-nocookie.com/embed/abcdef12345')
    expect(frame?.getAttribute('referrerpolicy')).toBe('no-referrer')
  })
  it('never frames X', () => {
    const embed = parseEmbedUrl('https://x.com/u/status/1')
    if (!embed) throw new Error('embed')
    const { container } = render(<EmbedCard embed={embed} />)
    expect(screen.getByText('Aperçu externe')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Ouvrir sur X' })).toBeInTheDocument()
    expect(container.querySelector('iframe')).toBeNull()
  })
})
