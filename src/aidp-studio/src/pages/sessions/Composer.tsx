import { Button } from '../../components/ui/Button'
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { useWorkspaceFiles } from '../../api/f1queries'
import type { SlashCommandItem } from '../../api/types'
import { DictationButton } from '../../components/DictationButton'
import { Icon } from '../../components/ui/Icon'
import { Popover, PopoverItem } from '../../components/ui/Popover'
import { appendText } from '../../components/useDictation'
import { DROP_EVENT, quotePath } from '../../desk/native'
import { showToast } from '../../lib/toast'
import { clearComposerDraft, readComposerDraft } from '../unity/unityConsole'
import { isImageFile, normalizeUrl, readDataUrl, refusalOf, type ComposerMessage } from './composerFiles'
import { nextFileId, useComposerDraft } from './composerDrafts'
import { CHAT_INSERT_EVENT } from './localView'
import { insertMention, mentionTokenAt } from './mentionFiles'
import { filterSlashCommands, insertSlashCommand, slashTokenAt } from './slashCommands'
import { animate, markSent } from '../../lib/motion'

/** A mouse and keyboard: Enter sends. On a touch screen it adds a line and the button sends. */
const sendsOnEnter = (): boolean => window.matchMedia?.('(pointer: fine)')?.matches === true

interface ComposerProps {
  /** Lets a button outside the bar submit it. */
  formId?: string
  /** Key of the stored draft that prefills the message (a session id, or `new`). */
  draftKey: string
  label: string
  placeholder: string
  /** Locks the whole bar. */
  disabled?: boolean
  /** Locks sending only: the message can still be written. */
  sendDisabled?: boolean
  /** A higher field with its buttons under it (new conversation). */
  tall?: boolean
  /** What `/` completes. */
  commands: readonly SlashCommandItem[] | undefined
  /** What `@` lists: `/sessions/<id>` or `/projects/<id>`; null for nothing. */
  filesOwner: string | null
  busy?: boolean
  onStop?: () => void
  /** Sends the message; a rejection puts it back in the field. */
  onSend: (message: ComposerMessage) => Promise<unknown>
  /** Left of dictation (the model picker of a session). */
  controls?: ReactNode
  footer?: ReactNode
}

/** The attach menu: an image, a file, or a link typed in place. */
function AttachMenu({ onImage, onFile, onLink, close }: { onImage: () => void; onFile: () => void; onLink: (url: string) => void; close: () => void }) {
  const [linkMode, setLinkMode] = useState(false)
  const [draft, setDraft] = useState('')
  const addLink = () => {
    const url = normalizeUrl(draft)
    if (!url) {
      showToast('Lien invalide : une adresse http(s) est attendue')
      return
    }
    onLink(url)
    close()
  }
  if (!linkMode)
    return (
      <>
        <PopoverItem role="menuitem" icon="image" label="Image" onClick={() => { onImage(); close() }} />
        <PopoverItem role="menuitem" icon="file" label="Fichier" onClick={() => { onFile(); close() }} />
        <PopoverItem role="menuitem" icon="external" label="Lien externe" onClick={() => setLinkMode(true)} />
      </>
    )
  return (
    <div className="flex items-center gap-1 p-1">
      <input
        autoFocus
        type="url"
        aria-label="Adresse du lien"
        placeholder="https://…"
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={(event) => {
          if (event.key !== 'Enter') return
          event.preventDefault()
          addLink()
        }}
        className="h-8 min-w-0 flex-1 rounded-sm border border-line bg-canvas px-2 text-xs text-ink outline-none focus:border-accent"
      />
      <Button variant="primary" size="sm" className="h-8" onClick={addLink}>
        Ajouter
      </Button>
    </div>
  )
}

/**
 * The message bar: a textarea growing up to about eight lines, the agent, dictation and send under it. Enter sends and Shift+Enter
 * adds a line with a mouse; on a touch screen only the button sends. While the agent works and the field is empty, the send button is Stop.
 */
export function Composer({ formId, draftKey, label, placeholder, disabled = false, sendDisabled = false, tall = false, commands, filesOwner, busy = false, onStop, onSend, controls, footer }: ComposerProps) {
  const { text, files, links, setText, setFiles, setLinks } = useComposerDraft(draftKey)
  // A draft queued from another page joins what is already written; a slash command only counts at the start.
  useEffect(() => {
    const queued = readComposerDraft(draftKey)
    if (!queued) return
    clearComposerDraft(draftKey)
    // A queued command goes in front and takes the place of the one already there.
    setText((current) => (queued.startsWith('/') ? appendText(queued, current.replace(/^\/\S+\s*/, '')) : appendText(current, queued)))
  }, [draftKey, setText])
  const box = useRef<HTMLTextAreaElement>(null)
  const arrow = useRef<HTMLSpanElement>(null)
  const [cursor, setCursor] = useState(0)
  const [active, setActive] = useState(0)
  const [closedAt, setClosedAt] = useState<number | null>(null)
  const token = !disabled ? slashTokenAt(text, cursor) : null
  const mentionToken = !disabled && !token ? mentionTokenAt(text, cursor) : null
  const mentionActive = Boolean(mentionToken && mentionToken.start !== closedAt)
  const workspaceFiles = useWorkspaceFiles(filesOwner, mentionToken?.filter ?? '', mentionActive).data?.files ?? []
  const slashMatches = token && token.start !== closedAt && commands ? filterSlashCommands(commands, token.filter) : []
  const fileMatches = mentionActive && slashMatches.length === 0 ? workspaceFiles : []
  const menuKind = slashMatches.length > 0 ? 'slash' : fileMatches.length > 0 ? 'file' : null
  const matchCount = menuKind === 'slash' ? slashMatches.length : menuKind === 'file' ? fileMatches.length : 0
  const activeIndex = matchCount > 0 ? Math.min(active, matchCount - 1) : 0
  const activeTokenStart = menuKind === 'slash' ? token?.start ?? null : menuKind === 'file' ? mentionToken?.start ?? null : null
  const pick = (value: string) => {
    if (menuKind === 'slash' && token) {
      const next = insertSlashCommand(text, token.start, cursor, value)
      setText(next.text)
      setCursor(next.cursor)
      requestAnimationFrame(() => box.current?.setSelectionRange(next.cursor, next.cursor))
    } else if (menuKind === 'file' && mentionToken) {
      const next = insertMention(text, mentionToken.start, cursor, value)
      setText(next.text)
      setCursor(next.cursor)
      requestAnimationFrame(() => box.current?.setSelectionRange(next.cursor, next.cursor))
    }
  }
  const [dragOver, setDragOver] = useState(false)
  const fileInput = useRef<HTMLInputElement>(null)
  const imageInput = useRef<HTMLInputElement>(null)
  const attach = (incoming: readonly File[]) => {
    for (const file of incoming) {
      const refusal = refusalOf(file)
      if (refusal) {
        showToast(refusal)
        continue
      }
      const id = nextFileId()
      setFiles((current) => [...current, { id, file, preview: null }])
      if (isImageFile(file)) {
        void readDataUrl(file).then((preview) => setFiles((current) => current.map((item) => (item.id === id ? { ...item, preview } : item))))
      }
    }
  }
  const empty = text.trim() === '' && files.length === 0 && links.length === 0
  const send = () => {
    if (disabled || sendDisabled || empty) return
    const sent: ComposerMessage = { text: text.trim(), files, links }
    markSent()
    if (arrow.current) animate(arrow.current, [{ transform: 'none' }, { transform: 'translateY(-26px)', offset: 0.5, easing: 'steps(1, end)' }, { transform: 'translateY(26px)', offset: 0.501 }, { transform: 'none' }], 320)
    setText('')
    setFiles([])
    setLinks([])
    onSend(sent).catch(() => {
      setText((current) => current || sent.text)
      setFiles((current) => (current.length ? current : sent.files))
      setLinks((current) => (current.length ? current : sent.links))
    })
  }
  // Desk: files dropped on the window become paths in the message, like the egui Desk.
  useEffect(() => {
    if (disabled) return
    const onDrop = (event: Event) => setText((v) => appendText(v, (event as CustomEvent<string[]>).detail.map(quotePath).join(' ')))
    window.addEventListener(DROP_EVENT, onDrop)
    return () => window.removeEventListener(DROP_EVENT, onDrop)
  }, [disabled, setText])
  // Terminal tab: the selection lands in the draft as a fenced block; `fenced: false` inserts raw text.
  useEffect(() => {
    const onInsert = (event: Event) => {
      const detail = (event as CustomEvent<string | { text: string; fenced?: boolean }>).detail
      const { text: inserted, fenced = true } = typeof detail === 'string' ? { text: detail } : detail
      setText((v) => appendText(v, fenced ? `\`\`\`\n${inserted.trimEnd()}\n\`\`\`\n` : inserted))
      box.current?.focus()
    }
    window.addEventListener(CHAT_INSERT_EVENT, onInsert)
    return () => window.removeEventListener(CHAT_INSERT_EVENT, onInsert)
  }, [setText])
  useLayoutEffect(() => {
    const element = box.current
    if (!element) return
    element.style.height = 'auto'
    if (element.scrollHeight > 0) element.style.height = `${element.scrollHeight + element.offsetHeight - element.clientHeight}px`
  }, [text])
  const stopping = !disabled && busy && empty
  return (
    <form
      id={formId}
      className={`@container shrink-0 px-4 pt-2 pb-[max(1rem,env(safe-area-inset-bottom))] max-md:px-2 max-md:pt-1 max-md:pb-[max(0.5rem,env(safe-area-inset-bottom))] min-[900px]:px-5 ${dragOver ? 'bg-accent/10' : ''}`}
      onDragOver={(event) => {
        if (disabled || !event.dataTransfer.types.includes('Files')) return
        event.preventDefault()
        setDragOver(true)
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={(event) => {
        setDragOver(false)
        if (disabled || event.dataTransfer.files.length === 0) return
        event.preventDefault()
        attach([...event.dataTransfer.files])
      }}
      onSubmit={(event) => {
        event.preventDefault()
        send()
      }}
    >
      <div className="relative mx-auto max-w-[1100px] space-y-1">
        {menuKind ? (
          <ul role="listbox" aria-label={menuKind === 'slash' ? 'Commandes' : 'Fichiers du projet'} className="absolute bottom-full left-0 z-10 mb-1.5 max-h-72 w-[min(100%,26rem)] overflow-auto rounded-md border border-line-strong bg-raised p-1 shadow-[0_8px_24px_rgb(0_0_0/.45)]">
            {menuKind === 'slash'
              ? slashMatches.map((m, i) => (
                  <li
                    key={`${m.kind}:${m.name}`}
                    role="option"
                    aria-selected={i === activeIndex}
                    className={`flex min-h-8 cursor-pointer items-center gap-2 rounded-sm px-2 text-[13px] pointer-coarse:min-h-11 ${i === activeIndex ? 'bg-line text-ink' : 'text-ink-muted'}`}
                    onMouseDown={(event) => {
                      event.preventDefault()
                      setActive(i)
                      pick(m.name)
                    }}
                  >
                    <code className={`shrink-0 font-mono font-medium ${i === activeIndex ? 'text-accent' : 'text-ink'}`}>{`/${m.name}`}</code>
                    <span className="shrink-0 rounded-xs border border-line px-1 font-mono text-[11px] text-ink-faint">{m.kind === 'command' ? 'cmd' : m.kind}</span>
                    {m.description ? <span className="min-w-0 truncate text-xs text-ink-faint">{m.description}</span> : null}
                  </li>
                ))
              : fileMatches.map((file, i) => (
                  <li
                    key={file}
                    role="option"
                    aria-selected={i === activeIndex}
                    className={`flex min-h-8 cursor-pointer items-center gap-2 rounded-sm px-2 text-[13px] pointer-coarse:min-h-11 ${i === activeIndex ? 'bg-line text-ink' : 'text-ink-muted'}`}
                    onMouseDown={(event) => {
                      event.preventDefault()
                      setActive(i)
                      pick(file)
                    }}
                  >
                    <code className={`min-w-0 truncate font-mono ${i === activeIndex ? 'text-accent' : 'text-ink'}`}>{file}</code>
                  </li>
                ))}
            <li aria-hidden="true" className="mt-1 flex gap-3 border-t border-line px-2 pt-1.5 pb-0.5 text-[11px] text-ink-faint max-sm:hidden">
              <span><kbd>↑</kbd> <kbd>↓</kbd> choisir</span>
              <span><kbd>Tab</kbd> compléter</span>
              <span><kbd>Échap</kbd> fermer</span>
            </li>
          </ul>
        ) : null}
        <div className="rounded-2xl border border-line bg-card transition-colors duration-120 focus-within:border-accent max-md:rounded-3xl">
          {files.length > 0 || links.length > 0 ? (
            <ul className="flex flex-wrap gap-1.5 px-2 pt-2" aria-label="Pièces jointes">
              {links.map((url) => (
                <li key={url} className="flex items-center gap-1 rounded-sm border border-line bg-canvas py-0.5 pr-1 pl-1.5 text-xs text-ink-muted">
                  <Icon name="external" size={14} />
                  <span className="max-w-56 truncate">{url}</span>
                  <Button aria-label={`Retirer ${url}`} variant="icon" size="xs" onClick={() => setLinks((current) => current.filter((other) => other !== url))}>
                    <Icon name="x" size={12} />
                  </Button>
                </li>
              ))}
              {files.map((item) => (
                <li key={item.id} className="flex items-center gap-1 rounded-sm border border-line bg-canvas py-0.5 pr-1 pl-1 text-xs text-ink-muted">
                  {item.preview ? <img src={item.preview} alt="" className="size-8 rounded-xs object-cover" /> : <Icon name="file" size={14} />}
                  <span className="max-w-40 truncate">{item.file.name}</span>
                  <Button aria-label={`Retirer ${item.file.name}`} variant="icon" size="xs" onClick={() => setFiles((current) => current.filter((other) => other.id !== item.id))}>
                    <Icon name="x" size={12} />
                  </Button>
                </li>
              ))}
            </ul>
          ) : null}
          <div className="flex flex-wrap items-end gap-1.5 px-1.5 py-1.5 max-md:px-2 max-md:pt-2.5 max-md:pb-2">
            {!disabled ? (
              <div className={`shrink-0 max-md:order-2 ${tall ? 'order-2' : ''}`}>
                <input
                  ref={imageInput}
                  type="file"
                  accept="image/*"
                  multiple
                  hidden
                  onChange={(event) => {
                    attach([...(event.target.files ?? [])])
                    event.target.value = ''
                  }}
                />
                <input
                  ref={fileInput}
                  type="file"
                  multiple
                  hidden
                  onChange={(event) => {
                    attach([...(event.target.files ?? [])])
                    event.target.value = ''
                  }}
                />
                <Popover
                  label="Ajouter"
                  panelLabel="Joindre"
                  title="Ajouter une image, un fichier ou un lien"
                  role="menu"
                  side="top"
                  className="flex size-9 items-center justify-center rounded-full text-ink-muted transition-colors hover:bg-raised hover:text-ink max-md:size-10 max-md:bg-raised pointer-coarse:size-11"
                  panelClass="w-60 p-1"
                  trigger={<Icon name="plus" size={20} />}
                >
                  {(close) => (
                    <AttachMenu
                      onImage={() => imageInput.current?.click()}
                      onFile={() => fileInput.current?.click()}
                      onLink={(url) => setLinks((current) => (current.includes(url) ? current : [...current, url]))}
                      close={close}
                    />
                  )}
                </Popover>
              </div>
            ) : null}
          <textarea
            ref={box}
            aria-label={label}
            className={`block max-h-[11.5rem] min-w-40 flex-1 resize-none bg-transparent px-1 py-1.5 text-base leading-[22px] text-ink outline-none placeholder:text-ink-faint disabled:opacity-60 md:text-[15px] max-md:order-1 max-md:min-w-0 max-md:basis-full ${tall ? 'order-1 min-h-20 basis-full' : 'min-h-9'}`}
            rows={1}
            disabled={disabled}
            placeholder={placeholder}
            value={text}
            onChange={(event) => {
              setText(event.target.value)
              setCursor(event.target.selectionStart)
              setActive(0)
              setClosedAt(null)
            }}
            onSelect={(event) => setCursor(event.currentTarget.selectionStart)}
            onPaste={(event) => {
              const pasted = [...event.clipboardData.files].filter(isImageFile)
              if (pasted.length === 0) return
              event.preventDefault()
              attach(pasted)
            }}
            onKeyDown={(event) => {
              if (menuKind && matchCount > 0) {
                if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
                  event.preventDefault()
                  setActive((activeIndex + (event.key === 'ArrowDown' ? 1 : matchCount - 1)) % matchCount)
                } else if (event.key === 'Enter' || event.key === 'Tab') {
                  event.preventDefault()
                  const picked = menuKind === 'slash' ? slashMatches[activeIndex]?.name : fileMatches[activeIndex]
                  if (picked) pick(picked)
                } else if (event.key === 'Escape' && activeTokenStart !== null) {
                  event.preventDefault()
                  setClosedAt(activeTokenStart)
                }
              } else if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing && sendsOnEnter()) {
                event.preventDefault()
                event.currentTarget.form?.requestSubmit()
              } else if (event.key === 'Escape' && busy) {
                event.preventDefault()
                onStop?.()
              }
            }}
          />
            <div className={`ml-auto flex max-w-full min-w-0 items-center justify-end gap-1 pb-0.5 has-[[role=status]]:flex-wrap max-md:order-2 max-md:flex-1 max-md:pb-0 ${tall ? 'order-2' : ''}`}>
            {controls}
              {!disabled ? <DictationButton compact onAppend={(t) => setText((v) => appendText(v, t))} /> : null}
            {stopping ? (
              <Button aria-label="Arrêter" title="Arrêter (Échap)" variant="primary" className="size-9 shrink-0 rounded-full px-0 max-md:size-10 max-md:rounded-full! pointer-coarse:size-11" onClick={onStop}>
                <Icon name="stop" size={16} className="fill-current" />
              </Button>
            ) : (
              <Button
                type="submit"
                aria-label="Envoyer"
                title="Envoyer"
                variant="primary"
                className="size-9 shrink-0 overflow-hidden rounded-full px-0 max-md:size-10 max-md:rounded-full! pointer-coarse:size-11"
                disabled={disabled || sendDisabled || empty}
              >
                <span ref={arrow}><Icon name="arrowUp" size={16} /></span>
              </Button>
            )}
            </div>
          </div>
          {footer}
        </div>
      </div>
    </form>
  )
}
