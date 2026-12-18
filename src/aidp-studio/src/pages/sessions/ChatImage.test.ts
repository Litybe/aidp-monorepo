import { describe, expect, it } from 'vitest'
import { sessionFileUrl } from '../../api/actions'
import { linesOfEvent } from '../issue/stream'

describe('images du chat', () => {
  it("encode l'id et le chemin dans l'URL du fichier", () => {
    const url = sessionFileUrl('s 1', 'D:/art/a b.png')
    expect(url.endsWith('/sessions/s%201/files?path=D%3A%2Fart%2Fa%20b.png')).toBe(true)
  })

  it('un évènement image devient une ligne image, sans chemin rien', () => {
    expect(linesOfEvent({ type: 'event', event: { kind: 'image', path: 'D:/a.png', toolUseId: 't' } })).toEqual([{ kind: 'image', text: 'D:/a.png', toolUseId: 't' }])
    expect(linesOfEvent({ type: 'event', event: { kind: 'image' } })).toEqual([])
  })
})
