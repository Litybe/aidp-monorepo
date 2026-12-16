import { createContext, Fragment, type ReactNode, useContext, useMemo, useState } from 'react'
import { Icon } from '../../components/ui/Icon'
import { SBTN_ICON } from '../../components/ui/classes'

/** Artefacts above this size are shown as plain text: a light renderer is for notes, not megabytes. */
export const MARKDOWN_MAX_CHARS = 200_000

const INLINE = /(!\[[^\]]*\]\([^\s)]+\)|`[^`]+`|\*\*[^*]+\*\*|\*[^*\s][^*]*\*|\[[^\]]+\]\(https?:\/\/[^\s)]+\)|https?:\/\/[^\s<>`]+)/g

/** A local file path (drive letter `X:/` `X:\`, or absolute `/…`): chat images from the daemon already show a thumbnail. */
export function isLocalPath(source: string): boolean {
  return /^([a-zA-Z]:[/\\]|\/(?!\/)|\\)/.test(source.trim())
}

/** Inline code, bold, italic and http(s) links (markdown or bare). Nothing is injected as HTML. */
export function renderInline(text: string): ReactNode[] {
  return text.split(INLINE).map((part, index) => {
    const image = /^!\[([^\]]*)\]\(([^\s)]+)\)$/.exec(part)
    if (image && isLocalPath(image[2] ?? '')) return <Fragment key={index} />
    if (part.startsWith('`') && part.endsWith('`') && part.length > 2) {
      return (
        <code key={index} className="rounded-xs bg-raised px-1 font-mono text-[0.8125rem]">
          {part.slice(1, -1)}
        </code>
      )
    }
    if (part.startsWith('**') && part.endsWith('**') && part.length > 4) return <strong key={index}>{part.slice(2, -2)}</strong>
    if (part.startsWith('*') && part.endsWith('*') && part.length > 2) return <em key={index}>{part.slice(1, -1)}</em>
    const link = /^\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)$/.exec(part)
    if (link) {
      return (
        <a key={index} href={link[2]} target="_blank" rel="noreferrer noopener" className="text-accent underline">
          {link[1]}
        </a>
      )
    }
    if (/^https?:\/\//.test(part)) {
      let url = part
      const unmatched = (close: string, open: string) => url.endsWith(close) && url.split(close).length > url.split(open).length
      while (/[.,;:!?]$/.test(url) || unmatched(')', '(') || unmatched(']', '[')) url = url.slice(0, -1)
      return (
        <Fragment key={index}>
          <a href={url} target="_blank" rel="noreferrer noopener" className="text-accent underline">
            {url}
          </a>
          {part.slice(url.length)}
        </Fragment>
      )
    }
    return <Fragment key={index}>{part}</Fragment>
  })
}

type Block =
  | { type: 'heading'; level: number; text: string }
  | { type: 'code'; text: string; lang?: string }
  | { type: 'list'; ordered: boolean; items: string[] }
  | { type: 'quote'; text: string }
  | { type: 'paragraph'; text: string }

const BULLET = /^\s*[-*+]\s+(.*)$/
const NUMBERED = /^\s*\d+[.)]\s+(.*)$/

/** Splits Markdown into blocks: headings, fenced code, lists, quotes, paragraphs (tables stay text). */
export function parseMarkdown(source: string): Block[] {
  const blocks: Block[] = []
  const lines = source.replace(/\r\n?/g, '\n').split('\n')
  let index = 0
  while (index < lines.length) {
    const line = lines[index] ?? ''
    if (line.trim() === '') {
      index += 1
      continue
    }
    if (line.trimStart().startsWith('```')) {
      const lang = line.trimStart().slice(3).trim().split(/\s+/)[0]?.toLowerCase() ?? ''
      const body: string[] = []
      index += 1
      while (index < lines.length && !(lines[index] ?? '').trimStart().startsWith('```')) {
        body.push(lines[index] ?? '')
        index += 1
      }
      index += 1
      blocks.push({ type: 'code', text: body.join('\n'), ...(lang ? { lang } : {}) })
      continue
    }
    const heading = /^(#{1,6})\s+(.*)$/.exec(line)
    if (heading) {
      blocks.push({ type: 'heading', level: (heading[1] ?? '#').length, text: heading[2] ?? '' })
      index += 1
      continue
    }
    const listPattern = BULLET.test(line) ? BULLET : NUMBERED.test(line) ? NUMBERED : null
    if (listPattern) {
      const items: string[] = []
      while (index < lines.length && listPattern.test(lines[index] ?? '')) {
        items.push(listPattern.exec(lines[index] ?? '')?.[1] ?? '')
        index += 1
      }
      blocks.push({ type: 'list', ordered: listPattern === NUMBERED, items })
      continue
    }
    if (line.startsWith('>')) {
      const body: string[] = []
      while (index < lines.length && (lines[index] ?? '').startsWith('>')) {
        body.push((lines[index] ?? '').replace(/^>\s?/, ''))
        index += 1
      }
      blocks.push({ type: 'quote', text: body.join(' ') })
      continue
    }
    const body: string[] = []
    while (index < lines.length) {
      const next = lines[index] ?? ''
      if (next.trim() === '' || next.trimStart().startsWith('```') || /^#{1,6}\s/.test(next) || BULLET.test(next) || NUMBERED.test(next)) break
      body.push(next)
      index += 1
    }
    blocks.push({ type: 'paragraph', text: body.join(' ') })
  }
  return blocks
}

/** Languages of a fenced block that a shell can run. */
const SHELL_LANGS = new Set(['bash', 'sh', 'zsh', 'shell', 'powershell', 'ps1', 'cmd'])
export const isShellLang = (lang: string | undefined): boolean => lang !== undefined && SHELL_LANGS.has(lang.toLowerCase())

/** Set by a session page that can run a command in its terminal: shell blocks then get an « Exécuter » button. */
export const RunCommandContext = createContext<((command: string) => void) | null>(null)

const HEADING = ['text-lg', 'text-base', 'text-sm', 'text-sm', 'text-xs', 'text-xs']

/** A fenced block of a chat answer: the code on the surface tone, a copy button shown on hover or focus (always on touch screens). */
function ChatCode({ text, lang }: { text: string; lang?: string | undefined }) {
  const [copied, setCopied] = useState(false)
  const run = useContext(RunCommandContext)
  const runnable = run !== null && isShellLang(lang)
  return (
    <div className="group relative rounded-sm border border-line bg-card">
      <button
        type="button"
        aria-label={copied ? 'Code copié' : 'Copier le code'}
        title="Copier le code"
        className={`${SBTN_ICON} absolute top-1 right-1 size-6 opacity-0 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:size-11 pointer-coarse:opacity-100`}
        onClick={() => void navigator.clipboard?.writeText(text).then(() => setCopied(true))}
      >
        <Icon name={copied ? 'check' : 'copy'} size={14} />
      </button>
      {runnable ? (
        <button
          type="button"
          aria-label="Exécuter dans le terminal"
          title="Exécuter dans le terminal de la session"
          className={`${SBTN_ICON} absolute top-1 right-8 size-6 opacity-0 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:size-11 pointer-coarse:opacity-100 pointer-coarse:right-12`}
          onClick={() => run(text)}
        >
          <Icon name="play" size={14} />
        </button>
      ) : null}
      <pre className="overflow-auto px-3 py-2 pr-16 font-mono text-[0.8125rem] leading-5 text-ink">{text}</pre>
    </div>
  )
}

/** Markdown blocks. `chat`: the denser look of a conversation answer (14/22 text, 14 px headings, tight lists, code with a copy button). */
export function Markdown({ source, chat = false }: { source: string; chat?: boolean }) {
  const tooLarge = source.length > MARKDOWN_MAX_CHARS
  const blocks = useMemo(() => (tooLarge ? [] : parseMarkdown(source)), [source, tooLarge])
  if (source.length > MARKDOWN_MAX_CHARS) {
    return <pre className="overflow-auto whitespace-pre-wrap text-xs text-ink-soft">{source.slice(0, MARKDOWN_MAX_CHARS)}</pre>
  }
  return (
    <div className={chat ? 'flex flex-col gap-3 text-sm leading-[22px] text-ink' : 'space-y-2 text-sm text-ink-soft'}>
      {blocks.map((block, index) => {
        switch (block.type) {
          case 'heading':
            return (
              <p key={index} role="heading" aria-level={block.level} className={`${chat ? 'text-sm' : HEADING[block.level - 1]} ${chat ? 'mt-1' : 'mt-3'} font-semibold text-ink`}>
                {renderInline(block.text)}
              </p>
            )
          case 'code':
            return chat ? (
              <ChatCode key={index} text={block.text} lang={block.lang} />
            ) : (
              <pre key={index} className="overflow-auto rounded border border-line bg-raised p-2 font-mono text-xs text-ink">
                {block.text}
              </pre>
            )
          case 'list': {
            const Tag = block.ordered ? 'ol' : 'ul'
            return (
              <Tag key={index} className={`${block.ordered ? 'list-decimal' : 'list-disc'} pl-5 marker:text-ink-faint ${chat ? 'flex flex-col gap-1 pl-[18px]' : 'space-y-0.5'}`}>
                {block.items.map((item, itemIndex) => {
                  const task = /^\[([ xX])\]\s+(.*)$/.exec(item)
                  if (!task) return <li key={itemIndex}>{renderInline(item)}</li>
                  const done = task[1] !== ' '
                  return (
                    <li key={itemIndex} className="-ml-5 flex list-none items-baseline gap-2">
                      <input type="checkbox" disabled checked={done} readOnly aria-label={done ? 'Fait' : 'À faire'} className="translate-y-0.5" />
                      <span className={done ? 'text-ink-faint line-through' : ''}>{renderInline(task[2] ?? '')}</span>
                    </li>
                  )
                })}
              </Tag>
            )
          }
          case 'quote':
            return (
              <blockquote key={index} className="border-l-2 border-accent/60 pl-3 text-ink-muted italic">
                {renderInline(block.text)}
              </blockquote>
            )
          default:
            return <p key={index}>{renderInline(block.text)}</p>
        }
      })}
    </div>
  )
}
