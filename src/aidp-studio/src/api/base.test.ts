import { apiBase, normalizeServerUrl } from './base'

describe('normalizeServerUrl', () => {
  it('keeps http(s) origins and drops the trailing slash', () => {
    expect(normalizeServerUrl(' http://192.168.1.10:3001/ ')).toBe('http://192.168.1.10:3001')
    expect(normalizeServerUrl('https://aidp.lan')).toBe('https://aidp.lan')
  })

  it('refuses anything else', () => {
    expect(normalizeServerUrl('192.168.1.10:3001')).toBeNull()
    expect(normalizeServerUrl('ftp://host')).toBeNull()
    expect(normalizeServerUrl('')).toBeNull()
  })
})

describe('apiBase', () => {
  it('stays the relative /api outside the android build', () => {
    expect(apiBase()).toBe('/api')
  })
})
