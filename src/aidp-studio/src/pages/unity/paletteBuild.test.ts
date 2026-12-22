import { FRAME_BUDGET_MS, frameTone, parsePaletteInput, sparkline } from './paletteBuild'
import { formatBytes } from '../../lib/format'

describe('paletteBuild', () => {
  it('formats bytes', () => {
    expect(formatBytes(512)).toBe('512 o')
    expect(formatBytes(2048)).toBe('2 Ko')
    expect(formatBytes(5 * 1024 * 1024)).toBe('5 Mo')
  })

  it('parses, normalizes and deduplicates hex palettes', () => {
    expect(parsePaletteInput('#FFF, 112233\n#ffffff;#abc')).toEqual({ colors: ['#ffffff', '#112233', '#aabbcc'], invalid: [] })
    expect(parsePaletteInput('#12345 red #000')).toEqual({ colors: ['#000000'], invalid: ['#12345', 'red'] })
    expect(parsePaletteInput('')).toEqual({ colors: [], invalid: [] })
  })

  it('computes sparkline points inside the box', () => {
    const line = sparkline([0, 10, 20], 108, 108, 0, 4)
    expect(line.points.map((p) => p.x)).toEqual([4, 54, 104])
    expect(line.points[0]?.y).toBe(104)
    expect(line.points[2]?.y).toBe(4)
    expect(line.path.startsWith('M4.0,104.0 L54.0')).toBe(true)
    expect(sparkline([5], 100, 50).points).toHaveLength(1)
    expect(sparkline([], 100, 50).path).toBe('')
    expect(sparkline([1], 100, 54, 16.6, 4).yOf(16.6)).toBeCloseTo(4)
  })

  it('classifies frame time against the 60 FPS budget', () => {
    expect(FRAME_BUDGET_MS).toBeCloseTo(16.67, 1)
    expect([frameTone(16.6), frameTone(25), frameTone(40)]).toEqual(['ok', 'warn', 'err'])
  })
})
