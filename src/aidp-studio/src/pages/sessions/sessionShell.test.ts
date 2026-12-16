import { describe, expect, it } from 'vitest'
import { commandInput } from './sessionShell'

describe('commandInput', () => {
  it('ends every command with Enter', () => {
    expect(commandInput('ls')).toBe('ls\r')
    expect(commandInput('a\nb\n')).toBe('a\rb\r')
  })
})
