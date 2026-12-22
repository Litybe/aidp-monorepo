import { useState } from 'react'
import { FeedbackLine } from '../../components/ActionControls'
import { SBTN_PRIMARY, SBTN_SECONDARY } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { ALLOW, DENY, REPLY_SENT_LABEL, useSessionReply } from './permission'

/** The fields of a tool input that say best what the tool will do, in this order: the first one present leads the prompt. */
const PERMISSION_FIELDS = ['command', 'file_path', 'path', 'url', 'pattern', 'query'] as const

/** A field of a tool input: its name (empty for an input that is not a JSON object) and its value as text, JSON for anything but a string. */
export interface PermissionField {
  name: string
  text: string
}

/** What a permission prompt asks for: the tool, the field that says best what it will do, then every other field of its input. */
export interface PermissionRequest {
  tool: string
  main: PermissionField | null
  fields: PermissionField[]
}

/** Reads `<tool>\n<input JSON>`. An input cut short or not JSON is the main field, as it came. */
export function permissionRequest(detail: string): PermissionRequest {
  const cut = detail.indexOf('\n')
  const tool = (cut < 0 ? detail : detail.slice(0, cut)).trim()
  const raw = cut < 0 ? '' : detail.slice(cut + 1).trim()
  if (!raw) return { tool, main: null, fields: [] }
  let input: unknown
  try {
    input = JSON.parse(raw)
  } catch {
    return { tool, main: { name: '', text: raw }, fields: [] }
  }
  if (typeof input !== 'object' || input === null || Array.isArray(input)) return { tool, main: { name: '', text: raw }, fields: [] }
  const entries = Object.entries(input).map(([name, value]): PermissionField => ({ name, text: typeof value === 'string' ? value : JSON.stringify(value, null, 2) }))
  const lead = PERMISSION_FIELDS.find((key) => entries.some((entry) => entry.name === key && entry.text.trim() !== ''))
  const main = entries.find((entry) => entry.name === lead) ?? null
  return { tool, main, fields: entries.filter((entry) => entry !== main) }
}

/** A piece of a line: text as it is, or a marker that stands for what would not show (blank lines, long blanks, invisible characters). */
export type Segment = { text: string } | { marker: string }

/** This many blank lines in a row or more become one marker line, so nothing after them is pushed out of sight. */
const BLANK_RUN = 2
/** A run of spaces or tabs this long or longer becomes one marker. */
const SPACE_RUN = 8
/** Long runs of blanks, and characters that hide or reorder text (zero-width, bidirectional controls). */
const HIDING = new RegExp(`[ \\t]{${SPACE_RUN},}|[\\u200B-\\u200F\\u202A-\\u202E\\u2060-\\u2064\\u2066-\\u2069\\uFEFF]`, 'g')
const NEWLINE = /\r\n|\r|\n/

/** The number of lines of a text as it came. */
export const lineCount = (text: string): number => text.split(NEWLINE).length

const codePoint = (char: string): string => `U+${(char.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, '0')}`

function lineSegments(line: string): Segment[] {
  const segments: Segment[] = []
  let from = 0
  for (const match of line.matchAll(HIDING)) {
    if (match.index > from) segments.push({ text: line.slice(from, match.index) })
    const found = match[0]
    segments.push({ marker: found.trim() === '' && found.length >= SPACE_RUN ? `⋯ ${found.length} espaces ⋯` : codePoint(found) })
    from = match.index + found.length
  }
  if (from < line.length || segments.length === 0) segments.push({ text: line.slice(from) })
  return segments
}

/** A text line by line, with what would not show made visible: runs of blank lines, long blanks, zero-width and bidirectional characters. */
export function visibleLines(text: string): Segment[][] {
  const lines: Segment[][] = []
  let blanks = 0
  const flush = () => {
    if (blanks >= BLANK_RUN) lines.push([{ marker: `⋯ ${blanks} lignes vides ⋯` }])
    else for (let index = 0; index < blanks; index++) lines.push([{ text: '' }])
    blanks = 0
  }
  for (const line of text.split(NEWLINE)) {
    if (line.trim() === '') {
      blanks++
      continue
    }
    flush()
    lines.push(lineSegments(line))
  }
  flush()
  return lines
}

/** Folded, the main field shows this many lines, every other field fewer; « Tout afficher » shows the rest. */
const MAIN_LINES = 8
const FIELD_LINES = 4
/** Folded, a line longer than this is cut. */
const LINE_CHARS = 400

const MARKER = 'rounded-xs bg-code-k/15 px-1 text-code-k'
const BLOCK = 'm-0 rounded-sm border border-line bg-canvas px-2 py-1.5 font-mono text-xs leading-[18px] break-words whitespace-pre-wrap text-ink [overflow-wrap:anywhere]'

/** A line folded to `LINE_CHARS` characters, with a marker for what is left out. */
function foldLine(line: Segment[]): Segment[] {
  const kept: Segment[] = []
  let room = LINE_CHARS
  let left = 0
  for (const segment of line) {
    if ('marker' in segment) {
      if (room > 0) kept.push(segment)
      continue
    }
    if (room <= 0) {
      left += segment.text.length
      continue
    }
    kept.push({ text: segment.text.slice(0, room) })
    left += Math.max(0, segment.text.length - room)
    room -= segment.text.length
  }
  if (left > 0) kept.push({ marker: `⋯ ${left} car. de plus` })
  return kept
}

/** A field's text, line by line; folded, `limit` lines at most and a marker with the count of the others. */
function FieldText({ text, limit, open }: { text: string; limit: number; open: boolean }) {
  const lines = visibleLines(text)
  const shown = open ? lines : lines.slice(0, limit).map(foldLine)
  const hidden = lines.length - shown.length
  return (
    <pre className={BLOCK}>
      {shown.map((line, row) => (
        <span key={row}>
          {row > 0 ? '\n' : null}
          {line.map((segment, column) => ('marker' in segment ? <span key={column} className={MARKER}>{segment.marker}</span> : segment.text))}
        </span>
      ))}
      {hidden > 0 ? (
        <>
          {'\n'}
          <span className={MARKER}>{`⋯ ${hidden} ligne${hidden > 1 ? 's' : ''} de plus`}</span>
        </>
      ) : null}
    </pre>
  )
}

const lineLength = (line: Segment[]): number => line.reduce((sum, segment) => sum + ('text' in segment ? segment.text.length : 0), 0)

/** True when folding leaves something out of a field. */
const folds = (text: string, limit: number): boolean => {
  const lines = visibleLines(text)
  return lines.length > limit || lines.slice(0, limit).some((line) => lineLength(line) > LINE_CHARS)
}

/**
 * A tool permission prompt: the tool in the title, then the whole input: the field that says best what it does (its line
 * count when it has several), every other field under its name. Blank runs and invisible characters show as markers, long
 * fields fold behind « Tout afficher ». « Refuser » and « Autoriser » share the width when the dock is narrow.
 */
export function PermissionPrompt({ sessionId, toolUseId, question, detail }: { sessionId: string; toolUseId?: string | undefined; question: string; detail: string }) {
  const reply = useSessionReply(sessionId, toolUseId)
  const [open, setOpen] = useState(false)
  const request = permissionRequest(detail)
  const { main, fields } = request
  const mainLines = main ? lineCount(main.text) : 0
  const foldable = (main !== null && folds(main.text, MAIN_LINES)) || fields.some((field) => folds(field.text, FIELD_LINES))
  return (
    <section className="@container space-y-2 rounded-card border border-accent bg-card p-3" aria-label="Demande d'autorisation">
      <p className="m-0 flex flex-wrap items-center gap-2 text-sm font-medium text-ink">
        <Icon name="shield" size={16} className="text-accent" />
        {request.tool ? (
          <span className="min-w-0 break-words [overflow-wrap:anywhere]">
            Autoriser l'outil <span className="font-mono">{request.tool}</span> ?
          </span>
        ) : (
          "L'agent demande l'autorisation d'utiliser un outil."
        )}
        {mainLines > 1 ? <span className="rounded-full border border-code-k/50 bg-code-k/15 px-2 text-xs font-medium text-code-k">{`${mainLines} lignes`}</span> : null}
      </p>
      <div className={`space-y-2 ${open ? 'max-h-[50vh] overflow-auto' : ''}`}>
        {main ? <FieldText text={main.text} limit={MAIN_LINES} open={open} /> : null}
        {fields.map((field) => {
          const lines = lineCount(field.text)
          return (
            <div key={field.name} className="min-w-0 space-y-0.5">
              <p className="m-0 text-[11px] tracking-wide text-ink-faint uppercase">{lines > 1 ? `${field.name} · ${lines} lignes` : field.name}</p>
              <FieldText text={field.text} limit={FIELD_LINES} open={open} />
            </div>
          )
        })}
      </div>
      {foldable ? (
        <button type="button" className="text-xs font-medium text-accent underline-offset-2 hover:underline pointer-coarse:min-h-11" aria-expanded={open} onClick={() => setOpen((value) => !value)}>
          {open ? 'Réduire' : 'Tout afficher'}
        </button>
      ) : null}
      <div className="flex gap-2 @max-md:*:flex-1 @md:justify-end">
        <button type="button" className={`${SBTN_SECONDARY} pointer-coarse:min-h-11`} disabled={reply.locked} onClick={() => reply.run({ answers: { [question]: { answer: DENY } } })}>
          Refuser
        </button>
        <button type="button" className={`${SBTN_PRIMARY} pointer-coarse:min-h-11`} disabled={reply.locked} onClick={() => reply.run({ answers: { [question]: { answer: ALLOW } } })}>
          Autoriser
        </button>
      </div>
      <FeedbackLine feedback={reply.feedback} doneLabel={REPLY_SENT_LABEL} keepDone />
    </section>
  )
}
