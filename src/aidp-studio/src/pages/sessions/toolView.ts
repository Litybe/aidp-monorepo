/** Readable rows for a tool call: the input and the result as `label → value` lines, never raw JSON. Same rules as `aidp-desk` `graphic/toolview.rs`. */

export interface ToolRow {
  label: string
  text: string
  /** Shown in a mono block (command, output, diff…). */
  code: boolean
  tone?: 'ok' | 'err'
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

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)
const clip = (text: string) => (text.length > MAX_VALUE ? `${text.slice(0, MAX_VALUE)}…` : text)

function flatten(value: unknown, path: string[], out: ToolRow[]): void {
  const key = path[path.length - 1] ?? ''
  const label = path.map((part) => LABELS[part] ?? part).join(' › ')
  if (Array.isArray(value)) {
    if (value.every((item) => typeof item !== 'object' || item === null)) {
      if (value.length) out.push({ label, text: value.map(String).join(', '), code: false })
    } else value.forEach((item, index) => flatten(item, [...path.slice(0, -1), `${LABELS[key] ?? key} ${index + 1}`], out))
  } else if (isRecord(value)) {
    for (const [name, inner] of Object.entries(value)) flatten(inner, [...path, name], out)
  } else if (value !== null && value !== undefined && value !== '') {
    const text = clip(String(value))
    const row: ToolRow = { label, text, code: CODE_KEYS.has(key) }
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
export function inputRows(input: unknown): ToolRow[] {
  const out: ToolRow[] = []
  if (!isRecord(input)) {
    flatten(input, ['Entrée'], out)
    return out
  }
  const text = envelopeText(input['content'])
  const execute = input['kind'] === 'execute'
  const rest = Object.fromEntries(Object.entries(input).filter(([key]) => !ENVELOPE.has(key)))
  if (text && !('tasks' in input)) {
    out.push(execute ? { label: 'Commande', text: clip(text.replace(/^\$ /, '')), code: true } : { label: 'Contenu', text: clip(text), code: false })
  }
  if (typeof input['content'] === 'string') rest['content'] = input['content']
  flatten(rest, [], out)
  return out
}

/** Rows of a result: JSON object unfolded, ACP `- **key:** value` list split, any other text unchanged. */
export function resultRows(text: string): ToolRow[] {
  const trimmed = text.trim()
  if (trimmed.startsWith('{') || trimmed.startsWith('[')) {
    try {
      const rows: ToolRow[] = []
      flatten(JSON.parse(trimmed), [], rows)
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
      if (current) flatten(current.text.join('\n').trim(), [current.key], rows)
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
