import type { AskQuestion } from '../../api/types'
import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect } from 'react'
import { apiPost } from '../../api/http'
import { routes, useApiAction } from '../../api/actions'
import { f1Keys } from '../../api/f1queries'
import { queryKeys } from '../../api/queries'

/** The daemon relays a tool permission prompt as a one-question `pendingQuestion` (`HostedPermissionWording`), worded `Allow this <provider> action?`. */
export const PERMISSION_QUESTION = /^Allow this .+ action\?$/
/** The answers a permission prompt takes (`hosted_permission::ALLOW` / `DENY`). */
export const ALLOW = 'Allow'
export const DENY = 'Deny'
/** Shown once a question or permission reply was accepted until the next question mounts. */
export const REPLY_SENT_LABEL = 'Réponse envoyée'
/** Matches the daemon refusal `question_reply::STALE_QUESTION`. */
const STALE_QUESTION_TEXT = 'does not match the pending question'

/** True for the question of a tool permission prompt. */
export const isPermissionQuestion = (question: string): boolean => PERMISSION_QUESTION.test(question)

/** Shared reply mutation for `QuestionForm`, `PermissionPrompt` and `QuestionDetail`: sends `toolUseId`, locks double submits, resets on identity change and reloads on stale question. */
export function useSessionReply(sessionId: string, toolUseId?: string) {
  const queryClient = useQueryClient()
  const reply = useApiAction((body: Record<string, unknown>) =>
    apiPost(routes.sessionReply(sessionId), toolUseId ? { ...body, toolUseId } : body).catch((error: unknown) => {
      if (error instanceof Error && error.message.includes(STALE_QUESTION_TEXT)) {
        void queryClient.invalidateQueries({ queryKey: f1Keys.session(sessionId) })
        void queryClient.invalidateQueries({ queryKey: queryKeys.inbox })
      }
      throw error
    }),
  )
  const { reset, run: mutate } = reply
  useEffect(() => {
    reset()
  }, [sessionId, toolUseId, reset])
  const locked = reply.feedback.pending || reply.feedback.done
  const run = useCallback(
    (body: Record<string, unknown>) => {
      if (!locked) mutate(body)
    },
    [locked, mutate],
  )
  return { ...reply, run, locked }
}

/** The longest tool description (name and JSON input) a permission prompt reads; the prompt folds what is long. */
const PERMISSION_DETAIL_CHARS = 64_000

/** The prompt of a tool permission, with what the tool wants to do; null for an `AskUserQuestion`. */
export function permissionOf(questions: readonly AskQuestion[]): { question: string; detail: string } | null {
  const [only] = questions
  if (questions.length !== 1 || !only || !isPermissionQuestion(only.question)) return null
  const detail = only.options?.find((option) => option.label === ALLOW)?.description ?? ''
  return { question: only.question, detail: detail.length > PERMISSION_DETAIL_CHARS ? `${detail.slice(0, PERMISSION_DETAIL_CHARS)}…` : detail }
}
