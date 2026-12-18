import type { ToolCall } from '../../api/types'
import { buildUnifiedDiff, countAddDel } from '../issue/merge/diff'

/** Readable rows for a tool call: the input and the result as `label → value` lines, never raw JSON. Same rules as `aidp-desk` `graphic/toolview.rs`. */

export interface ToolRow {
  label: string
  text: string
  /** Shown in a mono block (command, output, diff…). */
  code: boolean
  tone?: 'ok' | 'err'
  /** The value was cut at `MAX_VALUE` characters. */
  truncated?: boolean
}

const LABELS: Record<string, string> = {
  goal: 'Objectif',
  context: 'Contexte',
  tasks: 'Tâche',
  summary: 'Résumé',
  status: 'Statut',
  duration: 'Durée',
  model: 'Modèle',
  description: 'Description',
  prompt: 'Prompt',
  subagent_type: 'Agent',
  command: 'Commande',
  cwd: 'Dossier',
  workdir: 'Dossier',
  timeout: 'Délai',
  background: 'Arrière-plan',
  output: 'Sortie',
  stdout: 'Sortie',
  stderr: 'Erreurs',
  error: 'Erreur',
  exit_code: 'Code',
  action: 'Action',
  session_id: 'Session',
  file_path: 'Fichier',
  path: 'Chemin',
  pattern: 'Motif',
  query: 'Requête',
  url: 'Adresse',
  urls: 'Adresses',
  old_string: 'Avant',
  new_string: 'Après',
  content: 'Contenu',
  title: 'Titre',
}
const CODE_KEYS = new Set(['command', 'cmd', 'output', 'stdout', 'stderr', 'old_string', 'new_string', 'content', 'patch', 'diff', 'script', 'code'])
/** Keys of an ACP envelope that carry no information of their own. */
const ENVELOPE = new Set(['kind', 'locations', 'content', 'title'])
const MAX_VALUE = 1500
const DIFF_KEYS = new Set(['patch', 'diff', 'old_string', 'new_string', 'old_text', 'new_text'])
const READ_ONLY = new Set(['read_file', 'search_files', 'read', 'grep', 'glob', 'ls', 'list_dir', 'list_files', 'skills_list', 'skill_view', 'tool_search', 'tool_describe', 'find_files', 'view_file'])

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)
const clip = (text: string, expanded: boolean) => (!expanded && text.length > MAX_VALUE ? `${text.slice(0, MAX_VALUE)}…` : text)

function flatten(value: unknown, path: string[], out: ToolRow[], expanded: boolean): void {
  const key = path[path.length - 1] ?? ''
  const label = path.map((part) => LABELS[part] ?? part).join(' › ')
  if (Array.isArray(value)) {
    if (value.every((item) => typeof item !== 'object' || item === null)) {
      if (value.length) out.push({ label, text: value.map(String).join(', '), code: false })
    } else value.forEach((item, index) => flatten(item, [...path.slice(0, -1), `${LABELS[key] ?? key} ${index + 1}`], out, expanded))
  } else if (isRecord(value)) {
    for (const [name, inner] of Object.entries(value)) flatten(inner, [...path, name], out, expanded)
  } else if (value !== null && value !== undefined && value !== '') {
    const full = String(value)
    const text = clip(full, expanded)
    const row: ToolRow = { label, text, code: CODE_KEYS.has(key), ...(text !== full ? { truncated: true } : {}) }
    if (key === 'exit_code') row.tone = Number(value) === 0 ? 'ok' : 'err'
    out.push(row)
  }
}

/** Text of an ACP `content: [{content: {text}}]` envelope. */
function envelopeText(content: unknown): string {
  if (!Array.isArray(content)) return ''
  return content
    .map((block) => (isRecord(block) && isRecord(block['content']) && typeof block['content']['text'] === 'string' ? block['content']['text'] : ''))
    .filter(Boolean)
    .join('\n')
}

/** Rows of a call input: the command or prompt first, then the other arguments. */
export function inputRows(input: unknown, options: { expanded?: boolean; omitDiffKeys?: boolean } = {}): ToolRow[] {
  const { expanded = false, omitDiffKeys = false } = options
  const out: ToolRow[] = []
  if (!isRecord(input)) {
    flatten(input, ['Entrée'], out, expanded)
    return out
  }
  const text = envelopeText(input['content'])
  const execute = input['kind'] === 'execute'
  const rest = Object.fromEntries(Object.entries(input).filter(([key]) => !ENVELOPE.has(key) && !(omitDiffKeys && DIFF_KEYS.has(key))))
  if (text && !('tasks' in input)) {
    out.push(execute ? { label: 'Commande', text: clip(text.replace(/^\$ /, ''), expanded), code: true } : { label: 'Contenu', text: clip(text, expanded), code: false })
  }
  if (typeof input['content'] === 'string') rest['content'] = input['content']
  flatten(rest, [], out, expanded)
  return out
}

/** Rows of a result: JSON object unfolded, ACP `- **key:** value` list split, any other text unchanged. */
export function resultRows(text: string, expanded = false): ToolRow[] {
  const trimmed = text.trim()
  if (trimmed.startsWith('{') || trimmed.startsWith('[')) {
    try {
      const rows: ToolRow[] = []
      flatten(JSON.parse(trimmed), [], rows, expanded)
      if (rows.length) return rows
    } catch {
      /* not JSON: shown as text */
    }
  }
  const lines = text.split('\n')
  const marker = /^- \*\*([\w .-]+):\*\* ?(.*)$/
  const first = lines.findIndex((line) => marker.test(line))
  if (first >= 0 && lines.slice(0, first).every((line) => /^\S+ result$/.test(line.trim()) || !line.trim())) {
    const rows: ToolRow[] = []
    let current: { key: string; text: string[] } | null = null
    const push = () => {
      if (current) flatten(current.text.join('\n').trim(), [current.key], rows, expanded)
    }
    for (const line of lines.slice(first)) {
      const match = marker.exec(line)
      if (match) {
        push()
        current = { key: match[1] ?? '', text: [match[2] ?? ''] }
      } else current?.text.push(line)
    }
    push()
    return rows
  }
  return text ? [{ label: '', text, code: false }] : []
}

/** A tool that only reads: its success is noise once the answer is written. */
export const isReadOnlyTool = (name: string): boolean => READ_ONLY.has(name.toLowerCase())

/** The diff an edit tool carries: a ready `patch`/`diff` (with `@@`), or `old_string`/`new_string` (`old_text`/`new_text`) turned into one. */
export function extractToolDiff(tool: ToolCall): { patch: string; additions: number; deletions: number } | null {
  const input = tool.input
  if (!isRecord(input)) return null
  for (const key of ['patch', 'diff']) {
    const value = input[key]
    if (typeof value === 'string' && value.includes('@@ ')) return { patch: value, ...countAddDel(value) }
  }
  for (const [from, to] of [['old_string', 'new_string'], ['old_text', 'new_text']] as const) {
    const before = input[from]
    const after = input[to]
    if (typeof before === 'string' && typeof after === 'string') {
      const patch = buildUnifiedDiff(before, after)
      return patch ? { patch, ...countAddDel(patch) } : null
    }
  }
  return null
}

const IMAGE_GENERATION_TOOL = /generate_image|create_image|image_to_pixelart|edit_image|inpaint_image|AssetGeneration_GenerateAsset/i

const numberOf = (value: unknown): number => (typeof value === 'number' ? value : Number(value))

/** Width / height of the image a running generation tool will produce (1 when the input does not say); null when `tool` is not a running image generation. */
export function generatingImageRatio(tool: ToolCall): number | null {
  if (tool.result !== undefined || !IMAGE_GENERATION_TOOL.test(tool.name)) return null
  const input = (tool.input ?? {}) as Record<string, unknown>
  const size = (input['image_size'] ?? input) as Record<string, unknown>
  const ratio = numberOf(size['width']) / numberOf(size['height'])
  if (Number.isFinite(ratio) && ratio > 0) return ratio
  const aspect = /^(\d+(?:\.\d+)?)\s*[:x/]\s*(\d+(?:\.\d+)?)$/.exec(String(input['aspect_ratio'] ?? '').trim())
  const parsed = aspect ? Number(aspect[1]) / Number(aspect[2]) : 1
  return Number.isFinite(parsed) && parsed > 0 ? parsed : 1
}
