import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { LinkChip, parseRefLink } from './LinkChip'

vi.mock('../../api/http', async (orig) => ({ ...(await orig<object>()), apiGet: vi.fn(() => Promise.resolve({ status: { title: 'Fix the thing' } })) }))

describe('parseRefLink', () => {
  it('parses GitHub PR, issue and Linear', () => {
    expect(parseRefLink('https://github.com/a/b/pull/12')).toMatchObject({ kind: 'pr', owner: 'a', repo: 'b', number: 12, label: 'a/b#12' })
    expect(parseRefLink('https://github.com/a/b/issues/3')).toMatchObject({ kind: 'issue', label: 'a/b#3' })
    expect(parseRefLink('https://linear.app/acme/issue/ENG-7/slug')).toMatchObject({ kind: 'linear', workspace: 'acme', key: 'ENG-7', label: 'ENG-7' })
    expect(parseRefLink('https://github.com/a/b')).toBeNull()
  })
})

describe('LinkChip', () => {
  it('shows a popover with the PR title on hover', async () => {
    const ref = parseRefLink('https://github.com/a/b/pull/12')
    if (!ref) throw new Error('ref')
    render(<LinkChip refLink={ref} />)
    fireEvent.mouseEnter(screen.getByRole('link', { name: 'a/b#12' }))
    expect(await screen.findByText('Fix the thing')).toBeInTheDocument()
    expect(screen.getByText('PR GitHub')).toBeInTheDocument()
  })
})
