import { Button } from '../../components/ui/Button'
import { Fragment, useState, type ReactNode } from 'react'
import { useCopy } from '../../lib/clipboard'
import { Icon, type IconName } from '../../components/ui/Icon'
import { PRESS } from '../../components/ui/classes'
import { sentElapsed } from '../../lib/motion'
import { renderInline } from '../issue/markdown'

/** What a card shows: its tile takes the family's colour (the code highlighting colours, so no new token). */
export type CardFamily = 'file' | 'media' | 'web' | 'code' | 'unity' | 'error'

export const CARD_TILE: Record<CardFamily, string> = {
  file: 'bg-raised text-ink-soft',
  media: 'bg-code-n/15 text-code-n',
  web: 'bg-code-s/15 text-code-s',
  code: 'bg-code-k/15 text-code-k',
  unity: 'bg-accent-soft text-accent',
  error: 'bg-err/15 text-err',
}

const ACTION_BASE =
  `inline-flex min-h-9 items-center justify-center gap-1 rounded-sm border px-3 text-[13px] leading-4 whitespace-nowrap ${PRESS} disabled:cursor-default disabled:opacity-40 @md/card:min-h-7 @md/card:px-2 @md/card:text-xs pointer-coarse:min-h-11!`

/** A text action of a card: the actions share the width under the title in a narrow card, and sit on the title line in a wide one. */
export const CARD_ACTION = `${ACTION_BASE} border-line-strong text-ink-soft hover:bg-raised hover:text-ink aria-pressed:border-accent/45 aria-pressed:bg-accent-soft aria-pressed:font-medium aria-pressed:text-accent`
/** The main action of a card (« Afficher ici », « Aperçu »…). */
export const CARD_ACTION_PRIMARY = `${ACTION_BASE} border-accent/45 bg-accent-soft font-medium text-accent hover:bg-accent/20`
/** An icon action (copy, download): always on the title line, on the right. */
export const CARD_TOOL =
  `inline-flex size-8 shrink-0 items-center justify-center rounded-sm text-ink-muted ${PRESS} hover:bg-raised hover:text-ink pointer-coarse:size-11`
/** What a card shows once opened, under its title line. */
export const CARD_BODY = 'border-t border-line'

/** A path breaks after its separators (`src/pages/<wbr>x.ts`), not in the middle of the file name. */
function breakable(text: string): ReactNode {
  const parts = text.split(/(?<=[\\/])/)
  return parts.length < 2 ? text : parts.map((part, index) => (
    <Fragment key={index}>
      {index > 0 ? <wbr /> : null}
      {part}
    </Fragment>
  ))
}

/**
 * The card of a session chat: a tinted tile says what it is, the title reads whole (two lines at most) above a meta line, then
 * the actions. The layout follows the card's own width (container query), so a narrow side panel gets the phone layout too.
 */
export function ChatCard({
  family,
  icon,
  title,
  hint,
  meta,
  actions,
  actionsLabel,
  tools,
  label,
  children,
}: {
  family: CardFamily
  icon: IconName
  title: ReactNode
  /** The full name in a tooltip (a path) when the title is cut. */
  hint?: string | undefined
  meta?: ReactNode
  actions?: ReactNode
  /** Names the actions as a group (a set of toggles). */
  actionsLabel?: string | undefined
  tools?: ReactNode
  /** Makes the card a named region. */
  label?: string | undefined
  children?: ReactNode
}) {
  return (
    <section aria-label={label} className="@container/card min-w-0 overflow-hidden rounded-card border border-line bg-card text-ink">
      <div className="flex flex-wrap items-center gap-x-2.5 gap-y-2 px-2.5 py-2">
        <span aria-hidden="true" className={`grid size-7 shrink-0 place-items-center rounded-sm ${CARD_TILE[family]}`}>
          <Icon name={icon} size={15} />
        </span>
        <div className="min-w-0 flex-1">
          <p className="m-0 line-clamp-2 text-[13.5px] leading-[18px] font-medium break-words text-ink [overflow-wrap:anywhere]" title={hint}>
            {typeof title === 'string' ? breakable(title) : title}
          </p>
          {meta ? <p className="m-0 truncate text-xs leading-4 text-ink-faint">{meta}</p> : null}
        </div>
        {actions ? (
          <div role={actionsLabel ? 'group' : undefined} aria-label={actionsLabel} className="order-last flex w-full gap-1.5 *:flex-1 @md/card:order-none @md/card:w-auto @md/card:*:flex-none">
            {actions}
          </div>
        ) : null}
        {tools ? <div className="flex shrink-0 items-center gap-0.5">{tools}</div> : null}
      </div>
      {children}
    </section>
  )
}

/** The folder part of a path, without its trailing separator (empty for a bare name). */
export function folderOf(path: string): string {
  const isSeparator = (char: string | undefined) => char === '/' || char === '\\'
  let end = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
  if (end < 0) return ''
  while (end > 0 && isSeparator(path[end - 1])) end--
  return path.slice(0, end)
}

/** A turn or the session that failed: a red card with the message and a copy button, where it used to be a faint centred line. */
export function ChatErrorLine({ text }: { text: string }) {
  const { copied, copy } = useCopy()
  const message = text.replace(/^Erreur : /, '')
  return (
    <li aria-label="Erreur" className="flex min-w-0 items-start gap-2.5 rounded-card border border-err/45 bg-err/8 px-2.5 py-2">
      <span aria-hidden="true" className={`grid size-7 shrink-0 place-items-center rounded-sm ${CARD_TILE.error}`}>
        <Icon name="alert" size={15} />
      </span>
      <div className="min-w-0 flex-1 py-0.5">
        <p className="m-0 text-[13.5px] leading-[18px] font-medium text-err">Erreur</p>
        <p className="m-0 text-[13px] leading-5 break-words whitespace-pre-wrap text-ink [overflow-wrap:anywhere]">{message}</p>
      </div>
      <Button variant="icon" className="size-8" aria-label={copied ? 'Erreur copiée' : "Copier l'erreur"} title="Copier l'erreur" onClick={() => copy(message)}>
        <Icon name={copied ? 'check' : 'copy'} size={16} className={copied ? 'anim-draw' : ''} />
      </Button>
    </li>
  )
}

/** The user's message: a compact bubble on the right; it rises from the composer when it was just sent. */
export function UserBubble({ text }: { text: string }) {
  const [elapsed] = useState(sentElapsed)
  return <li style={elapsed === null ? undefined : { animationDelay: `${-elapsed}ms` }} className={`${elapsed === null ? '' : 'anim-send'} ml-auto max-w-[80%] max-h-96 overflow-auto rounded-md border border-line bg-raised px-3 py-2 leading-[22px] break-words whitespace-pre-wrap text-ink`}>{renderInline(text)}</li>
}
