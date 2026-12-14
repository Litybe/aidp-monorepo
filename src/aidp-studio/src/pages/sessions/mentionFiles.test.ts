import { describe, expect, it } from 'vitest'
import { insertMention, mentionTokenAt } from './mentionFiles'

describe('mentionFiles', () => {
  it('detects @ token at start or after whitespace', () => {
    expect(mentionTokenAt('@Play', 5)).toEqual({ start: 0, filter: 'Play' })
    expect(mentionTokenAt('inspect @Assets/Pl', 18)).toEqual({ start: 8, filter: 'Assets/Pl' })
    expect(mentionTokenAt('mail@x.com', 10)).toBeNull()
  })

  it('inserts relative path and advances cursor', () => {
    expect(insertMention('fix @Pl please', 4, 7, 'Assets/Scripts/Player.cs')).toEqual({
      text: 'fix @Assets/Scripts/Player.cs  please',
      cursor: 30,
    })
  })
})
