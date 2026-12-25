import { cn } from 'cn'
import { useCallback, useEffect, useRef, useState, type FocusEvent, type TouchEvent } from 'react'
import type { AskQuestion } from '../../api/types'
import { FeedbackLine } from '../../components/ActionControls'
import { Button } from '../../components/ui/Button'
import { Dialog } from '../../components/ui/Dialog'
import { Icon } from '../../components/ui/Icon'
import { reducedMotion } from '../../lib/motion'
import { REPLY_SENT_LABEL, useSessionReply } from '../sessions/permission'

/** Multi-select answers are the picked labels joined with this. */
const MULTI_SEP = ', '
const CHIP_CHARS = 24
/** Brief pause so the user sees the check + halo before sliding to the next unanswered question. */
const ADVANCE_DELAY_MS = 240
const SWIPE_COLLAPSE_PX = 44
const IME_SCROLL_MS = 300
const RECOMMENDED_SUFFIX = /\s*\(Recommended\)\s*$/i

/** Separates the trailing ` (Recommended)` suffix (Hermes) for badge rendering while keeping the raw label for replies. */
export function parseOptionLabel(label: string): { text: string; recommended: boolean } {
  const recommended = RECOMMENDED_SUFFIX.test(label)
  return { text: recommended ? label.replace(RECOMMENDED_SUFFIX, '') : label, recommended }
}

/** Serializes picked option labels and free-text precision into the wire answer string. */
export function formatQuestionAnswer(picked: readonly string[], custom: string): string {
  const trimmed = custom.trim()
  const parts = trimmed ? [...picked, trimmed] : [...picked]
  return parts.join(MULTI_SEP)
}

/** The chip of a question: its header (`AskUserQuestion` gives a short one), else the start of the question. */
const chipLabel = (question: AskQuestion): string => {
  const label = question.header?.trim() || question.question
  return label.length > CHIP_CHARS ? `${label.slice(0, CHIP_CHARS)}…` : label
}

/** In a text field the arrow keys and digits type text instead of triggering form shortcuts. */
const isTyping = (target: EventTarget): boolean =>
  target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement || (target instanceof HTMLElement && target.isContentEditable)

export interface QuestionFormProps {
  sessionId: string
  toolUseId?: string | undefined
  questions: readonly AskQuestion[]
  /** Docked in a session conversation: can be collapsed to inspect the chat above. */
  collapsible?: boolean
  /** Mobile session: expanded view opens as a bottom drawer sheet with scrim and grabber. */
  sheet?: boolean
}

/**
 * Pending clarify question form (« Carnet de Bord » A1 card, B1 check+halo rows, optional C3 dock/mobile sheet).
 * Selected options are stored as `string[]` separate from the free-text field so labels containing `, ` toggle cleanly.
 */
export function QuestionForm({ sessionId, toolUseId, questions, collapsible = false, sheet = false }: QuestionFormProps) {
  const identityKey = `${sessionId}\0${toolUseId ?? ''}`
  const [identity, setIdentity] = useState(identityKey)
  const [selected, setSelected] = useState<Record<number, string[]>>({})
  const [custom, setCustom] = useState<Record<number, string>>({})
  const [index, setIndex] = useState(0)
  const [collapsed, setCollapsed] = useState(false)
  const [slideDir, setSlideDir] = useState<'next' | 'prev' | null>(null)
  const [lastPicked, setLastPicked] = useState<{ at: number; label: string; n: number } | null>(null)
  const formRef = useRef<HTMLFormElement>(null)
  const barRef = useRef<HTMLButtonElement>(null)
  const shown = useRef<HTMLFieldSetElement>(null)
  const focusAfterToggle = useRef<'bar' | 'form' | null>(null)
  const advanced = useRef(false)
  const advanceTimer = useRef<number | null>(null)
  const scrollTimer = useRef<number | null>(null)
  const touchStartY = useRef<number | null>(null)
  const reply = useSessionReply(sessionId, toolUseId)

  if (identity !== identityKey) {
    setIdentity(identityKey)
    setSelected({})
    setCustom({})
    setIndex(0)
    setCollapsed(false)
    setSlideDir(null)
    setLastPicked(null)
  }

  const clearAdvance = useCallback(() => {
    if (advanceTimer.current !== null) {
      window.clearTimeout(advanceTimer.current)
      advanceTimer.current = null
    }
  }, [])

  const clearScroll = useCallback(() => {
    if (scrollTimer.current !== null) {
      window.clearTimeout(scrollTimer.current)
      scrollTimer.current = null
    }
  }, [])

  useEffect(() => {
    clearAdvance()
    clearScroll()
    advanced.current = false
    focusAfterToggle.current = null
    return () => {
      clearAdvance()
      clearScroll()
    }
  }, [identityKey, clearAdvance, clearScroll])

  const many = questions.length > 1
  const at = Math.min(index, Math.max(0, questions.length - 1))
  const current = questions[at]

  const answerAt = (pos: number, fromSelected = selected, fromCustom = custom): string =>
    formatQuestionAnswer(fromSelected[pos] ?? [], fromCustom[pos] ?? '')
  const answeredAt = (pos: number, fromSelected = selected, fromCustom = custom): boolean =>
    answerAt(pos, fromSelected, fromCustom) !== ''

  const doneCount = questions.filter((_, pos) => answeredAt(pos)).length
  const missing = questions.length - doneCount

  const nextUnanswered = (from: number, fromSelected: Record<number, string[]>, fromCustom: Record<number, string>): number | undefined => {
    const order = questions.map((_, offset) => (from + 1 + offset) % questions.length)
    return order.find((candidate) => candidate !== from && !answeredAt(candidate, fromSelected, fromCustom))
  }

  const go = useCallback(
    (target: number) => {
      const clamped = Math.max(0, Math.min(questions.length - 1, target))
      clearAdvance()
      if (clamped === at) return
      if (document.activeElement && shown.current?.contains(document.activeElement)) advanced.current = true
      setSlideDir(clamped > at ? 'next' : 'prev')
      setIndex(clamped)
    },
    [questions.length, at, clearAdvance],
  )

  const collapse = useCallback(() => {
    clearAdvance()
    clearScroll()
    focusAfterToggle.current = 'bar'
    setSlideDir(null)
    setCollapsed(true)
  }, [clearAdvance, clearScroll])

  const expand = useCallback(() => {
    focusAfterToggle.current = 'form'
    setSlideDir(null)
    setCollapsed(false)
  }, [])

  // Keep keyboard flow intact across collapse/expand transitions instead of dropping focus to document.body.
  useEffect(() => {
    const target = focusAfterToggle.current
    if (!target) return
    focusAfterToggle.current = null
    if (collapsed && target === 'bar') barRef.current?.focus({ preventScroll: true })
    else if (!collapsed && target === 'form' && !sheet) formRef.current?.focus({ preventScroll: true })
  }, [collapsed, sheet])

  // After an automatic move the clicked option is gone: focus moves to the new question so keyboard shortcuts keep working.
  useEffect(() => {
    if (!advanced.current) return
    advanced.current = false
    shown.current?.focus({ preventScroll: true })
  }, [at])

  // Desktop collapsible dock: Escape collapses the card (unless a modal dialog or an external input holds focus).
  useEffect(() => {
    if (!collapsible || sheet || collapsed) return
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return
      if (document.querySelector('[role="dialog"]')) return
      const target = event.target
      const inside = target instanceof Node && Boolean(formRef.current?.contains(target))
      if (!inside && target instanceof EventTarget && isTyping(target)) return
      if (!inside && document.querySelectorAll('[data-clarify-dock]').length > 1) return
      if (inside && target instanceof HTMLElement && isTyping(target)) target.blur()
      event.preventDefault()
      collapse()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [collapsible, sheet, collapsed, collapse])

  if (!current) return null

  const submit = () => {
    if (missing > 0 || reply.locked) return
    clearAdvance()
    reply.run({
      answers: Object.fromEntries(questions.map((question, pos) => [question.question, { answer: answerAt(pos) }])),
    })
  }

  const toggle = (question: AskQuestion, label: string) => {
    if (reply.locked) return
    clearAdvance()
    if (question.multiSelect) {
      setSelected((prev) => {
        const list = prev[at] ?? []
        const nextList = list.includes(label) ? list.filter((item) => item !== label) : [...list, label]
        return { ...prev, [at]: nextList }
      })
      if (!(selected[at] ?? []).includes(label)) {
        setLastPicked((prev) => ({ at, label, n: (prev?.n ?? 0) + 1 }))
      }
      return
    }
    const nextSelected = { ...selected, [at]: [label] }
    const nextCustom = { ...custom, [at]: '' }
    setSelected((prev) => ({ ...prev, [at]: [label] }))
    setCustom((prev) => ({ ...prev, [at]: '' }))
    setLastPicked((prev) => ({ at, label, n: (prev?.n ?? 0) + 1 }))
    if (!many) return
    const after = nextUnanswered(at, nextSelected, nextCustom)
    if (after === undefined) return
    const move = () => {
      advanceTimer.current = null
      advanced.current = true
      setSlideDir(after > at ? 'next' : 'prev')
      setIndex(after)
    }
    if (reducedMotion()) move()
    else advanceTimer.current = window.setTimeout(move, ADVANCE_DELAY_MS)
  }

  const updateCustom = (pos: number, question: AskQuestion, value: string) => {
    clearAdvance()
    setCustom((prev) => ({ ...prev, [pos]: value }))
    if (!question.multiSelect && value.trim() !== '') {
      setSelected((prev) => (prev[pos]?.length ? { ...prev, [pos]: [] } : prev))
    }
  }

  const onInputFocus = (event: FocusEvent<HTMLInputElement>) => {
    if (!sheet) return
    const el = event.currentTarget
    clearScroll()
    scrollTimer.current = window.setTimeout(() => {
      scrollTimer.current = null
      if (el.isConnected) el.scrollIntoView?.({ block: 'nearest' })
    }, IME_SCROLL_MS)
  }

  const onSwipeStart = (event: TouchEvent) => {
    touchStartY.current = event.touches[0]?.clientY ?? null
  }

  const onSwipeEnd = (event: TouchEvent) => {
    const start = touchStartY.current
    touchStartY.current = null
    const end = event.changedTouches[0]?.clientY
    if (start !== null && end !== undefined && end - start > SWIPE_COLLAPSE_PX) collapse()
  }

  if (collapsible && collapsed) {
    const ariaSummary = many
      ? `${doneCount}/${questions.length} répondue${doneCount > 1 ? 's' : ''}`
      : doneCount > 0
        ? '1 réponse prête'
        : 'En attente'
    const visibleTitle = reply.feedback.done
      ? many
        ? `${REPLY_SENT_LABEL} · ${doneCount}/${questions.length}`
        : REPLY_SENT_LABEL
      : many
        ? `Question en attente · ${doneCount}/${questions.length}`
        : doneCount > 0
          ? 'Question · 1 réponse prête'
          : 'Question en attente'
    return (
      <Button
        ref={barRef}
        variant="bare"
        aria-expanded={false}
        aria-label={reply.feedback.done ? 'Question répondue — rouvrir' : `Question en attente (${ariaSummary}) — reprendre`}
        className="anim-clarify-bar flex min-h-[42px] w-full items-center gap-2.5 rounded-card border border-accent/45 bg-card py-1.5 pr-2.5 pl-3 text-left shadow-[var(--shadow-clarify)] transition-colors duration-150 hover:border-accent hover:bg-raised pointer-coarse:min-h-11"
        onClick={expand}
      >
        <span className="relative size-2 shrink-0 rounded-full bg-ss-waiting" aria-hidden="true">
          <span className="absolute -inset-[3px] rounded-full border-[1.5px] border-ss-waiting opacity-55" />
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate text-[12.5px] font-semibold text-ink">
            {visibleTitle}
          </span>
          <span className="block truncate text-[11px] text-ink-muted">{current.question}</span>
        </span>
        <span className="inline-flex shrink-0 items-center gap-1 rounded-sm border border-accent/40 bg-accent-soft px-2 py-1 text-xs font-medium text-accent">
          Reprendre
          <Icon name="chevronDown" size={13} className="rotate-180" />
        </span>
      </Button>
    )
  }

  const isSheet = collapsible && sheet
  const currentPicked = selected[at] ?? []
  const currentCustom = custom[at] ?? ''
  const options = current.options ?? []
  const hasOptions = options.length > 0
  const pct = questions.length > 0 ? doneCount / questions.length : 0
  const slideClass = slideDir === 'next' ? 'anim-slide-next' : slideDir === 'prev' ? 'anim-slide-prev' : ''

  const modeLabel = !hasOptions
    ? 'Réponse libre'
    : current.multiSelect
      ? currentPicked.length > 0
        ? `Plusieurs choix · ${currentPicked.length} cochée${currentPicked.length > 1 ? 's' : ''}`
        : 'Plusieurs choix'
      : 'Choix unique'

  const form = (
    <form
      ref={formRef}
      tabIndex={collapsible && !isSheet ? -1 : undefined}
      data-clarify-dock={collapsible && !isSheet ? '' : undefined}
      className={cn(
        'flex w-full max-w-full min-w-0 flex-col overflow-hidden bg-card outline-none',
        isSheet
          ? 'min-h-0 flex-1'
          : 'anim-clarify-up rounded-card border border-accent/35 shadow-[var(--shadow-clarify)]',
        collapsible && !isSheet && 'max-h-[min(390px,55dvh)]',
      )}
      onKeyDown={(event) => {
        if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
          if (missing === 0 && !reply.locked) {
            event.preventDefault()
            submit()
          }
          return
        }
        if (isTyping(event.target) || reply.locked) return
        if (event.altKey || event.ctrlKey || event.metaKey) return
        if (many && !event.shiftKey && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
          event.preventDefault()
          go(at + (event.key === 'ArrowLeft' ? -1 : 1))
          return
        }
        if (/^[1-9]$/.test(event.key)) {
          const option = options[Number(event.key) - 1]
          if (option) {
            event.preventDefault()
            toggle(current, option.label)
          }
        }
      }}
      onSubmit={(event) => {
        event.preventDefault()
        if (reply.locked) return
        if (missing > 0) {
          if (many && answeredAt(at)) {
            const after = nextUnanswered(at, selected, custom)
            if (after !== undefined) go(after)
          }
          return
        }
        submit()
      }}
    >
      {isSheet ? (
        <Button
          variant="bare"
          aria-label="Rabaisser la question"
          title="Rabaisser"
          onClick={collapse}
          onTouchStart={onSwipeStart}
          onTouchEnd={onSwipeEnd}
          className="flex h-7 min-h-7! w-full shrink-0 items-center justify-center pointer-coarse:min-h-7!"
        >
          <span className="h-[3.5px] w-9 rounded-full bg-line-strong transition-colors duration-120 hover:bg-ink-muted" aria-hidden="true" />
        </Button>
      ) : null}

      <div className="h-[2px] shrink-0 overflow-hidden bg-line" aria-hidden="true">
        <div
          className="h-full origin-left bg-accent transition-transform duration-[260ms] ease-[var(--ease-move)]"
          style={{ transform: `scaleX(${pct})` }}
        />
      </div>

      <div
        className="flex shrink-0 items-center gap-2 border-b border-line bg-panel/75 px-3 py-2"
        onTouchStart={isSheet ? onSwipeStart : undefined}
        onTouchEnd={isSheet ? onSwipeEnd : undefined}
      >
        <span
          className="grid size-[22px] shrink-0 place-items-center rounded-sm bg-accent-soft font-mono text-xs font-semibold text-accent"
          aria-hidden="true"
        >
          ?
        </span>
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
          <span className="text-xs font-semibold whitespace-nowrap text-ink tabular-nums" aria-live={many ? 'polite' : undefined}>
            {many ? `Question ${at + 1}/${questions.length}` : 'Question de l’agent'}
          </span>
          <span
            className={cn(
              'rounded-xs border px-1.5 py-px text-[11px] whitespace-nowrap',
              hasOptions && current.multiSelect
                ? 'border-code-n/45 bg-code-n/12 text-code-n'
                : 'border-line bg-card text-ink-muted',
            )}
          >
            {modeLabel}
          </span>
        </div>
        {collapsible ? (
          <Button
            variant="bare"
            aria-expanded={true}
            title="Rabaisser pour voir le chat (Échap)"
            className="inline-flex min-h-7 shrink-0 items-center gap-1 rounded-sm border border-transparent px-2 text-xs font-medium text-ink-muted transition-colors duration-120 hover:border-line hover:bg-raised hover:text-ink pointer-coarse:min-h-11"
            onClick={collapse}
          >
            <span>Rabaisser</span>
            <Icon name="chevronDown" size={14} />
          </Button>
        ) : null}
      </div>

      {many ? (
        <div
          className="flex shrink-0 gap-1.5 overflow-x-auto px-3 pt-2 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
          role="group"
          aria-label="Questions"
        >
          {questions.map((question, position) => {
            const ans = answerAt(position)
            const done = ans !== ''
            const isCurrent = position === at
            const tip = done ? `${question.question} → ${ans}` : question.question
            return (
              <Button
                variant="bare"
                key={`${position}:${question.question}`}
                title={tip}
                aria-label={`Question ${position + 1} : ${chipLabel(question)}${done ? ' (répondue)' : ''}`}
                aria-current={isCurrent ? 'step' : undefined}
                className={cn(
                  'inline-flex min-h-7 max-w-[20ch] shrink-0 items-center gap-1.5 rounded-sm border px-2 py-1 text-xs whitespace-nowrap transition-colors duration-120 pointer-coarse:min-h-10',
                  isCurrent
                    ? 'border-accent bg-accent-tint font-medium text-ink'
                    : 'border-line bg-transparent text-ink-muted hover:bg-raised hover:text-ink',
                )}
                onClick={() => go(position)}
              >
                {done ? (
                  <span className="anim-dot inline-flex shrink-0 text-ok" aria-hidden="true">
                    <Icon name="check" size={12} strokeWidth={2.4} />
                  </span>
                ) : (
                  <span
                    className={cn('shrink-0 font-mono text-[10.5px]', isCurrent ? 'text-accent' : 'text-ink-faint')}
                    aria-hidden="true"
                  >
                    {position + 1}
                  </span>
                )}
                <span className="truncate">{chipLabel(question)}</span>
              </Button>
            )
          })}
        </div>
      ) : null}

      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-3.5 pt-2.5 pb-3">
        <fieldset
          key={at}
          ref={many ? shown : undefined}
          tabIndex={many ? -1 : undefined}
          className={cn('m-0 min-w-0 border-0 p-0 outline-none', slideClass)}
        >
          <legend className="mb-2 max-w-full text-[13.5px] leading-[1.38] font-semibold break-words text-ink [overflow-wrap:anywhere]">
            {current.question}
          </legend>
          {hasOptions && current.multiSelect ? (
            <p className="-mt-1 mb-2 text-[11.5px] text-ink-muted">
              Coche une ou plusieurs réponses, puis passe à la suite ou envoie.
            </p>
          ) : null}
          {hasOptions ? (
            <div className="grid gap-1.5">
              {options.map((option, idx) => {
                const picked = currentPicked.includes(option.label)
                const justPicked = picked && lastPicked?.at === at && lastPicked.label === option.label
                const { text, recommended } = parseOptionLabel(option.label)
                const desc = option.description?.trim()
                return (
                  <Button
                    variant="bare"
                    key={`${idx}:${option.label}`}
                    aria-pressed={picked}
                    disabled={reply.locked}
                    className={cn(
                      'relative flex min-h-[42px] w-full max-w-full items-start gap-2.5 rounded-sm border px-2.5 py-2 text-left break-words whitespace-normal [overflow-wrap:anywhere] transition-[background-color,border-color,box-shadow,transform] duration-150 active:scale-[0.99] disabled:pointer-events-none disabled:opacity-50 pointer-coarse:min-h-[46px]',
                      picked
                        ? 'border-accent bg-accent-tint text-ink shadow-[var(--shadow-accent-halo)]'
                        : 'border-line bg-panel text-ink hover:border-line-strong hover:bg-raised',
                    )}
                    onClick={() => toggle(current, option.label)}
                  >
                    <span
                      key={justPicked ? `ind-${lastPicked.n}` : 'ind'}
                      aria-hidden="true"
                      className={cn(
                        'mt-0.5 grid size-[18px] shrink-0 place-items-center border-[1.5px] transition-[background-color,border-color,transform] duration-150',
                        current.multiSelect ? 'rounded-[3.5px]' : 'rounded-full',
                        picked ? 'border-accent bg-accent' : 'border-line-strong bg-canvas',
                        justPicked && 'anim-check-pop',
                      )}
                    >
                      {current.multiSelect ? (
                        <Icon
                          name="check"
                          size={12}
                          strokeWidth={2.6}
                          className={cn(
                            'text-on-accent transition-[opacity,transform] duration-150',
                            picked ? 'scale-100 opacity-100' : 'scale-60 opacity-0',
                            justPicked && 'anim-draw',
                          )}
                        />
                      ) : (
                        <span
                          className={cn(
                            'size-[7px] rounded-full bg-on-accent transition-[opacity,transform] duration-150',
                            picked ? 'scale-100 opacity-100' : 'scale-[0.3] opacity-0',
                          )}
                        />
                      )}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="flex flex-wrap items-center gap-1.5">
                        <span className={cn('text-[13px] leading-[1.35] text-ink', picked ? 'font-semibold' : 'font-medium')}>
                          {text}
                        </span>
                        {recommended ? (
                          <span className="rounded-xs border border-code-k/45 bg-code-k/12 px-1.5 text-[10.5px] font-medium whitespace-nowrap text-code-k">
                            Recommandé
                          </span>
                        ) : null}
                      </span>
                      {desc ? <span className="mt-0.5 block text-[11.5px] leading-[1.35] text-ink-muted">{desc}</span> : null}
                    </span>
                    {!isSheet && idx < 9 ? (
                      <kbd
                        aria-hidden="true"
                        className={cn(
                          'hidden self-center sm:inline-block pointer-coarse:hidden',
                          picked && 'border-accent/45 text-accent',
                        )}
                      >
                        {idx + 1}
                      </kbd>
                    ) : null}
                  </Button>
                )
              })}
            </div>
          ) : null}

          <div
            className={cn(
              'flex min-h-[34px] items-center gap-1.5 rounded-sm border bg-canvas px-2 transition-[border-color,box-shadow,background-color] duration-150 focus-within:border-accent focus-within:shadow-[0_0_0_2px_color-mix(in_srgb,var(--color-accent)_22%,transparent)] pointer-coarse:min-h-[42px]',
              hasOptions && 'mt-2',
              currentCustom.trim() ? 'border-accent/60 bg-accent-tint' : 'border-line',
            )}
          >
            <Icon name="edit" size={13} className="shrink-0 text-ink-faint" />
            <input
              type="text"
              aria-label={`Réponse : ${current.question}`}
              disabled={reply.locked}
              placeholder={hasOptions ? (current.multiSelect ? 'Ajouter une précision libre…' : 'Autre réponse libre…') : 'Écrire votre réponse…'}
              className="min-w-0 flex-1 border-0 bg-transparent py-1.5 text-[12.5px] text-ink outline-none placeholder:text-ink-faint disabled:opacity-50"
              value={currentCustom}
              onFocus={isSheet ? onInputFocus : undefined}
              onChange={(event) => updateCustom(at, current, event.target.value)}
            />
            {currentCustom && !reply.locked ? (
              <Button
                variant="bare"
                aria-label="Effacer la réponse libre"
                className="rounded-xs px-1.5 py-0.5 text-[11px] text-ink-muted hover:bg-raised hover:text-ink pointer-coarse:min-h-9"
                onClick={() => updateCustom(at, current, '')}
              >
                Effacer
              </Button>
            ) : null}
          </div>
        </fieldset>
      </div>

      <div className="flex shrink-0 flex-wrap items-center gap-2 border-t border-line bg-panel/80 px-3 py-2">
        {many ? (
          <div className="flex items-center gap-1">
            <Button
              variant="icon"
              size="sm"
              className="border border-line-strong bg-card text-ink hover:bg-raised"
              aria-label="Question précédente"
              title="Question précédente (←)"
              disabled={at === 0}
              onClick={() => go(at - 1)}
            >
              <Icon name="chevronLeft" size={14} />
            </Button>
            <Button
              variant="icon"
              size="sm"
              className="border border-line-strong bg-card text-ink hover:bg-raised"
              aria-label="Question suivante"
              title="Question suivante (→)"
              disabled={at === questions.length - 1}
              onClick={() => go(at + 1)}
            >
              <Icon name="chevronRight" size={14} />
            </Button>
          </div>
        ) : null}
        <span className={cn('ml-auto text-xs whitespace-nowrap', missing === 0 ? 'font-medium text-ok' : 'text-ink-muted')}>
          {missing === 0 ? 'Prêt à envoyer' : many ? `${missing} sans réponse` : 'Choisis une réponse'}
        </span>
        <Button
          type="submit"
          size="sm"
          variant={missing === 0 ? 'primary' : 'secondary'}
          disabled={missing > 0 || reply.locked}
          title={missing === 0 ? 'Envoyer (Ctrl+Entrée)' : undefined}
          className="min-h-7 pointer-coarse:min-h-11"
        >
          <Icon name="check" size={13} />
          Répondre
        </Button>
      </div>

      {reply.feedback.done ? (
        <div
          className="anim-fade flex shrink-0 items-center gap-1.5 border-t border-ok/35 bg-accent-soft/60 px-3 py-2 text-xs font-medium text-ok"
          role="status"
        >
          <Icon name="check" size={14} className="anim-draw shrink-0" />
          <span>{REPLY_SENT_LABEL}</span>
        </div>
      ) : reply.feedback.error || reply.feedback.pending || reply.feedback.soon ? (
        <div className="shrink-0 border-t border-line px-3 py-1.5">
          <FeedbackLine feedback={reply.feedback} />
        </div>
      ) : null}
    </form>
  )

  if (isSheet) {
    return (
      <Dialog
        label={many ? `Question ${at + 1}/${questions.length}` : 'Question de l’agent'}
        onClose={collapse}
        placement="bottom"
        className="flex max-h-[82dvh] w-full flex-col overflow-hidden rounded-t-[14px] border-t border-accent/35 bg-card pb-[env(safe-area-inset-bottom)] shadow-[var(--shadow-sheet)]"
      >
        {form}
      </Dialog>
    )
  }

  return form
}
