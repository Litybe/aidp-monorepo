import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { queryKeys } from '../../api/queries'
import { apiSend } from '../../api/send'
import { INPUT } from '../../components/ui/classes'
import { Icon } from '../../components/ui/Icon'
import { showToast } from '../../lib/toast'

/** Returns the trimmed title if non-empty and changed from `current`, else `null`. */
export function normalizeSessionTitle(draft: string, current: string): string | null {
  const next = draft.trim()
  if (!next || next === current.trim()) return null
  return next
}

/** Mutates `PATCH /api/sessions/:id { title }` and invalidates session list/detail queries. */
export function useRenameSession() {
  const queryClient = useQueryClient()
  return useMutation({
    retry: false,
    mutationFn: ({ id, title }: { id: string; title: string }) =>
      apiSend('PATCH', `/sessions/${encodeURIComponent(id)}`, { title }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.sessions })
    },
    onError: (error) => {
      const message = error instanceof Error ? error.message : 'erreur inconnue'
      showToast(`Renommage impossible : ${message}`)
    },
  })
}

/** Inline input for renaming a daemon session. Enter/blur commits, Escape cancels. */
export function SessionTitleInput({
  value,
  onCommit,
  onCancel,
  className = '',
  ariaLabel = 'Renommer la session',
}: {
  value: string
  onCommit: (nextTitle: string) => void
  onCancel: () => void
  className?: string
  ariaLabel?: string
}) {
  const [draft, setDraft] = useState(value)
  const done = useRef(false)
  const inputRef = useRef<HTMLInputElement>(null)

  useEffect(() => {
    inputRef.current?.focus()
    inputRef.current?.select()
  }, [])

  const finish = (commit: boolean) => {
    if (done.current) return
    done.current = true
    if (!commit) {
      onCancel()
      return
    }
    const next = normalizeSessionTitle(draft, value)
    if (next === null) onCancel()
    else onCommit(next)
  }

  return (
    <input
      ref={inputRef}
      type="text"
      value={draft}
      aria-label={ariaLabel}
      className={`${INPUT} h-6 min-w-0 px-1.5 py-0 text-sm ${className}`}
      onChange={(event) => setDraft(event.target.value)}
      onClick={(event) => {
        event.preventDefault()
        event.stopPropagation()
      }}
      onDoubleClick={(event) => {
        event.preventDefault()
        event.stopPropagation()
      }}
      onMouseDown={(event) => event.stopPropagation()}
      onPointerDown={(event) => event.stopPropagation()}
      onKeyDown={(event) => {
        event.stopPropagation()
        if (event.key === 'Enter') {
          event.preventDefault()
          finish(true)
        } else if (event.key === 'Escape') {
          event.preventDefault()
          finish(false)
        }
      }}
      onBlur={() => finish(true)}
    />
  )
}

/** Pencil icon button that starts inline rename without opening the parent link/row. */
export function RenameSessionButton({
  title,
  onClick,
  className = '',
}: {
  title: string
  onClick: () => void
  className?: string
}) {
  return (
    <button
      type="button"
      aria-label={`Renommer ${title}`}
      title="Renommer"
      onClick={(event) => {
        event.preventDefault()
        event.stopPropagation()
        onClick()
      }}
      onDoubleClick={(event) => {
        event.preventDefault()
        event.stopPropagation()
      }}
      className={`grid size-6 shrink-0 place-items-center rounded-sm text-ink-faint hover:bg-raised hover:text-ink pointer-coarse:size-9 ${className}`}
    >
      <Icon name="edit" size={13} />
    </button>
  )
}
