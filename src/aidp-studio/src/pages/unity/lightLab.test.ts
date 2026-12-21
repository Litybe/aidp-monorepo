import { describe, expect, it } from 'vitest'
import { hexToRgb } from './lightLab'

describe('lightLab', () => {
  it('parses a hex colour into 0..1 channels', () => {
    expect(hexToRgb('#ff8000')).toEqual([1, 128 / 255, 0])
  })
})
