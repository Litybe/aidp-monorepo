import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { authFetch } from './auth'
import { apiBase } from './base'
import { ApiError, apiGet, apiSend } from './http'

export interface DaemonTerminal {
  id: string
  title: string
  cwd: string
  kind: string
  provider: string
  claudeSessionId?: string | null
  providerSessionId?: string | null
  alive: boolean
  exitCode?: number | null
  cols: number
  rows: number
  startedAt: string
}

export const terminalKeys = {
  all: ['terminals'] as const,
}

export function useDaemonTerminals() {
  return useQuery({
    queryKey: terminalKeys.all,
    queryFn: async ({ signal }) => {
      try {
        const res = await apiGet<{ items: DaemonTerminal[] }>('/terminals', signal)
        return res.items ?? []
      } catch (err) {
        if (err instanceof ApiError && (err.status === 404 || err.status === 405)) return []
        throw err
      }
    },
    // eslint-disable-next-line no-restricted-syntax -- no SSE channel for the terminal list
    refetchInterval: 5000,
    retry: false,
  })
}

/** A past CLI session of any provider (`GET /sessions/unified?origin=external`). */
export interface ProviderSession {
  id: string
  provider: string
  cwd: string
  firstPrompt: string
  modified: string
  gitBranch?: string | null
}

/** The past CLI sessions of these providers; asks nothing when there is none. */
export function useProviderSessions(providers: readonly string[]) {
  return useQuery({
    enabled: providers.length > 0,
    queryKey: ['external-sessions'] as const,
    queryFn: ({ signal }) => apiGet<ProviderSession[]>('/sessions/unified?origin=external', signal),
    retry: false,
  })
}

export function resumeProviderSession(session: ProviderSession) {
  return apiSend<DaemonTerminal>('POST', '/terminals', {
    cwd: session.cwd,
    title: session.firstPrompt.slice(0, 60) || session.id,
    kind: 'claude',
    provider: session.provider,
    providerSessionId: session.id,
    resume: true,
  })
}

export function sendTerminalInput(id: string, text: string) {
  return apiSend('POST', `/terminals/${encodeURIComponent(id)}/input`, { text })
}

export function closeTerminal(id: string) {
  return apiSend('DELETE', `/terminals/${encodeURIComponent(id)}`)
}

const MAX_OUTPUT_CHARS = 65_536
// eslint-disable-next-line no-control-regex
const ANSI_RE = /\x1B(?:\][^\x07\x1B]*(?:\x07|\x1B\\)|\[[0-?]*[ -/]*[@-~]|[@-Z\\-_])/g

function decodeBase64Utf8(b64: string): string {
  const bin = atob(b64)
  const bytes = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i += 1) bytes[i] = bin.charCodeAt(i)
  return new TextDecoder('utf-8', { fatal: false }).decode(bytes)
}

/** Streams raw terminal output over SSE, stripping ANSI escape sequences for readable mobile/web display. */
export function useTerminalStream(id: string | null) {
  const queryClient = useQueryClient()
  const [state, setState] = useState<{ id: string | null; output: string; exited: number | null | undefined }>({ id, output: '', exited: undefined })
  if (state.id !== id) setState({ id, output: '', exited: undefined })
  const fresh = state.id === id

  useEffect(() => {
    if (!id) return
    const ac = new AbortController()
    let active = true

    void (async () => {
      try {
        const res = await authFetch(`${apiBase()}/terminals/${encodeURIComponent(id)}/stream`, {
          headers: { Accept: 'text/event-stream' },
          signal: ac.signal,
        })
        if (!res.ok || !res.body) return
        const reader = res.body.getReader()
        const dec = new TextDecoder()
        let buf = ''
        while (active) {
          const { done, value } = await reader.read()
          if (done) break
          buf += dec.decode(value, { stream: true })
          const frames = buf.split('\n\n')
          buf = frames.pop() ?? ''
          for (const frame of frames) {
            for (const line of frame.split('\n')) {
              if (!line.startsWith('data:')) continue
              const raw = line.slice(5).trim()
              if (!raw) continue
              try {
                const msg = JSON.parse(raw) as { type?: string; b64?: string; code?: number | null }
                if (msg.type === 'data' && msg.b64) {
                  const text = decodeBase64Utf8(msg.b64).replace(ANSI_RE, '')
                  if (text) {
                    setState((prev) => {
                      if (prev.id !== id) return prev
                      const next = prev.output + text
                      return { ...prev, output: next.length > MAX_OUTPUT_CHARS ? next.slice(-MAX_OUTPUT_CHARS) : next }
                    })
                  }
                } else if (msg.type === 'exit') {
                  setState((prev) => (prev.id === id ? { ...prev, exited: msg.code ?? null } : prev))
                  void queryClient.invalidateQueries({ queryKey: terminalKeys.all })
                }
              } catch {
                // ignore malformed SSE frame
              }
            }
          }
        }
      } catch {
        // aborted or disconnected
      }
    })()

    return () => {
      active = false
      ac.abort()
    }
  }, [id, queryClient])

  return fresh ? { output: state.output, exited: state.exited } : { output: '', exited: undefined }
}
