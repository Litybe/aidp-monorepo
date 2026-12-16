import { describe, expect, it } from 'vitest'
import { devCommand } from './devCommand'

const PS = 'powershell -NoProfile -ExecutionPolicy Bypass -File'

describe('devCommand', () => {
  it('builds the dev.ps1 line from a name or a path', () => {
    expect(devCommand('D:\\AIDP', 'start', 'smoke')).toBe(`${PS} "D:\\AIDP\\scripts\\dev.ps1" -Name smoke`)
    expect(devCommand('D:\\AIDP\\', 'stop', 'W:/wt/x y')).toBe(`${PS} "D:\\AIDP\\scripts\\dev.ps1" -Path "W:/wt/x y" -Stop`)
    expect(devCommand('D:\\AIDP', 'status', 'smoke')).toMatch(/-Name smoke -Status$/)
    expect(devCommand('D:\\AIDP', 'smoke', 'smoke')).toMatch(/-Name smoke -Smoke$/)
  })

  it('builds the release line with the bump', () => {
    expect(devCommand('D:\\AIDP', 'start', 'W:\\wt\\x y\\')).toMatch(/-Path "W:\\wt\\x y"$/)
    expect(devCommand('D:\\AIDP', 'start', 'W:/wt/x//')).toMatch(/-Path "W:\/wt\/x"$/)
    expect(devCommand('D:\\AIDP', 'release', '', 'minor')).toBe(`${PS} "D:\\AIDP\\scripts\\release.ps1" -Bump minor`)
  })

  it('refuses anything the shell could interpret', () => {
    expect(devCommand('D:\\AIDP', 'start', 'a; calc')).toBeNull()
    expect(devCommand('D:\\AIDP', 'start', 'W:/wt/"x')).toBeNull()
    expect(devCommand('D:\\AIDP', 'start', '')).toBeNull()
    expect(devCommand('D:\\AIDP" & calc', 'release', '')).toBeNull()
    expect(devCommand('scripts', 'start', 'x')).toBeNull()
  })
})
