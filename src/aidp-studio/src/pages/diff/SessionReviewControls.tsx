import { Button } from '../../components/ui/Button'
import { useId, useState, type ReactNode } from 'react'
import { useApiAction } from '../../api/actions'
import { FeedbackLine } from '../../components/ActionControls'
import { Icon } from '../../components/ui/Icon'
import { Marker } from '../../components/ui/Marker'
import type { DiffScope, FileTreeNode } from './diffModel'
import { commitSession, revertSessionFile, stageSessionFile, unstageSessionFile } from './diffQueries'

const SCOPES: readonly { id: DiffScope; label: string }[] = [
  { id: 'uncommitted', label: 'Non commité' },
  { id: 'branch', label: 'Branche' },
  { id: 'last', label: 'Dernier tour' },
]

const SEGMENT = 'relative isolate inline-flex h-6 items-center rounded-[2px] px-2 text-xs'

export function SegmentedChoice<T extends string>({ label, options, value, onChange }: { label: string; options: readonly { id: T; label: string }[]; value: T; onChange: (id: T) => void }) {
  const group = useId()
  return (
    <div className="inline-flex rounded-sm border border-line bg-canvas p-0.5" role="group" aria-label={label}>
      {options.map((option) => (
        <Button variant="bare" key={option.id} aria-pressed={value === option.id} onClick={() => onChange(option.id)} className={`${SEGMENT} ${value === option.id ? 'text-ink' : 'text-ink-muted hover:text-ink'}`}>
          {value === option.id ? <Marker group={group} className="absolute inset-0 -z-10 rounded-[2px] bg-raised" /> : null}
          {option.label}
        </Button>
      ))}
    </div>
  )
}

export function ScopeSwitch({ scope, onChange }: { scope: DiffScope; onChange: (scope: DiffScope) => void }) {
  return <SegmentedChoice label="Portée du diff" options={SCOPES} value={scope} onChange={onChange} />
}

export type ListMode = 'list' | 'tree'

export function ListModeSwitch({ mode, onChange }: { mode: ListMode; onChange: (mode: ListMode) => void }) {
  return <SegmentedChoice label="Affichage des fichiers" options={[{ id: 'list', label: 'Liste' }, { id: 'tree', label: 'Arbre' }]} value={mode} onChange={onChange} />
}

type FileOp = 'stage' | 'unstage' | 'revert'
const OPS: Record<FileOp, (sessionId: string, path: string) => Promise<unknown>> = { stage: stageSessionFile, unstage: unstageSessionFile, revert: revertSessionFile }

export function FileRowActions({ sessionId, path, onDone }: { sessionId: string; path: string; onDone: () => void }) {
  const [confirming, setConfirming] = useState(false)
  const action = useApiAction(async (op: FileOp) => {
    await OPS[op](sessionId, path)
    onDone()
  })
  const busy = action.feedback.pending
  return (
    <div className="flex flex-wrap items-center gap-1 pb-1 pl-5">
      <Button size="xs" className="disabled:opacity-50" disabled={busy} onClick={() => action.run('stage')}>Stage</Button>
      <Button size="xs" className="disabled:opacity-50" disabled={busy} onClick={() => action.run('unstage')}>Unstage</Button>
      {confirming ? (
        <>
          <span className="text-[11px] text-err">Confirmer ?</span>
          <Button size="xs" className="disabled:opacity-50" disabled={busy} onClick={() => { setConfirming(false); action.run('revert') }}>Annuler</Button>
          <Button size="xs" className="disabled:opacity-50" onClick={() => setConfirming(false)}>Non</Button>
        </>
      ) : (
        <Button size="xs" className="disabled:opacity-50" disabled={busy} onClick={() => setConfirming(true)}>Annuler</Button>
      )}
      <FeedbackLine feedback={action.feedback} />
    </div>
  )
}

export function CommitForm({ sessionId, onDone }: { sessionId: string; onDone: () => void }) {
  const [message, setMessage] = useState('')
  const [summary, setSummary] = useState<string | null>(null)
  const commit = useApiAction(async () => {
    const reply = await commitSession(sessionId, message)
    setSummary(reply.summary ?? 'Commit créé.')
    setMessage('')
    onDone()
  })
  return (
    <form className="mt-auto flex flex-col gap-1 border-t border-line px-1.5 pt-2" aria-label="Commit" onSubmit={(event) => { event.preventDefault(); setSummary(null); commit.run() }}>
      <input value={message} onChange={(event) => setMessage(event.target.value)} placeholder="Message de commit" aria-label="Message de commit" className="h-7 rounded-sm border border-line bg-canvas px-2 text-xs text-ink" />
      <Button type="submit" variant="primary" disabled={commit.feedback.pending || message.trim() === ''}>Commiter</Button>
      <FeedbackLine feedback={commit.feedback} />
      {summary && commit.feedback.done ? <p className="text-xs text-ok" role="status">{summary}</p> : null}
    </form>
  )
}

export function FileTree({ nodes, depth = 0, activePath, onSelect, renderExtra }: { nodes: readonly FileTreeNode[]; depth?: number; activePath: string | undefined; onSelect: (path: string) => void; renderExtra?: ((path: string) => ReactNode) | undefined }) {
  return (
    <ul className="m-0 list-none p-0">
      {nodes.map((node) => (
        <li key={`${node.file ? 'f' : 'd'}:${node.path}`}>
          {node.file ? (
            <>
              <Button variant="bare" aria-current={activePath === node.path ? 'true' : undefined} onClick={() => onSelect(node.path)} style={{ paddingLeft: depth * 12 + 8 }} className={`flex h-[28px] w-full items-center gap-1.5 rounded-sm pr-1.5 text-left font-mono text-xs ${activePath === node.path ? 'bg-raised text-ink' : 'text-ink-soft hover:bg-card'}`}>
                <Icon name="file" size={13} className="text-ink-faint" />
                <span className="truncate">{node.name}</span>
                <span className="ml-auto text-[11px] tabular-nums"><span className="text-ok">+{node.file.additions}</span> <span className="text-err">−{node.file.deletions}</span></span>
              </Button>
              {renderExtra?.(node.path)}
            </>
          ) : (
            <>
              <div style={{ paddingLeft: depth * 12 + 8 }} className="flex h-[26px] items-center gap-1.5 font-mono text-xs text-ink-faint">
                <Icon name="chevronDown" size={12} />
                <span className="truncate">{node.name}</span>
              </div>
              <FileTree nodes={node.children} depth={depth + 1} activePath={activePath} onSelect={onSelect} renderExtra={renderExtra} />
            </>
          )}
        </li>
      ))}
    </ul>
  )
}
