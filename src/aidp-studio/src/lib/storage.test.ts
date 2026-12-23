import { afterEach, describe, expect, it, vi } from 'vitest'
import { createListeners, readStored, readStoredJson, writeStored } from './storage'

afterEach(() => vi.unstubAllGlobals())

describe('storage', () => {
  it('keeps, reads back and removes a value', () => {
    writeStored('k', 'v')
    expect(readStored('k')).toBe('v')
    writeStored('k', null)
    expect(readStored('k')).toBeNull()
  })

  it('reads an absent or corrupted JSON as null', () => {
    expect(readStoredJson('k')).toBeNull()
    writeStored('k', '{nope')
    expect(readStoredJson('k')).toBeNull()
  })

  it('never throws when the storage is blocked', () => {
    const blocked = () => {
      throw new Error('blocked')
    }
    vi.stubGlobal('localStorage', { getItem: blocked, setItem: blocked, removeItem: blocked })
    expect(readStored('k')).toBeNull()
    expect(readStoredJson('k')).toBeNull()
    expect(() => writeStored('k', 'v')).not.toThrow()
  })

  it('calls the subscribers until they leave', () => {
    const { subscribe, emit } = createListeners()
    const listener = vi.fn()
    const leave = subscribe(listener)
    emit()
    leave()
    emit()
    expect(listener).toHaveBeenCalledTimes(1)
  })
})
