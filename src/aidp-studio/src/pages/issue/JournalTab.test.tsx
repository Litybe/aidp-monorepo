import { screen } from '@testing-library/react'
import { expect, it } from 'vitest'
import { mockFetch, renderPage } from '../../test/render'
import { JournalTab } from './tabs'

it('shows the date, the text and the actor of a journal line', async () => {
  mockFetch({ 'GET /flows/GH-1/journal': { body: [{ at: '2026-12-22T10:00:00Z', line: 'pause by viewer', actor: 'viewer' }] } })
  renderPage(<JournalTab flowKey="GH-1" />)
  const row = await screen.findByRole('listitem')
  expect(row).toHaveTextContent('2026-12-22T10:00:00Z pause by viewer · viewer')
})
