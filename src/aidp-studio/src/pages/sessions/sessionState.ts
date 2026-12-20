const LIVE = new Set(['starting', 'running', 'waiting_user', 'cancelling', 'idle'])
const FINAL = new Set(['done', 'failed', 'cancelled', 'orphaned'])

/** Daemon session status: the agent process exists (launching, working, awaiting an answer or being cancelled). */
export const isLive = (status: string | undefined): boolean => status !== undefined && LIVE.has(status)

/** A queued, starting, running or waiting session can be cancelled. */
export const isCancellable = (status: string | undefined): boolean => status === 'queued' || isLive(status)

/** Daemon session status: nothing more will happen. */
export const isFinal = (status: string | undefined): boolean => status !== undefined && FINAL.has(status)

/** The agent can take a message: working, idle or awaiting the user's answer. */
export const canReply = (status: string | undefined): boolean => status === 'running' || status === 'waiting_user' || status === 'idle'
