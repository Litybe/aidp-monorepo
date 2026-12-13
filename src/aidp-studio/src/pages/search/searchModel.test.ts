import { buildSearchQueryString, DEFAULT_SEARCH_FILTERS, splitHighlightSegments } from './searchModel'

describe('splitHighlightSegments', () => {
  it('splits case-insensitive matches for multiple terms', () => {
    expect(splitHighlightSegments('Le coyote time est 0,1 s', 'coyote 0,1')).toEqual([
      { text: 'Le ', hit: false },
      { text: 'coyote', hit: true },
      { text: ' time est ', hit: false },
      { text: '0,1', hit: true },
      { text: ' s', hit: false },
    ])
  })

  it('escapes regex metacharacters in the query', () => {
    expect(splitHighlightSegments('WallJumpTests.Coyote()', 'Coyote()')).toEqual([
      { text: 'WallJumpTests.', hit: false },
      { text: 'Coyote()', hit: true },
    ])
  })
})

describe('buildSearchQueryString', () => {
  it('serializes active filters and pagination', () => {
    const qs = buildSearchQueryString({
      ...DEFAULT_SEARCH_FILTERS,
      q: 'coyote time',
      providers: ['claude', 'hermes'],
      projects: ['p1'],
      days: 30,
      roles: ['user', 'tool'],
      offset: 20,
    })
    expect(qs).toBe('q=coyote+time&provider=claude%2Chermes&project=p1&days=30&role=user%2Ctool&limit=20&offset=20')
  })
})
