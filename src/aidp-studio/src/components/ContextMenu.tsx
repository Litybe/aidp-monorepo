import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { contextActionsFor, type ContextAction } from '../lib/contextActions'
import { showToast } from '../lib/toast'
import { canRedo, canUndo, redoLast, undoLast } from '../lib/undo'

interface Item {
  label: string
  run: () => void
  disabled?: boolean
  hint?: string
}

interface MenuState {
  x: number
  y: number
  items: (Item | 'sep')[]
}

type Field = HTMLInputElement | HTMLTextAreaElement

const NON_TEXT_INPUTS = new Set(['checkbox', 'radio', 'button', 'submit', 'reset', 'range', 'color', 'file', 'image'])

function fieldOf(target: Element): Field | null {
  const field = target.closest('input, textarea')
  if (!(field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement)) return null
  return field instanceof HTMLInputElement && NON_TEXT_INPUTS.has(field.type) ? null : field
}

/** Selected text of a field or of the page. */
const selectedText = (field: Field | null): string =>
  field ? field.value.slice(field.selectionStart ?? 0, field.selectionEnd ?? 0) : (window.getSelection()?.toString() ?? '')

/** Clipboard write; `navigator.clipboard` is missing outside a secure context (plain http), so fall back to a temporary textarea. */
function copyText(text: string): void {
  const fallback = () => {
    const area = document.createElement('textarea')
    area.value = text
    area.style.position = 'fixed'
    area.style.opacity = '0'
    document.body.appendChild(area)
    area.select()
    document.execCommand('copy')
    area.remove()
  }
  if (!navigator.clipboard?.writeText) return fallback()
  navigator.clipboard.writeText(text).catch(fallback)
}

function buildItems(target: Element): (Item | 'sep')[] {
  const field = fieldOf(target)
  const editable = target instanceof HTMLElement && target.isContentEditable
  const writable = editable || (field !== null && !field.readOnly && !field.disabled)
  const hasSelection = selectedText(field).length > 0
  const exec = (command: string) => () => {
    field?.focus()
    document.execCommand(command)
  }
  const items: (Item | 'sep')[] = []
  const owner = target.closest('[data-ctx-id]')
  if (owner instanceof HTMLElement) {
    const { ctxId, ctxTitle } = owner.dataset
    const copy = (text: string) => () => copyText(text)
    if (ctxTitle) items.push({ label: 'Copier le titre', run: copy(ctxTitle) })
    if (ctxId) items.push({ label: "Copier l'ID", run: copy(ctxId) })
    const actions: ContextAction[] = ctxId ? contextActionsFor(ctxId) : []
    for (const action of actions) items.push(action)
    items.push('sep')
  }
  items.push(
    { label: 'Couper', hint: 'Ctrl+X', disabled: !writable || !hasSelection, run: exec('cut') },
    {
      label: 'Copier',
      hint: 'Ctrl+C',
      disabled: !hasSelection,
      run: () => (field ? exec('copy')() : copyText(selectedText(null))),
    },
    {
      label: 'Coller',
      hint: 'Ctrl+V',
      disabled: !writable,
      run: () => {
        field?.focus()
        const read = navigator.clipboard?.readText?.()
        if (!read) return showToast('Presse-papiers inaccessible')
        void read
          .then((text) => {
            // insertText keeps the native undo history and fires the `input` event React listens to.
            if (!document.execCommand('insertText', false, text) && field) {
              field.setRangeText(text, field.selectionStart ?? 0, field.selectionEnd ?? 0, 'end')
              field.dispatchEvent(new Event('input', { bubbles: true }))
            }
          })
          .catch(() => showToast('Presse-papiers inaccessible'))
      },
    },
    {
      label: 'Tout sélectionner',
      hint: 'Ctrl+A',
      run: () => {
        if (field) return field.select()
        window.getSelection()?.selectAllChildren(target.closest('main') ?? document.body)
      },
    },
    'sep',
    // In a field: native history (typing). Elsewhere: the app actions stack.
    { label: 'Annuler', hint: 'Ctrl+Z', disabled: !field && !canUndo(), run: field ? exec('undo') : () => void undoLast() },
    { label: 'Rétablir', hint: 'Ctrl+Y', disabled: !field && !canRedo(), run: field ? exec('redo') : () => void redoLast() },
  )
  return items
}

const CLICK_FLASH_MS = 120

/** Desktop right-click menu. Touch devices keep the native long-press menu. */
export function ContextMenu() {
  const [menu, setMenu] = useState<MenuState | null>(null)
  const [clicked, setClicked] = useState<number | null>(null)
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const onMenu = (event: MouseEvent) => {
      if (event.defaultPrevented || window.matchMedia('(pointer: coarse)').matches) return
      if (!(event.target instanceof Element) || event.target.closest('.xterm')) return
      event.preventDefault()
      setClicked(null)
      setMenu({ x: event.clientX, y: event.clientY, items: buildItems(event.target) })
    }
    const close = () => {
      setMenu(null)
      setClicked(null)
    }
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && close()
    document.addEventListener('contextmenu', onMenu)
    window.addEventListener('click', close)
    window.addEventListener('blur', close)
    window.addEventListener('resize', close)
    window.addEventListener('scroll', close, true)
    window.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('contextmenu', onMenu)
      window.removeEventListener('click', close)
      window.removeEventListener('blur', close)
      window.removeEventListener('resize', close)
      window.removeEventListener('scroll', close, true)
      window.removeEventListener('keydown', onKey)
    }
  }, [])
  // Measured after layout: keeps the real menu inside the window.
  useLayoutEffect(() => {
    const el = ref.current
    if (!menu || !el) return
    const { width, height } = el.getBoundingClientRect()
    el.style.left = `${Math.max(4, Math.min(menu.x, window.innerWidth - width - 4))}px`
    el.style.top = `${Math.max(4, Math.min(menu.y, window.innerHeight - height - 4))}px`
  }, [menu])
  if (!menu) return null
  return (
    <div
      ref={ref}
      role="menu"
      className="fixed z-50 w-52 rounded-card border border-line-strong bg-card py-1 text-xs text-ink shadow-[var(--shadow-popover)]"
      style={{ left: menu.x, top: menu.y }}
      onMouseDown={(event) => event.preventDefault()}
    >
      {menu.items.map((item, index) =>
        item === 'sep' ? (
          <hr key={index} className="my-1 border-line" />
        ) : (
          <button
            key={index}
            type="button"
            role="menuitem"
            disabled={item.disabled}
            className="flex w-full items-center justify-between gap-3 px-3 py-1.5 text-left transition-[background-color,transform] hover:bg-accent/15 active:scale-[0.98] active:bg-accent/25 disabled:opacity-40 disabled:hover:bg-transparent disabled:active:scale-100 data-[clicked=true]:bg-accent/30"
            data-clicked={clicked === index ? 'true' : undefined}
            onClick={(event) => {
              // Short flash so the click is seen before the menu closes; the action runs at once.
              event.stopPropagation()
              setClicked(index)
              item.run()
              window.setTimeout(() => setMenu(null), CLICK_FLASH_MS)
            }}
          >
            {item.label}
            {item.hint ? <span className="text-ink-faint">{item.hint}</span> : null}
          </button>
        ),
      )}
    </div>
  )
}
