import { QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { mockApi, testQueryClient } from '../test/harness'
import { terminalKeys, useTerminalStream } from './terminals'

const frame = (data: unknown) => `data: ${JSON.stringify(data)}\n\n`
const b64 = (text: string) => btoa(text)

describe('useTerminalStream', () => {
  it('resets output and exit state when the terminal changes, and refreshes the list on exit', async () => {
    mockApi({
      'GET /terminals/t1/stream': { text: frame({ type: 'data', b64: b64('one') }) + frame({ type: 'exit', code: 3 }) },
      'GET /terminals/t2/stream': { text: frame({ type: 'data', b64: b64('two') }) },
    })
    const queryClient = testQueryClient()
    queryClient.setQueryData(terminalKeys.all, [])
    const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
    const { result, rerender } = renderHook(({ id }) => useTerminalStream(id), { wrapper, initialProps: { id: 't1' } })
    await waitFor(() => expect(result.current).toEqual({ output: 'one', exited: 3 }))
    expect(queryClient.getQueryState(terminalKeys.all)?.isInvalidated).toBe(true)
    rerender({ id: 't2' })
    expect(result.current).toEqual({ output: '', exited: undefined })
    await waitFor(() => expect(result.current).toEqual({ output: 'two', exited: undefined }))
  })

  it('reconnects after a stream that ends without exit and replaces the output with the replay', async () => {
    const data = frame({ type: 'data', b64: b64('one') })
    let connections = 0
    mockApi({
      'GET /terminals/t1/stream': () => ({ text: connections++ === 0 ? data : data + frame({ type: 'exit', code: 0 }) }),
    })
    const queryClient = testQueryClient()
    const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
    const { result } = renderHook(() => useTerminalStream('t1'), { wrapper })
    await waitFor(() => expect(result.current).toEqual({ output: 'one', exited: 0 }), { timeout: 3000 })
  })
})
