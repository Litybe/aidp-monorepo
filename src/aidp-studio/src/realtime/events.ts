import { apiBase } from '../api/base'
import type { BusEvent } from '../api/types'
import { Ring } from '../lib/ring'
import { Store } from '../lib/store'
import type { VisibilitySource } from '../lib/visibility'

/** What `EventSource` offers that the stream uses; tests pass a fake. */
export interface EventSourceLike {
  onopen: ((event: Event) => void) | null
  onmessage: ((event: MessageEvent<string>) => void) | null
  onerror: ((event: Event) => void) | null
  close(): void
}

/** Fires when the browser regains network connectivity. */
export interface OnlineSource {
  subscribe(listener: () => void): () => void
}

const windowOnline: OnlineSource = {
  subscribe(listener) {
    if (typeof window === 'undefined') return () => {}
    window.addEventListener('online', listener)
    return () => window.removeEventListener('online', listener)
  },
}

/**
 * `connecting`: first attempt. `open`: events flow. `reconnecting`: the stream dropped, the daemon
 * answered its last probe. `unreachable`: the daemon did not answer the last probe.
 */
export type ConnectionPhase = 'connecting' | 'open' | 'reconnecting' | 'unreachable'

export interface ConnectionState {
  phase: ConnectionPhase
  /** Failed attempts since the last open stream. */
  attempts: number
  /** When the next attempt starts (ms since epoch); null while connected or waiting for the tab. */
  nextRetryAt: number | null
}

/** Why the whole cache must be refetched: the replay cannot cover what was missed. */
export type ResyncReason = 'restart' | 'gap'

export interface Backoff {
  initialMs: number
  maxMs: number
  factor: number
}

export const DEFAULT_BACKOFF: Backoff = { initialMs: 1000, maxMs: 10_000, factor: 2 }
/** Upper bound on a single probe/token handshake before aborting a stale socket after sleep. */
export const DEFAULT_CONNECT_TIMEOUT_MS = 4000
/** Recent events kept for diagnostics; never more. */
export const RECENT_CAPACITY = 50

export interface EventStreamOptions {
  /** `GET /api/gateway/status`: proves the daemon answers, and its `startedAt` reveals a restart. */
  probe: (signal?: AbortSignal) => Promise<{ startedAt: string }>
  onEvent: (event: BusEvent) => void
  /** The replay of `?since=` cannot cover the gap: refetch everything. */
  onResync: (reason: ResyncReason) => void
  /** The stream is open (first time or again). */
  onOpen?: () => void
  visibility: VisibilitySource
  /** Whether a hidden tab keeps its stream (absent: yes). A browser allows 6 connections per daemon. */
  keepWhenHidden?: () => boolean
  online?: OnlineSource
  createSource?: (url: string) => EventSourceLike
  backoff?: Backoff
  connectTimeoutMs?: number
  url?: string
  /** Single-use `?es=` token asked before each (re)connection; null or absent: no parameter. */
  getStreamToken?: (signal?: AbortSignal) => Promise<string | null>
  clock?: () => number
}

/** Delay before attempt `attempts + 1`, exponential and capped. */
export function backoffDelay(attempts: number, backoff: Backoff = DEFAULT_BACKOFF): number {
  const exponent = Math.max(0, attempts - 1)
  return Math.min(backoff.maxMs, backoff.initialMs * backoff.factor ** exponent)
}

function parseEvent(raw: string): BusEvent | null {
  try {
    const value = JSON.parse(raw) as Partial<BusEvent>
    if (typeof value.id !== 'number' || typeof value.type !== 'string') return null
    return { id: value.id, type: value.type, ts: typeof value.ts === 'number' ? value.ts : 0, data: value.data }
  } catch {
    return null
  }
}

/**
 * The single `EventSource` of the app on `GET /api/events`. The daemon replays its ring
 * (`Bus::recent`) after `?since=<last id>`; it sends no `id:` field, so `Last-Event-ID` is not
 * used and the browser's own retry is disabled: this class reconnects with a capped backoff,
 * probes the daemon first, and waits while the tab is hidden. A hidden tab also closes its stream
 * unless `keepWhenHidden` says otherwise, and replays what it missed when it comes back.
 */
export class EventStream {
  readonly state: Store<ConnectionState>
  readonly recent = new Ring<BusEvent>(RECENT_CAPACITY)
  private source: EventSourceLike | null = null
  private retryTimer: ReturnType<typeof setTimeout> | null = null
  private attemptController: AbortController | null = null
  private lastId = 0
  private startedAt: string | null = null
  private everOpened = false
  private awaitingFirstEvent = false
  private stopped = true
  private waitingForVisible = false
  private wasHidden = false
  private paused = false
  private readonly bootedAt: number
  private readonly unsubscribeVisibility: () => void
  private readonly unsubscribeOnline: () => void
  private readonly createSource: (url: string) => EventSourceLike
  private readonly backoff: Backoff
  private readonly connectTimeoutMs: number
  private readonly url: string | undefined
  private readonly clock: () => number

  constructor(private readonly options: EventStreamOptions) {
    this.createSource = options.createSource ?? ((url) => new EventSource(url) as unknown as EventSourceLike)
    this.backoff = options.backoff ?? DEFAULT_BACKOFF
    this.connectTimeoutMs = options.connectTimeoutMs ?? DEFAULT_CONNECT_TIMEOUT_MS
    this.url = options.url
    this.clock = options.clock ?? Date.now
    this.bootedAt = this.clock()
    this.wasHidden = options.visibility.isHidden()
    this.state = new Store<ConnectionState>({ phase: 'connecting', attempts: 0, nextRetryAt: null }, options.visibility)
    this.unsubscribeVisibility = options.visibility.subscribe((hidden) => {
      if (hidden) {
        this.wasHidden = true
        if (!this.stopped && !this.keepsStream()) this.pause()
        return
      }
      const returnedFromHidden = this.wasHidden
      this.wasHidden = false
      if (this.stopped) return
      if (this.waitingForVisible || returnedFromHidden) this.restartAttempt()
    })
    this.unsubscribeOnline = (options.online ?? windowOnline).subscribe(() => {
      if (this.stopped || this.options.visibility.isHidden()) return
      if (this.state.getSnapshot().phase === 'open' && this.source) return
      this.restartAttempt()
    })
  }

  get lastEventId(): number {
    return this.lastId
  }

  start(): void {
    if (!this.stopped) return
    this.stopped = false
    void this.connect()
  }

  stop(): void {
    this.stopped = true
    this.clearRetry()
    this.abortAttempt()
    this.closeSource()
    this.unsubscribeVisibility()
    this.unsubscribeOnline()
  }

  /** Skips the remaining backoff (the "Réessayer" button); `force` also replaces an open stream (token/server change). */
  retryNow(force = false): void {
    if (this.stopped) return
    if (!force && this.source) return
    if (force) {
      this.startedAt = null
      this.lastId = 0
    }
    this.restartAttempt()
  }

  /** Cancels any pending timer or stuck handshake, resets backoff, and reconnects at once. */
  private restartAttempt(): void {
    this.clearRetry()
    this.abortAttempt()
    this.closeSource()
    const current = this.state.getSnapshot()
    if (current.attempts !== 0 || current.nextRetryAt !== null) {
      this.state.set({ phase: current.phase, attempts: 0, nextRetryAt: null })
    }
    void this.connect()
  }

  private keepsStream(): boolean {
    return this.options.keepWhenHidden?.() ?? true
  }

  /** Gives the connection back to the browser until the tab shows again. */
  private pause(): void {
    this.clearRetry()
    this.abortAttempt()
    this.closeSource()
    this.paused = true
    this.waitingForVisible = true
  }

  private abortAttempt(): void {
    if (!this.attemptController) return
    const controller = this.attemptController
    this.attemptController = null
    controller.abort()
  }

  private async connect(): Promise<void> {
    this.waitingForVisible = false
    if (this.stopped || this.attemptController || this.source) return
    if (this.options.visibility.isHidden() && !this.keepsStream()) {
      this.paused = true
      this.waitingForVisible = true
      return
    }
    const controller = new AbortController()
    this.attemptController = controller
    const timeoutTimer = setTimeout(() => controller.abort(), this.connectTimeoutMs)
    const isCurrent = () => !this.stopped && this.attemptController === controller
    try {
      const tokenPromise = this.options.getStreamToken
        ? this.options.getStreamToken(controller.signal).then(
            (value) => ({ ok: true as const, value }),
            () => ({ ok: false as const }),
          )
        : null
      let startedAt: string
      try {
        startedAt = (await this.options.probe(controller.signal)).startedAt
      } catch {
        controller.abort()
        if (isCurrent()) {
          this.attemptController = null
          this.fail('unreachable')
        }
        return
      }
      if (!isCurrent()) return
      const restarted = this.startedAt !== null && this.startedAt !== startedAt
      this.startedAt = startedAt
      if (restarted) {
        this.lastId = 0
        this.options.onResync('restart')
      }
      let streamToken: string | null = null
      if (tokenPromise) {
        const tokenResult = await tokenPromise
        if (!isCurrent()) return
        if (!tokenResult.ok) {
          this.attemptController = null
          this.fail('reconnecting')
          return
        }
        streamToken = tokenResult.value
      }
      this.attemptController = null
      const query = `since=${this.lastId}${streamToken ? `&es=${encodeURIComponent(streamToken)}` : ''}`
      const source = this.createSource(`${this.url ?? `${apiBase()}/events`}?${query}`)
      this.source = source
      this.awaitingFirstEvent = this.everOpened && !restarted
      source.onopen = () => {
        const current = this.state.getSnapshot()
        const resumed = this.paused
        const firstOpen = !this.everOpened
        this.paused = false
        this.everOpened = true
        this.state.set({ phase: 'open', attempts: 0, nextRetryAt: null })
        if (current.phase !== 'open' || resumed) this.options.onOpen?.()
        // Never connected while hidden: nothing tells how much the ring dropped since the first fetches.
        if (resumed && firstOpen) this.options.onResync('gap')
      }
      source.onmessage = (message) => this.receive(message.data)
      source.onerror = () => {
        if (this.source !== source) return
        this.closeSource()
        this.fail('reconnecting')
      }
    } finally {
      clearTimeout(timeoutTimer)
    }
  }

  private receive(raw: string): void {
    const event = parseEvent(raw)
    if (!event || event.id <= this.lastId) return
    if (this.awaitingFirstEvent) {
      this.awaitingFirstEvent = false
      if (event.id > this.lastId + 1) this.options.onResync('gap')
    }
    this.lastId = event.id
    this.recent.push(event)
    if (this.isAfterBoot(event)) this.options.onEvent(event)
  }

  /** Replayed events older than the app predate its first fetches: they change nothing. */
  private isAfterBoot(event: BusEvent): boolean {
    return event.ts === 0 || event.ts >= this.bootedAt
  }

  private fail(phase: 'reconnecting' | 'unreachable'): void {
    if (this.stopped) return
    const attempts = this.state.getSnapshot().attempts + 1
    if (this.options.visibility.isHidden()) {
      this.waitingForVisible = true
      this.state.set({ phase, attempts, nextRetryAt: null })
      return
    }
    const delay = backoffDelay(attempts, this.backoff)
    this.state.set({ phase, attempts, nextRetryAt: this.clock() + delay })
    this.clearRetry()
    this.retryTimer = setTimeout(() => {
      this.retryTimer = null
      void this.connect()
    }, delay)
  }

  private clearRetry(): void {
    if (this.retryTimer !== null) {
      clearTimeout(this.retryTimer)
      this.retryTimer = null
    }
  }

  private closeSource(): void {
    if (!this.source) return
    this.source.onopen = null
    this.source.onmessage = null
    this.source.onerror = null
    this.source.close()
    this.source = null
  }
}
