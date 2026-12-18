import { useQueryClient } from '@tanstack/react-query'
import { Link, useSearch } from '@tanstack/react-router'
import { Fragment, useEffect, useMemo, useState } from 'react'
import { apiPost, useApiAction } from '../../api/actions'
import { useTicketPr } from '../../api/f1queries'
import type { DiffFile } from '../../api/generated/DiffFile'
import type { DiffLine } from '../../api/generated/DiffLine'
import { FeedbackLine } from '../../components/ActionControls'
import { BUTTON, BUTTON_PRIMARY, SBTN_PRIMARY, SBTN_SECONDARY } from '../../components/ui/classes'
import { EmptyState } from '../../components/ui/EmptyState'
import { Icon } from '../../components/ui/Icon'
import { Pill } from '../../components/ui/Pill'
import { isEditable } from '../../lib/shortcuts'
import { alertsByPath, ALERT_LABELS, baseName, buildFileTree, commentTargetOfLine, groupFilesByDir, parseDiffSearch, prRepoFromUrl, toSplitRows, type DiffScope, type InlineCommentTarget, type PrThread } from './diffModel'
import { diffKeys, usePrThreads, useStructuredDiff } from './diffQueries'
import { DiffCaptures } from './DiffCaptures'
import { CommitForm, FileRowActions, FileTree, ListModeSwitch, ScopeSwitch, type ListMode } from './SessionReviewControls'

type ViewMode = 'unified' | 'split'

const LINE_BG: Record<DiffLine['kind'], string> = {
  add: 'bg-ok/10',
  del: 'bg-err/10',
  context: '',
  note: 'text-ink-faint italic',
}

const GUTTER_CLS: Record<DiffLine['kind'], string> = {
  add: 'bg-ok/16 text-ok',
  del: 'bg-err/16 text-err',
  context: 'bg-panel/80 text-ink-faint',
  note: 'bg-panel/80 text-ink-faint',
}

const MARK_CHAR: Record<DiffLine['kind'], string> = {
  add: '+',
  del: '−',
  context: '',
  note: '',
}

function ThreadCard({ thread }: { thread: PrThread }) {
  const first = thread.comments[0]
  const rest = thread.comments.slice(1)
  if (!first) return null
  return (
    <div className="my-1.5 mr-3 ml-12 rounded-md border border-line-strong bg-card text-[13px] whitespace-normal sm:ml-[108px]">
      <div className="flex items-center gap-2 border-b border-line px-2.5 py-1.5 text-xs">
        <span className="font-semibold text-ink">{first.author}</span>
        {thread.line ? <span className="text-ink-faint">ligne {thread.line}</span> : null}
        <span className="ml-auto">
          <Pill tone={thread.isResolved ? 'ok' : 'warn'}>{thread.isResolved ? 'Résolu' : 'Ouvert'}</Pill>
        </span>
      </div>
      <div className="space-y-2 px-2.5 py-2 text-ink-soft">
        <p className="leading-relaxed whitespace-pre-wrap">{first.body}</p>
        {rest.map((c) => (
          <div key={c.id} className="border-t border-line pt-1.5">
            <span className="font-semibold text-ink">{c.author}</span>{' '}
            <span className="whitespace-pre-wrap">{c.body}</span>
          </div>
        ))}
      </div>
    </div>
  )
}

function InlineCommentComposer({
  repo,
  number,
  path,
  target,
  onClose,
  onPosted,
}: {
  repo: string | undefined
  number: number | undefined
  path: string
  target: InlineCommentTarget
  onClose: () => void
  onPosted: () => void
}) {
  const [body, setBody] = useState('')
  const canPost = Boolean(repo && number)
  const post = useApiAction(async () => {
    if (!repo || !number) throw new Error('Commentaire inline disponible uniquement sur une PR ouverte.')
    const trimmed = body.trim()
    if (!trimmed) throw new Error('Le commentaire est vide.')
    await apiPost('/prs/review-comments', {
      repo,
      number,
      path,
      line: target.line,
      side: target.side,
      body: trimmed,
    })
    setBody('')
    onPosted()
  })
  return (
    <div className="my-1.5 mr-3 ml-12 rounded-md border border-accent bg-card text-[13px] whitespace-normal sm:ml-[108px]">
      <div className="flex items-center gap-2 border-b border-line px-2.5 py-1.5 text-xs">
        <span className="grid size-[18px] place-items-center rounded-[2px] bg-raised font-pixel text-[11px] text-ink">PR</span>
        <b className="font-semibold text-ink">Nouveau commentaire</b>
        <span className="font-mono text-ink-faint">ligne {target.line} ({target.side})</span>
        <button type="button" onClick={onClose} aria-label="Fermer le commentaire" className="ml-auto text-ink-faint hover:text-ink">
          <Icon name="x" size={14} />
        </button>
      </div>
      <div className="p-2.5">
        <textarea
          rows={2}
          value={body}
          aria-label="Commentaire sur le diff"
          onChange={(e) => setBody(e.target.value)}
          placeholder={canPost ? 'Écrire un commentaire sur cette ligne…' : 'Ouvrez la PR associée pour publier un commentaire GitHub.'}
          disabled={!canPost || post.feedback.pending}
          className="w-full rounded-sm border border-line-strong bg-canvas px-2.5 py-1.5 text-[13px] text-ink placeholder:text-ink-faint focus:border-accent focus:outline-none"
        />
        <FeedbackLine feedback={post.feedback} />
      </div>
      <div className="flex items-center gap-2 border-t border-line px-2.5 py-1.5">
        <button
          type="button"
          className={SBTN_PRIMARY}
          disabled={!canPost || post.feedback.pending || body.trim() === ''}
          onClick={() => post.run()}
        >
          <Icon name="comment" size={13} />
          Commenter
        </button>
        <button type="button" className={SBTN_SECONDARY} onClick={onClose}>
          Annuler
        </button>
      </div>
    </div>
  )
}

function UnifiedHunks({
  file,
  threads,
  selectedTarget,
  onSelectLine,
  composer,
}: {
  file: DiffFile
  threads: readonly PrThread[]
  selectedTarget: InlineCommentTarget | null
  onSelectLine: (target: InlineCommentTarget) => void
  composer: (target: InlineCommentTarget) => React.ReactNode
}) {
  return (
    <div className="font-mono text-[12.5px] leading-5">
      {file.hunks.map((hunk, hIdx) => (
        <Fragment key={hIdx}>
          <div className="grid h-6 grid-cols-[44px_44px_18px_minmax(0,1fr)] border-y border-line bg-card leading-6 text-ink-faint">
            <span className="col-span-full truncate px-2">{hunk.header}</span>
          </div>
          {hunk.lines.map((line, lIdx) => {
            const target = commentTargetOfLine(line)
            const isSelected =
              selectedTarget !== null && target !== null && selectedTarget.line === target.line && selectedTarget.side === target.side
            const lineThreads = threads.filter((t) => t.line !== null && (t.line === line.newLine || t.line === line.oldLine))
            return (
              <Fragment key={lIdx}>
                <div
                  onClick={() => target && onSelectLine(target)}
                  className={`group grid grid-cols-[44px_44px_18px_minmax(0,1fr)] whitespace-pre ${LINE_BG[line.kind]} ${
                    target ? 'cursor-pointer hover:bg-raised/40' : ''
                  } ${isSelected ? 'shadow-[inset_0_0_0_1px_var(--color-accent)]' : ''}`}
                >
                  {target ? (
                    <button
                      type="button"
                      aria-label={`Commenter la ligne ${target.line} (${target.side})`}
                      onClick={(e) => {
                        e.stopPropagation()
                        onSelectLine(target)
                      }}
                      className={`px-1 text-right tabular-nums select-none hover:underline ${GUTTER_CLS[line.kind]}`}
                    >
                      {line.oldLine ?? ''}
                    </button>
                  ) : (
                    <span className={`px-1 text-right tabular-nums select-none ${GUTTER_CLS[line.kind]}`}>{line.oldLine ?? ''}</span>
                  )}
                  <span className={`px-1 text-right tabular-nums select-none ${GUTTER_CLS[line.kind]}`}>{line.newLine ?? ''}</span>
                  <span className={`text-center select-none ${GUTTER_CLS[line.kind]}`}>{MARK_CHAR[line.kind]}</span>
                  <span className="min-w-0 overflow-x-auto px-1.5 text-ink">{line.text === '' ? ' ' : line.text}</span>
                </div>
                {lineThreads.map((t) => (
                  <ThreadCard key={t.id} thread={t} />
                ))}
                {isSelected && target ? composer(target) : null}
              </Fragment>
            )
          })}
        </Fragment>
      ))}
    </div>
  )
}

function SplitHunks({
  file,
  threads,
  selectedTarget,
  onSelectLine,
  composer,
}: {
  file: DiffFile
  threads: readonly PrThread[]
  selectedTarget: InlineCommentTarget | null
  onSelectLine: (target: InlineCommentTarget) => void
  composer: (target: InlineCommentTarget) => React.ReactNode
}) {
  return (
    <div className="font-mono text-[12.5px] leading-5">
      {file.hunks.map((hunk, hIdx) => {
        const rows = toSplitRows(hunk.lines)
        return (
          <Fragment key={hIdx}>
            <div className="border-y border-line bg-card px-2 leading-6 text-ink-faint">{hunk.header}</div>
            {rows.map((row, rIdx) => {
              const rightTarget = row.right ? commentTargetOfLine(row.right) : null
              const leftTarget = row.left ? commentTargetOfLine(row.left) : null
              const leftSelected =
                selectedTarget !== null && leftTarget !== null && selectedTarget.line === leftTarget.line && selectedTarget.side === leftTarget.side
              const rightSelected =
                selectedTarget !== null && rightTarget !== null && selectedTarget.line === rightTarget.line && selectedTarget.side === rightTarget.side
              const composerTarget = leftSelected ? leftTarget : rightSelected ? rightTarget : null
              const rowThreads = threads.filter(
                (t) => t.line !== null && (t.line === row.left?.oldLine || t.line === row.right?.newLine || t.line === row.right?.oldLine),
              )
              return (
                <Fragment key={rIdx}>
                  <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] divide-x divide-line whitespace-pre">
                    <div
                      onClick={() => leftTarget && onSelectLine(leftTarget)}
                      className={`grid grid-cols-[44px_18px_minmax(0,1fr)] ${row.left ? LINE_BG[row.left.kind] : 'bg-panel/40'} ${
                        leftTarget ? 'cursor-pointer hover:bg-raised/40' : ''
                      } ${leftSelected ? 'shadow-[inset_0_0_0_1px_var(--color-accent)]' : ''}`}
                    >
                      {leftTarget ? (
                        <button
                          type="button"
                          aria-label={`Commenter la ligne ${leftTarget.line} (${leftTarget.side})`}
                          onClick={(e) => {
                            e.stopPropagation()
                            onSelectLine(leftTarget)
                          }}
                          className={`px-1 text-right tabular-nums select-none hover:underline ${row.left ? GUTTER_CLS[row.left.kind] : ''}`}
                        >
                          {row.left?.oldLine ?? ''}
                        </button>
                      ) : (
                        <span className={`px-1 text-right tabular-nums select-none ${row.left ? GUTTER_CLS[row.left.kind] : ''}`}>
                          {row.left?.oldLine ?? ''}
                        </span>
                      )}
                      <span className={`text-center select-none ${row.left ? GUTTER_CLS[row.left.kind] : ''}`}>
                        {row.left ? MARK_CHAR[row.left.kind] : ''}
                      </span>
                      <span className="min-w-0 px-1.5 break-all whitespace-pre-wrap text-ink">{row.left?.text ?? ' '}</span>
                    </div>
                    <div
                      onClick={() => rightTarget && onSelectLine(rightTarget)}
                      className={`grid grid-cols-[44px_18px_minmax(0,1fr)] ${row.right ? LINE_BG[row.right.kind] : 'bg-panel/40'} ${
                        rightTarget ? 'cursor-pointer hover:bg-raised/40' : ''
                      } ${rightSelected ? 'shadow-[inset_0_0_0_1px_var(--color-accent)]' : ''}`}
                    >
                      {rightTarget ? (
                        <button
                          type="button"
                          aria-label={`Commenter la ligne ${rightTarget.line} (${rightTarget.side})`}
                          onClick={(e) => {
                            e.stopPropagation()
                            onSelectLine(rightTarget)
                          }}
                          className={`px-1 text-right tabular-nums select-none hover:underline ${row.right ? GUTTER_CLS[row.right.kind] : ''}`}
                        >
                          {row.right?.newLine ?? ''}
                        </button>
                      ) : (
                        <span className={`px-1 text-right tabular-nums select-none ${row.right ? GUTTER_CLS[row.right.kind] : ''}`}>
                          {row.right?.newLine ?? ''}
                        </span>
                      )}
                      <span className={`text-center select-none ${row.right ? GUTTER_CLS[row.right.kind] : ''}`}>
                        {row.right ? MARK_CHAR[row.right.kind] : ''}
                      </span>
                      <span className="min-w-0 px-1.5 break-all whitespace-pre-wrap text-ink">{row.right?.text ?? ' '}</span>
                    </div>
                  </div>
                  {rowThreads.map((t) => (
                    <ThreadCard key={t.id} thread={t} />
                  ))}
                  {composerTarget ? composer(composerTarget) : null}
                </Fragment>
              )
            })}
          </Fragment>
        )
      })}
    </div>
  )
}

export default function DiffPage() {
  const rawSearch = useSearch({ strict: false }) as Record<string, unknown>
  const target = useMemo(() => parseDiffSearch(rawSearch), [rawSearch])
  const ticketPr = useTicketPr(target.key ?? '', Boolean(target.key && (!target.repo || !target.number)))
  const repo = target.repo ?? prRepoFromUrl(ticketPr.data?.url) ?? undefined
  const number = target.number ?? ticketPr.data?.number ?? undefined

  const [scope, setScope] = useState<DiffScope>('uncommitted')
  const [listMode, setListMode] = useState<ListMode>('list')
  const diffQuery = useStructuredDiff(repo, number, target.sessionId, scope)
  const detailQuery = usePrThreads(repo, number)
  const queryClient = useQueryClient()

  const [selectedPath, setSelectedPath] = useState<string | null>(target.file ?? null)
  const [viewMode, setViewMode] = useState<ViewMode>('unified')
  const [commentLine, setCommentLine] = useState<InlineCommentTarget | null>(null)

  const files = useMemo(() => diffQuery.data?.files ?? [], [diffQuery.data])
  const activeFile = useMemo(() => {
    if (files.length === 0) return null
    return files.find((f) => f.path === selectedPath) ?? files[0] ?? null
  }, [files, selectedPath])

  const groups = useMemo(() => groupFilesByDir(files), [files])
  const tree = useMemo(() => buildFileTree(files), [files])
  const sessionId = target.sessionId
  const reviewActions = Boolean(sessionId) && scope === 'uncommitted'
  const refreshSession = () => {
    void queryClient.invalidateQueries({ queryKey: ['diff', 'session'] })
    void queryClient.invalidateQueries({ queryKey: ['sessions'] })
  }
  const selectFile = (path: string) => {
    setSelectedPath(path)
    setCommentLine(null)
  }
  const rowActions = (path: string) => (reviewActions && sessionId ? <FileRowActions sessionId={sessionId} path={path} onDone={refreshSession} /> : null)
  const alertMap = useMemo(() => alertsByPath(diffQuery.data?.alerts), [diffQuery.data])
  const viewedCount = useMemo(() => files.filter((f) => f.viewed).length, [files])
  const openThreads = useMemo(() => (detailQuery.data?.reviewThreads ?? []).filter((t) => !t.isResolved), [detailQuery.data])
  const activeThreads = useMemo(
    () => (activeFile ? (detailQuery.data?.reviewThreads ?? []).filter((t) => t.path === activeFile.path) : []),
    [detailQuery.data, activeFile],
  )

  const markViewed = useApiAction(async () => {
    if (!repo || !number || !activeFile) return
    await apiPost('/prs/viewed', { repo, number, path: activeFile.path, viewed: !activeFile.viewed })
    await queryClient.invalidateQueries({ queryKey: diffKeys.pr(repo, number) })
  })

  const submitReview = useApiAction(async (event: 'APPROVE' | 'REQUEST_CHANGES') => {
    if (!repo || !number) return
    await apiPost('/prs/review', { repo, number, event, body: '', comments: [] })
    await queryClient.invalidateQueries({ queryKey: diffKeys.pr(repo, number) })
    await queryClient.invalidateQueries({ queryKey: diffKeys.detail(repo, number) })
  })

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || isEditable(event.target) || files.length === 0) return
      if (event.key === 'n') {
        event.preventDefault()
        const idx = activeFile ? files.findIndex((f) => f.path === activeFile.path) : -1
        const next = files[(idx + 1) % files.length]
        if (next) {
          setSelectedPath(next.path)
          setCommentLine(null)
        }
      } else if (event.key === 'c' && activeFile) {
        event.preventDefault()
        const firstLine = activeFile.hunks.flatMap((h) => h.lines).map(commentTargetOfLine).find((t) => t !== null) ?? null
        if (firstLine) setCommentLine(firstLine)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [files, activeFile])

  if (!repo && !target.sessionId && !target.key) {
    return (
      <div className="mx-auto mt-16 max-w-md p-4">
        <EmptyState icon="pr" title="Aucun diff sélectionné" hint="Ouvrez un diff depuis le Board, une Session ou l'Inbox.">
          <Link to="/board" className={`${BUTTON} mt-2`}>
            Aller au Board
          </Link>
        </EmptyState>
      </div>
    )
  }

  if (diffQuery.isPending || (target.key && ticketPr.isLoading)) {
    return <p className="p-4 text-ink-faint">Chargement du diff…</p>
  }

  if (diffQuery.isError) {
    return (
      <div className="p-4">
        <p className="text-err">Diff illisible : {diffQuery.error.message}</p>
      </div>
    )
  }

  const diff = diffQuery.data
  if (!diff) return null

  const effectiveRepo = diff.repo ?? repo
  const effectiveNumber = diff.number ?? number
  const title = diff.title ?? (diff.branch ? `Branche ${diff.branch}` : 'Revue de diff')

  return (
    <section className="flex h-full min-h-0 flex-col bg-canvas">
      <header className="flex flex-none flex-col gap-2 border-b border-line bg-panel px-4 py-2.5">
        <div className="flex flex-wrap items-center gap-2.5">
          <Icon name="pr" size={16} className="text-ink-muted" />
          <h1 className="font-serif text-[20px] leading-tight font-medium text-ink">{title}</h1>
          {effectiveNumber ? <span className="font-mono text-xs text-ink-faint">#{effectiveNumber}</span> : null}
          {diff.state ? <Pill tone={diff.state === 'open' ? 'accent' : 'muted'}>{diff.state}</Pill> : null}
          <div className="ml-auto flex flex-wrap items-center gap-2">
            {effectiveRepo && effectiveNumber ? (
              <>
                <button
                  type="button"
                  className={BUTTON}
                  disabled={submitReview.feedback.pending}
                  onClick={() => submitReview.run('REQUEST_CHANGES')}
                >
                  <Icon name="x" size={14} />
                  Demander des changements
                </button>
                <button
                  type="button"
                  className={BUTTON_PRIMARY}
                  disabled={submitReview.feedback.pending}
                  onClick={() => submitReview.run('APPROVE')}
                >
                  <Icon name="check" size={14} />
                  Approuver la PR
                </button>
              </>
            ) : null}
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-4 text-xs text-ink-muted">
          {diff.branch ? (
            <span className="flex items-center gap-1.5 font-mono">
              <Icon name="branch" size={13} />
              {diff.branch}
              {diff.baseBranch ? ` → ${diff.baseBranch}` : ''}
            </span>
          ) : null}
          {target.key ? (
            <Link to="/issue/$key" params={{ key: target.key }} className="font-mono hover:text-accent">
              Ticket {target.key}
            </Link>
          ) : null}
          <span className="flex items-center gap-1.5 font-mono">
            <span className="text-ok">+{diff.insertions}</span>
            <span className="text-err">−{diff.deletions}</span>
          </span>
          <FeedbackLine feedback={submitReview.feedback} />
          {sessionId ? <ScopeSwitch scope={scope} onChange={setScope} /> : null}
        </div>
      </header>
      {target.key ? <DiffCaptures ticketKey={target.key} /> : null}
      {alertMap.size > 0 ? (
        <div role="alert" className="flex-none border-b border-line bg-panel px-3 py-2 text-xs text-ink-muted">
          <span className="font-medium text-err">
            {alertMap.size} fichier{alertMap.size > 1 ? 's' : ''} Unity à vérifier avant fusion
          </span>
          <ul className="mt-1 max-h-20 space-y-0.5 overflow-y-auto font-mono text-[11px]">
            {[...alertMap].map(([path, kinds]) => (
              <li key={path} className="truncate">
                {path} · {kinds.map((kind) => ALERT_LABELS[kind]).join(' ; ')}
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      <div className="grid min-h-0 flex-1 grid-cols-1 overflow-hidden md:grid-cols-[268px_minmax(0,1fr)]">
        <aside className="flex min-h-0 flex-col gap-0.5 overflow-y-auto border-b border-line bg-panel px-1.5 py-2 md:border-r md:border-b-0" aria-label="Fichiers modifiés">
          <div className="flex items-center gap-2 px-1.5 pb-1.5">
            <h2 className="text-[13px] font-semibold text-ink">Fichiers modifiés</h2>
            <span className="rounded-xs border border-line px-1 font-mono text-[11px] text-ink-faint tabular-nums">{files.length}</span>
            {effectiveNumber ? (
              <span className="ml-auto font-mono text-[11px] text-ink-faint tabular-nums">
                {viewedCount}/{files.length} vus
              </span>
            ) : null}
          </div>
          {sessionId ? (
            <div className="px-1.5 pb-1">
              <ListModeSwitch mode={listMode} onChange={setListMode} />
            </div>
          ) : null}
          {sessionId && listMode === 'tree' ? (
            <FileTree nodes={tree} activePath={activeFile?.path} onSelect={selectFile} renderExtra={rowActions} />
          ) : null}
          {sessionId && listMode === 'tree' ? null : groups.map((group) => (
            <div key={group.dir} className="mb-1">
              <div className="flex h-[26px] items-center gap-1.5 px-1.5 font-mono text-xs text-ink-faint">
                <Icon name="chevronDown" size={12} />
                <span className="truncate">{group.dir}</span>
              </div>
              {group.files.map((file) => {
                const current = activeFile?.path === file.path
                return (
                  <Fragment key={file.path}>
                  <button
                    type="button"
                    aria-current={current ? 'true' : undefined}
                    onClick={() => {
                      setSelectedPath(file.path)
                      setCommentLine(null)
                    }}
                    className={`grid h-[30px] w-full grid-cols-[14px_minmax(0,1fr)_auto_14px] items-center gap-1.5 rounded-sm pr-1.5 pl-5 text-left font-mono text-xs transition-colors ${
                      current ? 'bg-raised font-medium text-ink' : 'text-ink-soft hover:bg-card'
                    }`}
                  >
                    <Icon name="file" size={13} className="text-ink-faint" />
                    <span className="truncate">{baseName(file.path)}</span>
                    <span className="flex gap-1 text-[11px] tabular-nums">
                      {alertMap.has(file.path) ? (
                        <span className="text-err" role="img" aria-label="Alerte Unity" title={(alertMap.get(file.path) ?? []).map((kind) => ALERT_LABELS[kind]).join(' ; ')}>
                          ⚠
                        </span>
                      ) : null}
                      <span className="text-ok">+{file.additions}</span>
                      <span className="text-err">−{file.deletions}</span>
                    </span>
                    <span
                      className={`grid size-3 place-items-center rounded-[2px] border ${
                        file.viewed ? 'border-ink-muted text-ink-muted' : 'border-line-strong'
                      }`}
                    >
                      {file.viewed ? <Icon name="check" size={9} /> : null}
                    </span>
                  </button>
                  {rowActions(file.path)}
                  </Fragment>
                )
              })}
            </div>
          ))}
          {openThreads.length > 0 ? (
            <div className="mt-auto rounded-md border border-line bg-card p-2 text-xs text-ink-muted">
              <span className="font-medium text-ink">
                {openThreads.length} commentaire{openThreads.length > 1 ? 's' : ''} ouvert{openThreads.length > 1 ? 's' : ''}
              </span>
              <p className="truncate font-mono text-[11px] text-ink-faint">
                {openThreads[0]?.path} · ligne {openThreads[0]?.line ?? '?'}
              </p>
            </div>
          ) : null}
          {reviewActions && sessionId ? <CommitForm sessionId={sessionId} onDone={refreshSession} /> : null}
        </aside>

        <div className="flex min-h-0 min-w-0 flex-col overflow-hidden">
          {activeFile ? (
            <>
              <div className="flex min-h-9 flex-none flex-wrap items-center gap-x-2.5 gap-y-1 border-b border-line bg-panel px-3 py-1 font-mono text-[12.5px]">
                <Icon name="file" size={14} className="text-ink-faint" />
                <span className="min-w-0 truncate text-ink">{activeFile.path}</span>
                <span className="flex shrink-0 gap-1.5 text-xs tabular-nums">
                  <span className="text-ok">+{activeFile.additions}</span>
                  <span className="text-err">−{activeFile.deletions}</span>
                </span>
                <div className="ml-auto flex max-w-full flex-wrap items-center gap-2 whitespace-nowrap">
                  <div className="inline-flex rounded-sm border border-line bg-canvas p-0.5" role="group" aria-label="Mode d'affichage">
                    <button
                      type="button"
                      aria-pressed={viewMode === 'unified'}
                      onClick={() => setViewMode('unified')}
                      className={`inline-flex h-6 items-center gap-1 rounded-[2px] px-2 text-xs ${
                        viewMode === 'unified' ? 'bg-raised text-ink' : 'text-ink-muted hover:text-ink'
                      }`}
                    >
                      <Icon name="unified" size={13} />
                      Unifié
                    </button>
                    <button
                      type="button"
                      aria-pressed={viewMode === 'split'}
                      onClick={() => setViewMode('split')}
                      className={`inline-flex h-6 items-center gap-1 rounded-[2px] px-2 text-xs ${
                        viewMode === 'split' ? 'bg-raised text-ink' : 'text-ink-muted hover:text-ink'
                      }`}
                    >
                      <Icon name="split" size={13} />
                      Côte à côte
                    </button>
                  </div>
                  {effectiveRepo && effectiveNumber ? (
                    <button
                      type="button"
                      className={BUTTON}
                      disabled={markViewed.feedback.pending}
                      onClick={() => markViewed.run()}
                    >
                      <Icon name="check" size={13} />
                      {activeFile.viewed ? 'Vu' : 'Marquer comme vu'}
                    </button>
                  ) : null}
                </div>
              </div>
              <div className="min-h-0 flex-1 overflow-auto">
                {activeFile.binary ? (
                  <p className="p-4 text-xs text-ink-faint">Fichier binaire.</p>
                ) : activeFile.hunks.length === 0 ? (
                  <p className="p-4 text-xs text-ink-faint">Aucun hunk texte disponible.</p>
                ) : (() => {
                  const renderComposer = (t: InlineCommentTarget) => (
                    <InlineCommentComposer
                      repo={effectiveRepo}
                      number={effectiveNumber}
                      path={activeFile.path}
                      target={t}
                      onClose={() => setCommentLine(null)}
                      onPosted={() => {
                        setCommentLine(null)
                        if (effectiveRepo && effectiveNumber) {
                          void queryClient.invalidateQueries({ queryKey: diffKeys.detail(effectiveRepo, effectiveNumber) })
                        }
                      }}
                    />
                  )
                  return viewMode === 'unified' ? (
                    <UnifiedHunks
                      file={activeFile}
                      threads={activeThreads}
                      selectedTarget={commentLine}
                      onSelectLine={setCommentLine}
                      composer={renderComposer}
                    />
                  ) : (
                    <SplitHunks
                      file={activeFile}
                      threads={activeThreads}
                      selectedTarget={commentLine}
                      onSelectLine={setCommentLine}
                      composer={renderComposer}
                    />
                  )
                })()}
              </div>
              <footer className="flex h-[30px] flex-none items-center gap-3 border-t border-line bg-panel px-3 text-xs text-ink-muted">
                {diff.commitSha ? (
                  <span className="truncate">
                    Commit <span className="font-mono">{diff.commitSha}</span>
                    {diff.commitMessage ? ` · « ${diff.commitMessage} »` : ''}
                  </span>
                ) : null}
                <span className="ml-auto hidden items-center gap-3 sm:flex">
                  <span>
                    <kbd>n</kbd> fichier suivant
                  </span>
                  <span>
                    <kbd>c</kbd> commenter
                  </span>
                </span>
              </footer>
            </>
          ) : (
            <p className="p-4 text-xs text-ink-faint">Aucun fichier modifié.</p>
          )}
        </div>
      </div>
    </section>
  )
}
