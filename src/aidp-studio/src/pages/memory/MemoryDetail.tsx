import { Button } from '../../components/ui/Button'
import { Select, TextArea, TextInput } from '../../components/ui/Fields'
import { useState } from 'react'
import { ApiValidationError } from '../../api/http'
import { MEMORY_KINDS, type Memory, type MemoryKind } from '../../api/types/memory'
import { formatDateTime } from '../../lib/format'
import { KIND_LABEL, STATUS_LABEL, useApprove, useArchive, useEditMemory, useMerge } from './queries'

function ErrorLine({ error }: { error: unknown }) {
  if (!(error instanceof Error)) return null
  const extra = error instanceof ApiValidationError ? [...error.fields.map((field) => `${field.path} : ${field.message}`), ...error.general] : []
  return (
    <p role="alert" className="text-xs text-err">
      {[error.message, ...extra].join(' ; ')}
    </p>
  )
}

function EditForm({ memory, onDone }: { memory: Memory; onDone: () => void }) {
  const edit = useEditMemory()
  const [title, setTitle] = useState(memory.title)
  const [text, setText] = useState(memory.text)
  const [kind, setKind] = useState<MemoryKind>(memory.kind)
  return (
    <form
      className="flex flex-col gap-2"
      aria-label="Éditer la mémoire"
      onSubmit={(event) => {
        event.preventDefault()
        edit.mutate({ id: memory.id, patch: { title, text, kind } }, { onSuccess: onDone })
      }}
    >
      <TextInput value={title} onChange={(event) => setTitle(event.target.value)} aria-label="Titre" />
      <Select value={kind} onChange={(event) => setKind(event.target.value as MemoryKind)} aria-label="Type">
        {MEMORY_KINDS.map((value) => (
          <option key={value} value={value}>
            {KIND_LABEL[value]}
          </option>
        ))}
      </Select>
      <TextArea className="min-h-24" value={text} maxLength={600} onChange={(event) => setText(event.target.value)} aria-label="Texte" />
      <div className="flex gap-2">
        <Button type="submit" variant="primary" disabled={edit.isPending}>
          Enregistrer
        </Button>
        <Button onClick={onDone}>
          Annuler
        </Button>
      </div>
      <ErrorLine error={edit.error} />
    </form>
  )
}

/** One memory: text, scope, refs, and the actions of its life cycle (approve, archive, merge, edit). */
export function MemoryDetail({ memory }: { memory: Memory }) {
  const approve = useApprove()
  const archive = useArchive()
  const merge = useMerge()
  const [editing, setEditing] = useState(false)
  const [into, setInto] = useState('')
  const canApprove = memory.status === 'proposed' || memory.status === 'stale'
  const canArchive = memory.status !== 'archived' && memory.status !== 'superseded'
  const error = approve.error ?? archive.error ?? merge.error
  return (
    <section className="flex flex-col gap-3 rounded-card border border-line bg-card p-4" aria-label="Détail de la mémoire">
      <header>
        <h2 className="text-sm font-semibold text-ink">{memory.title}</h2>
        <p className="text-xs text-ink-muted">
          {memory.id} · {KIND_LABEL[memory.kind] ?? memory.kind} · {STATUS_LABEL[memory.status] ?? memory.status}
          {memory.uses !== undefined ? ` · ${memory.uses} usages` : ''}
          {memory.lastUsedAt ? ` · dernier ${formatDateTime(memory.lastUsedAt)}` : ''}
        </p>
      </header>
      {editing ? (
        <EditForm key={memory.id} memory={memory} onDone={() => setEditing(false)} />
      ) : (
        <>
          <p className="whitespace-pre-wrap text-ink">{memory.text}</p>
          <dl className="grid grid-cols-[6rem_1fr] gap-y-0.5 text-xs">
            {memory.scope?.route ? (
              <>
                <dt className="text-ink-muted">Route</dt>
                <dd>{memory.scope.route}</dd>
              </>
            ) : null}
            {memory.scope?.paths?.length ? (
              <>
                <dt className="text-ink-muted">Chemins</dt>
                <dd className="break-all">{memory.scope.paths.join(', ')}</dd>
              </>
            ) : null}
            {memory.scope?.tags?.length ? (
              <>
                <dt className="text-ink-muted">Tags</dt>
                <dd>{memory.scope.tags.join(', ')}</dd>
              </>
            ) : null}
            {memory.refs?.length ? (
              <>
                <dt className="text-ink-muted">Références</dt>
                <dd>{memory.refs.map((ref) => `${ref.type} ${ref.id}`).join(', ')}</dd>
              </>
            ) : null}
            {memory.supersedes ? (
              <>
                <dt className="text-ink-muted">Remplace</dt>
                <dd>{memory.supersedes}</dd>
              </>
            ) : null}
          </dl>
          <div className="flex flex-wrap items-center gap-2">
            {canApprove ? (
              <Button variant="primary" disabled={approve.isPending} onClick={() => approve.mutate(memory.id)}>
                Approuver
              </Button>
            ) : null}
            {canArchive ? (
              <Button disabled={archive.isPending} onClick={() => archive.mutate(memory.id)}>
                Archiver
              </Button>
            ) : null}
            <Button onClick={() => setEditing(true)}>
              Éditer
            </Button>
          </div>
          <form
            className="flex flex-wrap items-center gap-2"
            aria-label="Fusionner"
            onSubmit={(event) => {
              event.preventDefault()
              if (into.trim() !== '') merge.mutate({ id: memory.id, into: into.trim() }, { onSuccess: () => setInto('') })
            }}
          >
            <TextInput className="w-28" value={into} onChange={(event) => setInto(event.target.value)} placeholder="M-12" aria-label="Fusionner dans" />
            <Button type="submit" disabled={merge.isPending || into.trim() === ''}>
              Fusionner
            </Button>
          </form>
          <ErrorLine error={error} />
        </>
      )}
    </section>
  )
}
