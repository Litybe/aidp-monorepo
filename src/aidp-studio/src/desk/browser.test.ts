import { describe, expect, it } from 'vitest'
import { normalizeAddress } from './browser'

describe('normalizeAddress', () => {
  it('keeps URLs, completes hosts, searches the rest', () => {
    expect(normalizeAddress(' https://a.fr/x ')).toBe('https://a.fr/x')
    expect(normalizeAddress('example.com/p')).toBe('https://example.com/p')
    expect(normalizeAddress('localhost:5173')).toBe('http://localhost:5173')
    expect(normalizeAddress('192.168.1.20:3001/x')).toBe('http://192.168.1.20:3001/x')
    expect(normalizeAddress('10.example.com')).toBe('https://10.example.com')
    expect(normalizeAddress('chat gpt')).toBe('https://www.google.com/search?q=chat%20gpt')
  })
})
