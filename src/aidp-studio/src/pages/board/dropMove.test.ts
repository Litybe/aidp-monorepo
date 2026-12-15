import { describe, expect, it } from 'vitest'
import { COLUMNS } from './columns'
import { dropMove } from './dropMove'

describe('dropMove', () => {
  it('maps every column to a daemon call', () => {
    for (const column of COLUMNS) expect(dropMove(column.id).body).toBeTruthy()
  })
  it('forces a status move with its phase', () => {
    expect(dropMove('to-test')).toEqual({
      route: 'status',
      body: { status: 'in-progress', phase: 'to-test', reason: 'déplacé par glisser-déposer', force: true },
    })
  })
  it('sends review and merge to the force route', () => {
    expect(dropMove('review').route).toBe('force')
    expect(dropMove('merge').body['target']).toBe('merge')
  })
})
