import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { TicketRoute } from '../../api/types'
import { RouteBadge } from './RouteBadge'
import { routeInfo } from './columns'

describe('unknown route from a newer daemon', () => {
  it('RouteBadge renders it with its raw name', () => {
    render(<RouteBadge route={'video' as TicketRoute} />)
    expect(screen.getByLabelText('Route video')).toBeTruthy()
  })
  it('routeInfo falls back to the raw route', () => {
    expect(routeInfo('video').label).toBe('video')
  })
})
