import { useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { useMemo, useState } from 'react'
import { apiPost, routes } from '../../api/actions'
import { queryKeys, useProjects } from '../../api/queries'
import type { FlowRun, Project, Ticket, TicketPr } from '../../api/types'
import { Modal } from '../../components/run/Modal'
import { BUTTON, BUTTON_DANGER, INPUT } from '../../components/ui/classes'
import { openSessionInWorkspace } from '../sessions/sessionMeta'
import { buildRows, parseCriteria } from './merge/criteria'
import { useCriteriaResults } from './merge/queries'

interface RejectReply {
  commentError?: string | null
}

interface Launched {
  id: string
  status: string
}

export interface RejectMergePr {
  repo: string
  number: number
  branch: string
}

export function resolveRejectPr(flow: FlowRun, ticketPr: TicketPr | undefined): RejectMergePr | null {
  const repo = ticketPr?.repo ?? flow.pr?.repository ?? ''
  const number = ticketPr?.number ?? flow.pr?.number
  const branch = ticketPr?.head?.ref ?? ''
  if (!repo || !number) return null
  return { repo, number, branch }
}

function formatFindings(raw: unknown): string {
  if (typeof raw === 'string') return raw.trim()
  if (Array.isArray(raw)) {
    return raw
      .map((item) => (typeof item === 'string' ? item : JSON.stringify(item)))
      .join('\n- ')
  }
  if (raw && typeof raw === 'object') return JSON.stringify(raw, null, 2)
  return ''
}

export function buildRejectMergePrompt({
  ticketKey,
  ticketSummary,
  pr,
  reason,
  failedCriteria,
  findings,
}: {
  ticketKey: string
  ticketSummary?: string | undefined
  pr: RejectMergePr
  reason: string
  failedCriteria: readonly string[]
  findings?: unknown
}): string {
  const lines = [
    `Correction suite au rejet de l'approbation de merge.`,
    `- Ticket : ${ticketKey}${ticketSummary ? ` — ${ticketSummary}` : ''}`,
    `- PR : ${pr.repo}#${pr.number}`,
    `- Branche : ${pr.branch}`,
    '',
    'Motif du rejet :',
    reason.trim(),
  ]
  if (failedCriteria.length > 0) {
    lines.push('', 'Critères non validés :', ...failedCriteria.map((entry) => `- ${entry}`))
  }
  const formattedFindings = formatFindings(findings)
  if (formattedFindings) {
    lines.push('', 'Constats de la revue de merge :', formattedFindings)
  }
  lines.push(
    '',
    'Consignes :',
    '- Corrige ce qui ne va pas sur la branche de la PR.',
    '- Lance les tests possibles sans Unity.',
    '- Committe et pousse sur la branche de la PR.',
    '- Ne merge pas et ne crée pas de nouvelle PR.',
  )
  return lines.join('\n')
}

function matchProject(projects: readonly Project[], repo: string, flowRepo?: string): Project | undefined {
  const tail = repo.split('/').pop()?.toLowerCase()
  return (
    projects.find((entry) => flowRepo && entry.name.toLowerCase() === flowRepo.toLowerCase()) ??
    projects.find((entry) => tail && entry.name.toLowerCase() === tail) ??
    (projects.length === 1 ? projects[0] : undefined)
  )
}

interface Props {
  flow: FlowRun
  step: string
  ticket?: Ticket | undefined
  body?: string | undefined
  pr: RejectMergePr
  onClose: () => void
}

export function RejectMergeModal({ flow, step, ticket, body, pr, onClose }: Props) {
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const projects = useProjects()
  const criteriaResults = useCriteriaResults(flow)
  const [reason, setReason] = useState('')
  const [pending, setPending] = useState(false)
  const [rejected, setRejected] = useState(false)
  const [commentError, setCommentError] = useState<string | null>(null)
  const [sessionError, setSessionError] = useState<string | null>(null)
  const [rejectError, setRejectError] = useState<string | null>(null)

  const nonPassCriteria = useMemo(() => {
    const rows = buildRows(parseCriteria(body ?? ''), criteriaResults.results)
    return rows
      .filter((row) => row.status !== 'pass')
      .map((row) => `${row.id} (${row.status})${row.label ? ` : ${row.label}` : ''}${row.proof ? ` — ${row.proof}` : ''}`)
  }, [body, criteriaResults.results])

  const findings = useMemo(() => {
    const item = [...(flow.inbox ?? [])].reverse().find((entry) => entry.step === step)
    return item?.context?.findings
  }, [flow.inbox, step])

  const startSession = async (trimmedReason: string) => {
    setSessionError(null)
    if (!pr.branch) {
      setSessionError('Branche de la PR introuvable.')
      return
    }
    const project = matchProject(projects.data ?? [], pr.repo, flow.repo)
    if (!project) {
      setSessionError(`Projet local introuvable pour ${pr.repo}.`)
      return
    }
    const worktree = await apiPost<{ path: string; branch: string }>(routes.worktreeCreate, {
      path: project.path,
      branch: pr.branch,
    })
    const prompt = buildRejectMergePrompt({
      ticketKey: ticket?.key ?? flow.key,
      ticketSummary: ticket?.summary,
      pr,
      reason: trimmedReason,
      failedCriteria: nonPassCriteria,
      findings,
    })
    const launched = await apiPost<Launched>('/sessions', {
      projectId: project.id,
      prompt,
      origin: { kind: 'studio-chat' },
      autoClose: false,
      workspace: { kind: 'path', path: worktree.path },
    })
    void queryClient.invalidateQueries({ queryKey: queryKeys.sessions })
    openSessionInWorkspace(launched.id)
    onClose()
    void navigate({ to: '/sessions/$id', params: { id: launched.id } })
  }

  const submit = async () => {
    const trimmed = reason.trim()
    if (pending || !trimmed) return
    setPending(true)
    setRejectError(null)
    try {
      if (!rejected) {
        const reply = await apiPost<RejectReply>(routes.step(flow.key, step, 'reject'), {
          report: trimmed,
        })
        setRejected(true)
        if (reply?.commentError) setCommentError(reply.commentError)
      }
      try {
        await startSession(trimmed)
      } catch (error) {
        setSessionError(error instanceof Error ? error.message : 'Échec de création de la session.')
      }
    } catch (error) {
      setRejectError(error instanceof Error ? error.message : 'Échec du rejet.')
    } finally {
      setPending(false)
    }
  }

  return (
    <Modal title="Rejeter le merge" onClose={() => { if (!pending) onClose() }}>
      <form
        className="space-y-3"
        onSubmit={(event) => {
          event.preventDefault()
          void submit()
        }}
      >
        <label className="block space-y-1 text-xs text-ink-muted">
          <span>Ce qui ne va pas</span>
          <textarea
            required
            rows={4}
            value={reason}
            disabled={pending || rejected}
            onChange={(event) => setReason(event.target.value)}
            placeholder="Décris ce qui doit être corrigé sur la PR…"
            className={`${INPUT} w-full`}
          />
        </label>
        {rejectError ? <p className="text-xs text-err" role="alert">{rejectError}</p> : null}
        {commentError ? <p className="text-xs text-accent" role="alert">Commentaire PR non publié : {commentError}</p> : null}
        {sessionError ? (
          <p className="text-xs text-err" role="alert">
            Rejet enregistré, mais session non ouverte : {sessionError}
          </p>
        ) : null}
        <div className="flex flex-wrap items-center justify-end gap-2">
          <button type="button" className={BUTTON} disabled={pending} onClick={onClose}>
            {rejected ? 'Fermer' : 'Annuler'}
          </button>
          <button
            type="submit"
            className={BUTTON_DANGER}
            disabled={pending || reason.trim() === ''}
          >
            {pending ? 'Envoi…' : rejected ? 'Réessayer la session' : 'Rejeter et corriger'}
          </button>
        </div>
      </form>
    </Modal>
  )
}
