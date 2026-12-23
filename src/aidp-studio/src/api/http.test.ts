import { ApiError, apiGet, apiSend, ApiValidationError, isMissing, isUnreachable, setSendListener } from './http'

function respond(status: number, body: string, contentType: string) {
  return vi.spyOn(globalThis, 'fetch').mockResolvedValue(
    new Response(body, { status, headers: { 'content-type': contentType } }),
  )
}

describe('apiGet', () => {
  it('reads JSON from the relative /api base', async () => {
    const fetchMock = respond(200, '{"uptimeSec":3}', 'application/json')
    await expect(apiGet<{ uptimeSec: number }>('/gateway/status')).resolves.toEqual({ uptimeSec: 3 })
    expect(fetchMock.mock.calls[0]?.[0]).toBe('/api/gateway/status')
  })

  it('maps a network failure to unreachable', async () => {
    vi.spyOn(globalThis, 'fetch').mockRejectedValue(new TypeError('Failed to fetch'))
    const error = await apiGet('/health').catch((caught: unknown) => caught)
    expect(isUnreachable(error)).toBe(true)
  })

  it('maps the empty 500 of the dev proxy to unreachable', async () => {
    respond(500, '', 'text/plain')
    const error = await apiGet('/health').catch((caught: unknown) => caught)
    expect(isUnreachable(error)).toBe(true)
  })

  it('keeps the message and code of a daemon error', async () => {
    respond(404, '{"error":"not found","code":"not_found"}', 'application/json')
    const error = await apiGet('/nope').catch((caught: unknown) => caught)
    expect(error).toBeInstanceOf(ApiError)
    expect(error).toMatchObject({ kind: 'http', status: 404, message: 'not found', code: 'not_found' })
  })
})

describe('apiSend', () => {
  afterEach(() => setSendListener(null))
  const failure = (status: number, body: string, type = 'application/json') => {
    respond(status, body, type)
    return apiSend('PATCH', '/sessions/s1', { title: 'x' }).catch((caught: unknown) => caught)
  }

  it('announces the path of a success, whatever the method, and accepts an empty answer', async () => {
    const listener = vi.fn()
    setSendListener(listener)
    respond(200, '', 'text/plain')
    await expect(apiSend('DELETE', '/sessions/s1')).resolves.toBeUndefined()
    expect(listener).toHaveBeenCalledWith('/sessions/s1')
  })

  it('announces nothing after a refusal', async () => {
    const listener = vi.fn()
    setSendListener(listener)
    await failure(409, '{"error":"occupé","code":"conflict"}')
    expect(listener).not.toHaveBeenCalled()
  })

  it('gives the field errors of a 400 and keeps the code of the daemon', async () => {
    const error = await failure(400, '{"error":"refusé","code":"bad_request","errors":[{"field":"title","message":"trop long"}]}')
    expect(error).toBeInstanceOf(ApiValidationError)
    expect(error).toMatchObject({ message: 'refusé', code: 'bad_request', fields: [{ path: 'title', message: 'trop long' }] })
  })

  it('reads a missing route as 404 or 405, and a proxy 502 as unreachable', async () => {
    expect(isMissing(await failure(405, '', 'text/plain'))).toBe(true)
    expect(isMissing(await failure(404, '{"error":"not found"}'))).toBe(true)
    expect(isUnreachable(await failure(502, '', 'text/plain'))).toBe(true)
  })
})
