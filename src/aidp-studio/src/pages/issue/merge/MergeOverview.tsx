import { useMemo } from 'react'
import type { FlowRun, Ticket } from '../../../api/types'
import { useTicketPr } from '../../../api/f1queries'
import { Button } from '../../../components/ui/Button'
import { routeInfo, routeOf } from '../../board/columns'
import { runIdsOf } from '../flowTimeline'
import { Markdown, RemoteImage } from '../markdown'
import { CodeChanges } from './CodeChanges'
import { buildRows, parseCriteria } from './criteria'
import { CriteriaSummary, CriteriaTable } from './CriteriaTable'
import { FinalResult } from './FinalResult'
import { criterionOfMedia, type PrMedia, splitDescription } from './prBody'
import { PrVerdict } from './PrVerdict'
import { usePrDetail, usePrFiles, useCriteriaResults } from './queries'

/** The ticket waits for the merge decision: the human step `merge_approval` is the current one. */
export function isMergePending(flow: FlowRun | undefined): boolean {
  return Boolean(flow && flow.current === 'merge_approval' && flow.steps['merge_approval']?.status === 'waiting_human')
}

function Section({ title, hint, children }: { title: string; hint?: string; children: React.ReactNode }) {
  return (
    <section className="space-y-2" aria-label={title}>
      <h2 className="flex flex-wrap items-baseline gap-x-2 text-base font-semibold text-ink">
        {title}
        {hint ? <span className="text-xs font-normal text-ink-faint">{hint}</span> : null}
      </h2>
      {children}
    </section>
  )
}

function Gallery({ media }: { media: readonly PrMedia[] }) {
  return (
    <div className="flex flex-wrap items-start gap-3">
      {media.map((item) => (
        <figure key={item.src} className="max-w-full">
          <RemoteImage alt={item.caption || item.alt} src={item.src} />
          <figcaption className="text-xs break-words text-ink-muted">{item.caption || item.alt}</figcaption>
        </figure>
      ))}
    </div>
  )
}

interface Props {
  ticket: Ticket
  flow: FlowRun | undefined
  body: string
}

/**
 * What the merge decision needs, in one screen and in this order: the verdict (gate, CI, reports), each
 * acceptance criterion with its result, tests and images, the description and the files of the PR.
 */
export function MergeOverview({ ticket, flow, body }: Props) {
  const route = routeOf(ticket)
  const visual = route === 'art' || route === 'map'
  const prStatus = useTicketPr(ticket.key, true)
  const repo = prStatus.data?.repo ?? flow?.pr?.repository ?? undefined
  const number = prStatus.data?.number ?? flow?.pr?.number
  const sha = prStatus.data?.head?.sha
  const files = usePrFiles(repo, number, sha)
  const runIds = useMemo(() => runIdsOf(flow), [flow])
  const { results, sources, pending } = useCriteriaResults(flow)
  const rows = useMemo(() => buildRows(parseCriteria(body), results), [body, results])
  const detail = usePrDetail(ticket.key, repo, number, sha)
  const description = useMemo(() => splitDescription(detail.data?.description ?? ''), [detail.data])
  const byCriterion = new Map<string, PrMedia[]>()
  const others: PrMedia[] = []
  const listed = new Set(rows.map((row) => row.id))
  for (const item of description.media) {
    const id = criterionOfMedia(item.src, ticket.githubNumber)
    if (id && listed.has(id)) byCriterion.set(id, [...(byCriterion.get(id) ?? []), item])
    else others.push(item)
  }

  let images: React.ReactNode = null
  let changes: React.ReactNode
  if (prStatus.isPending) changes = <p className="text-sm text-ink-faint">Chargement de la PR…</p>
  else if (!repo || !number || !sha) {
    changes = <p className="text-sm text-err">PR introuvable : le daemon n'a pas donné sa tête (dépôt, numéro, SHA).</p>
  } else if (files.isPending) changes = <p className="text-sm text-ink-faint">Chargement des fichiers de la PR…</p>
  else if (files.isError) changes = <p className="text-sm text-err">Fichiers de la PR illisibles : {files.error.message}</p>
  else {
    if (visual) images = <FinalResult repo={repo} sha={sha} files={files.data.files} runIds={runIds} />
    changes = <CodeChanges files={files.data.files} hasMore={files.data.hasMore} repo={repo} number={number} sha={sha} />
  }
  const head = sha ? { hint: `tête de la PR ${sha.slice(0, 7)}` } : {}

  return (
    <div className="space-y-5" data-testid="merge-overview">
      <p className="rounded-md border border-line bg-card px-3 py-2 text-sm">
        <span className="mr-3 font-medium text-ink-soft">{routeInfo(route).label}</span>
        <CriteriaSummary rows={rows} />
      </p>
      {repo && number ? (
        <Section title="Verdict">
          <Button size="sm" disabled={detail.isFetching}
            onClick={() => {
              void prStatus.refetch()
              void detail.refetch()
            }}
          >
            {detail.isFetching ? 'Lecture…' : 'Actualiser la CI'}
          </Button>
          {detail.data ? (
            <PrVerdict detail={detail.data} />
          ) : detail.isError ? (
            <p className="text-sm text-err">CI et rapports illisibles : {detail.error.message}</p>
          ) : (
            <p className="text-sm text-ink-faint">Lecture de la CI et des rapports…</p>
          )}
        </Section>
      ) : null}
      <Section
        title="Critères d'acceptation"
        hint={pending ? 'lecture des résultats…' : sources === 0 ? 'aucun résultat de stage trouvé' : `${sources} fichier${sources > 1 ? 's' : ''} de résultats`}
      >
        <CriteriaTable rows={rows} media={(id) => (byCriterion.has(id) ? <Gallery media={byCriterion.get(id) ?? []} /> : null)} />
      </Section>
      {others.length > 0 ? (
        <Section title="Autres images de la PR">
          <Gallery media={others} />
        </Section>
      ) : null}
      {description.text ? (
        <Section title="Description de la PR">
          <div className="overflow-x-auto rounded-md border border-line bg-card px-4 py-3 text-sm text-ink-muted">
            <Markdown source={description.text} />
          </div>
        </Section>
      ) : null}
      {images ? (
        <Section title="Résultat final" {...head}>
          {images}
        </Section>
      ) : null}
      <Section title="Fichiers modifiés" {...head}>
        {changes}
      </Section>
    </div>
  )
}
