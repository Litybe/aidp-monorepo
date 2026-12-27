// Native runs (`GET /api/runs/:id`, `/files`) and the session stream.

export type { Assumption } from '../generated/Assumption'
export type { RunDetail } from '../generated/RunDetail'
export type { RunFile } from '../generated/RunFile'
export type { RunFileKind } from '../generated/RunFileKind'
export type { RunStage } from '../generated/RunStage'

export interface AskOption {
  label: string
  description?: string
}

export interface AskQuestion {
  question: string
  header?: string
  options?: AskOption[]
  multiSelect?: boolean
}

/** The part of a `SessionRecord` the UI reads. */
export interface SessionInfo {
  id: string
  status: string
  projectId?: string
  prompt?: string
  title?: string
  archived?: boolean
  color?: string | null
  icon?: string | null
  model?: string | null
  templateId?: string | null
  startedAt?: string | null
  endedAt?: string | null
  /** Last thing the user or the agent said; absent on older sessions. */
  lastActivityAt?: string | null
  eventCount?: number
  target?: string
  lastText?: string
  provider?: string | null
  permissionMode?: string
  effectivePermissionMode?: string | null
  /** Reasoning effort asked at launch (rarely set). */
  effort?: string | null
  /** Context fill of the main agent's latest message; the daemon only fills it for Claude-stream providers (claude, free). */
  context?: { tokens: number; window: number; percent: number; compactions?: number } | null
  tasks?: { id: string; subject: string; status: string }[]
  /** Sub-agents running right now (daemon, live sessions only; absent when none). */
  activeSubagents?: number
  origin?: { kind: string; ref?: string | null; label?: string | null } | null
  /** The session ends after its turn; `false` on a workflow session = the user took it over. */
  autoClose?: boolean
  workspace?: { kind: string; path: string; branch?: string | null } | null
  pendingQuestion?: { toolUseId: string; questions: AskQuestion[] } | null
}

/** `review`: a Hermes background self-improvement review (`text` = what it changed). */
export type StreamLineKind = 'user' | 'text' | 'tool' | 'question' | 'result' | 'done' | 'image' | 'review'

/** `skill`: a skill loaded (`Skill`, `skill_view`, or a read of `skills/<name>/SKILL.md`); `agent`: a sub-agent started (`Task`, `Agent`, `delegate_task`). */
export type ToolRole = 'tool' | 'skill' | 'agent'

/** One tool call and, once the daemon has relayed it, its result. */
export interface ToolCall {
  /** `toolUseId`, to pair the result. */
  id?: string | undefined
  name: string
  role: ToolRole
  /** Skill name, or sub-agent type / model / description; empty for a plain tool. */
  label: string
  /** The input as readable JSON, cut. */
  inputText: string
  /** The raw input, for the readable view. */
  input?: unknown
  /** `rawText`: the full result (up to 200 000 chars), only when `text` was cut. */
  result?: { text: string; isError: boolean; rawText?: string | undefined } | undefined
}

export interface StreamLine {
  id: number
  kind: StreamLineKind
  text: string
  /** The call behind a `tool` line. */
  tool?: ToolCall | undefined
  /** The tool call that read this `image` line (vision tool), or the id of a `question` line (paired with the user's reply). */
  toolUseId?: string | undefined
  /** Tool use that started the sub-agent this line comes from. */
  parent?: string | undefined
  /** Epoch ms of the event (daemon `ts`, else the time the browser received it). */
  at?: number
  /** The checklist of a `TodoWrite` call. */
  todos?: { content: string; status: string }[] | undefined
  /** Every question of a `question` line (`text` is the first one); `detail` is what a tool permission prompt asks for. */
  questions?: { question: string; header?: string | undefined; detail?: string | undefined }[] | undefined
  /** The user's answer to each question of a `question` line, by question text, once replied. */
  answers?: Record<string, string> | undefined
  /** A `result` line that reports a failure (a turn or the session ended in error). */
  isError?: boolean | undefined
}
