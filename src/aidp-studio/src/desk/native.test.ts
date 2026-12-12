import { describe, expect, it } from 'vitest'
import { isExternalUrl, isReloadKey, nativeAvailable, openExternal, pickFolder, quotePath } from './native'

describe('desk native helpers', () => {
  it('only http(s) goes to the system browser', () => {
    expect(isExternalUrl('https://github.com/a/b')).toBe(true)
    expect(isExternalUrl('HTTP://x')).toBe(true)
    expect(isExternalUrl('  https://x.y ')).toBe(true)
    expect(isExternalUrl('//cdn.x/a.js')).toBe(true)
    expect(isExternalUrl('mailto:a@b.c')).toBe(true)
    for (const bad of ['file:///c:/x', 'javascript:alert(1)', '/sessions/1', '#top']) expect(isExternalUrl(bad)).toBe(false)
  })
  it('quotes paths with spaces', () => {
    expect(quotePath('D:/a/b.png')).toBe('D:/a/b.png')
    expect(quotePath('D:/my dir/b.png')).toBe('"D:/my dir/b.png"')
  })
  it('spots reload and devtools keys', () => {
    const key = (k: string, ctrlKey = false, shiftKey = false) => isReloadKey({ key: k, ctrlKey, metaKey: false, shiftKey })
    expect(key('F5')).toBe(true)
    expect(key('r', true)).toBe(true)
    expect(key('I', true, true)).toBe(true)
    expect(key('r')).toBe(false)
    expect(key('z', true)).toBe(false)
  })
  it('is inert outside the Desk', async () => {
    expect(nativeAvailable()).toBe(false)
    expect(await openExternal('https://x.y')).toBe(false)
    expect(await pickFolder()).toBeNull()
  })
})
