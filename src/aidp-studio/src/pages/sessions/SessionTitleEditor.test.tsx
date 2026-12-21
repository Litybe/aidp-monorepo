import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { normalizeSessionTitle, SessionTitleInput } from './SessionTitleEditor'

describe('normalizeSessionTitle', () => {
  it('trims valid new titles and rejects empty or unchanged ones', () => {
    expect(normalizeSessionTitle('  Nouveau  ', 'Ancien')).toBe('Nouveau')
    expect(normalizeSessionTitle('   ', 'Ancien')).toBeNull()
    expect(normalizeSessionTitle('', 'Ancien')).toBeNull()
    expect(normalizeSessionTitle('  Ancien  ', 'Ancien')).toBeNull()
  })
})

describe('SessionTitleInput', () => {
  it('commits trimmed value on Enter and stops key propagation', () => {
    const onCommit = vi.fn()
    const onCancel = vi.fn()
    const parentKey = vi.fn()
    render(
      <div onKeyDown={parentKey}>
        <SessionTitleInput value="Ancien" onCommit={onCommit} onCancel={onCancel} />
      </div>,
    )
    const input = screen.getByLabelText('Renommer la session')
    fireEvent.change(input, { target: { value: '  Nouveau titre  ' } })
    fireEvent.keyDown(input, { key: 'Enter' })
    expect(onCommit).toHaveBeenCalledWith('Nouveau titre')
    expect(onCancel).not.toHaveBeenCalled()
    expect(parentKey).not.toHaveBeenCalled()
  })

  it('cancels on Escape without committing even if changed', () => {
    const onCommit = vi.fn()
    const onCancel = vi.fn()
    render(<SessionTitleInput value="Ancien" onCommit={onCommit} onCancel={onCancel} />)
    const input = screen.getByLabelText('Renommer la session')
    fireEvent.change(input, { target: { value: 'Modifié' } })
    fireEvent.keyDown(input, { key: 'Escape' })
    expect(onCancel).toHaveBeenCalledTimes(1)
    expect(onCommit).not.toHaveBeenCalled()
  })

  it('cancels on empty blur and commits on changed blur', () => {
    const onCommit = vi.fn()
    const onCancel = vi.fn()
    const { unmount } = render(<SessionTitleInput value="Ancien" onCommit={onCommit} onCancel={onCancel} />)
    const input = screen.getByLabelText('Renommer la session')
    fireEvent.change(input, { target: { value: '   ' } })
    fireEvent.blur(input)
    expect(onCancel).toHaveBeenCalledTimes(1)
    expect(onCommit).not.toHaveBeenCalled()
    unmount()

    render(<SessionTitleInput value="Ancien" onCommit={onCommit} onCancel={onCancel} />)
    const input2 = screen.getByLabelText('Renommer la session')
    fireEvent.change(input2, { target: { value: ' Renommé ' } })
    fireEvent.blur(input2)
    expect(onCommit).toHaveBeenCalledWith('Renommé')
  })
})
