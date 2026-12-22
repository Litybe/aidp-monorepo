import { memo, useEffect, useState } from 'react'
import type { ActionFeedback } from '../api/actions'
import { BUTTON, BUTTON_DANGER, BUTTON_SOFT, SBTN_DANGER } from './ui/classes'
import { Icon, type IconName } from './ui/Icon'

/** Phone: at least 40 px tall, whatever the tone. */
const TOUCH = 'max-sm:min-h-10'

const TONES = {
  neutral: `${BUTTON} ${TOUCH}`,
  primary: `${BUTTON_SOFT} ${TOUCH}`,
  danger: `${BUTTON_DANGER} ${TOUCH}`,
  quiet: SBTN_DANGER,
} as const

export type Tone = keyof typeof TONES

interface ActionButtonProps {
  label: string
  onRun: () => void
  /** A destructive action asks "Oui, confirmer" before it runs. */
  confirm?: string
  disabled?: boolean
  tone?: Tone
  icon?: IconName
  /** A square icon button (label as its accessible name); the confirmation wraps to its own row. */
  iconOnly?: boolean
  /** With `iconOnly`: a 28 px button for a dense desktop header instead of the 44 px touch target. */
  dense?: boolean
}

/** A daemon action button; with `confirm`, the click first shows the question inline. */
export const ActionButton = memo(function ActionButton({ label, onRun, confirm, disabled = false, tone = 'neutral', icon, iconOnly = false, dense = false }: ActionButtonProps) {
  const [asking, setAsking] = useState(false)
  if (asking && confirm) {
    return (
      <span className={`${iconOnly ? 'order-last basis-full ' : ''}inline-flex flex-wrap items-center gap-1.5 rounded-sm border border-line-strong bg-raised px-2 py-1 text-xs text-ink`} role="alert">
        {confirm}
        <button
          type="button"
          className={TONES.danger}
          onClick={() => {
            setAsking(false)
            onRun()
          }}
        >
          Oui, confirmer
        </button>
        <button type="button" className={TONES.neutral} onClick={() => setAsking(false)}>
          Non
        </button>
      </span>
    )
  }
  return (
    <button
      type="button"
      className={iconOnly ? `${TONES[tone]} ${dense ? 'w-7 shrink-0 px-0 pointer-coarse:w-11' : 'size-11 shrink-0 px-0'}` : TONES[tone]}
      disabled={disabled}
      aria-label={iconOnly ? label : undefined}
      title={iconOnly ? label : undefined}
      onClick={() => (confirm ? setAsking(true) : onRun())}
    >
      {icon ? <Icon name={icon} size={iconOnly && !dense ? 20 : iconOnly ? 16 : 12} /> : null}
      {iconOnly ? null : label}
    </button>
  )
})

/** The route does not exist in the daemon yet (C11): a quiet note, never an error. */
export function Soon({ what }: { what?: string }) {
  return (
    <span className="text-xs text-ink-faint" data-testid="soon">
      {what ? `${what} : ` : ''}bientôt disponible
    </span>
  )
}

/** How long the success line stays on screen. */
export const SUCCESS_VISIBLE_MS = 4000

/** `keep`: no timer, the line stays on screen (e.g. while the form stays locked). */
function SuccessLine({ label, keep }: { label: string; keep: boolean }) {
  const [visible, setVisible] = useState(true)
  useEffect(() => {
    if (keep) return
    const timer = setTimeout(() => setVisible(false), SUCCESS_VISIBLE_MS)
    return () => clearTimeout(timer)
  }, [keep])
  return visible ? (
    <p className="text-xs text-ok" role="status">
      {label}
    </p>
  ) : null
}

/** French wording of the daemon refusals of a step retry or skip, by machine code. */
const REFUSAL_MESSAGES: Record<string, string> = {
  step_not_current: "Cette étape n'est plus l'étape courante du flow.",
  step_not_actionable: "Cette étape ne peut être ni relancée ni passée dans son état actuel.",
  human_gate_skip_refused: "Une validation humaine avant un merge ne peut pas être passée : approuvez-la ou rejetez-la.",
}

/**
 * What happened to the last action: « en cours… » while pending, the error (message and code)
 * until the next try, and, when `doneLabel` is given, a success line for a few seconds.
 * `keepDone` (default false) keeps that success line on screen instead of starting the timer.
 */
export function FeedbackLine({ feedback, doneLabel, keepDone = false }: { feedback: ActionFeedback; doneLabel?: string; keepDone?: boolean }) {
  if (feedback.soon) return <Soon />
  if (feedback.error) {
    return (
      <p className="text-xs text-err" role="alert">
        {(feedback.code && REFUSAL_MESSAGES[feedback.code]) || feedback.error}
        {feedback.code ? <span className="ml-1 font-mono text-err">({feedback.code})</span> : null}
      </p>
    )
  }
  if (feedback.pending) {
    return (
      <p className="flex items-center gap-1 text-xs text-ink-faint" role="status" aria-busy="true">
        <Icon name="refresh" size={12} />
        en cours…
      </p>
    )
  }
  return feedback.done && doneLabel ? <SuccessLine label={doneLabel} keep={keepDone} /> : null
}
