import type { CSSProperties } from 'react'
import { getToken } from '../../api/auth'
import { tauri, type Channel } from '../../desk/native'

/** Frames pushed by the Desk shell (`src-tauri/src/term`): visible lines as styled runs. */
export interface Run {
  t: string
  fg?: string
  bg?: string
  /** 1 bold, 2 italic, 4 underline, 8 strike, 16 dim. */
  f?: number
}
export interface Frame {
  cols: number
  rows: number
  lines: Run[][]
  cursor: { row: number; col: number; shape: 'block' | 'beam' | 'underline' } | null
  offset: number
  title: string | null
  exit: number | null
  dead: boolean
  /** A selection exists (Ctrl+C copies it instead of sending ^C). */
  selected: boolean
}
export interface KeyEv {
  key: string
  ctrl: boolean
  alt: boolean
  shift: boolean
}
export type Layout = 'one' | 'two' | 'grid'
export interface DeskTab {
  id: number
  kind: 'shell' | 'session'
  title: string
  cwd: string
  remoteId?: string
}
export interface DeskState {
  tabs: readonly DeskTab[]
  active: number | null
  layout: Layout
}

// ---------- pure helpers ----------

export const LAYOUT_COUNT: Record<Layout, number> = { one: 1, two: 2, grid: 4 }

/** The `n` tabs shown by a layout: the page of `n` that holds the active tab. */
export function visibleTabs(tabs: readonly DeskTab[], active: number | null, layout: Layout): DeskTab[] {
  const n = LAYOUT_COUNT[layout]
  const at = Math.max(0, tabs.findIndex((tab) => tab.id === active))
  const start = Math.floor(at / n) * n
  return tabs.slice(start, start + n)
}

export function gridSize(width: number, height: number, cellW: number, cellH: number): { cols: number; rows: number } {
  if (cellW <= 0 || cellH <= 0) return { cols: 100, rows: 30 }
  return { cols: Math.max(2, Math.floor(width / cellW)), rows: Math.max(1, Math.floor(height / cellH)) }
}

export type KeyAction =
  | { kind: 'text'; data: string }
  | { kind: 'key'; key: KeyEv }
  | { kind: 'copy' }
  /** Let the browser fire its `paste` event. */
  | { kind: 'paste' }

const MODIFIER_KEYS = new Set(['Shift', 'Control', 'Alt', 'AltGraph', 'Meta', 'CapsLock', 'NumLock', 'Dead', 'Process', 'Unidentified'])
/** Named keys the shell turns into bytes (`term/keys.rs`); the others keep their browser behaviour. */
const NAMED_KEYS = new Set(['Enter', 'Backspace', 'Tab', 'Escape', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End', 'PageUp', 'PageDown', 'Insert', 'Delete', ...Array.from({ length: 12 }, (_, i) => `F${i + 1}`)])
const CTRL_CHARS = /^[a-z[\\\] @\-/]$/i

/** Mirror of the shell's key table: false when a key press maps to no bytes (so it is not swallowed). */
function isMapped(e: { key: string; ctrlKey: boolean; altKey: boolean }): boolean {
  if ([...e.key].length > 1) return NAMED_KEYS.has(e.key)
  if (e.altKey) return !e.ctrlKey
  return e.ctrlKey && CTRL_CHARS.test(e.key)
}

export function keyAction(e: { key: string; ctrlKey: boolean; altKey: boolean; shiftKey: boolean; metaKey: boolean; altGraph?: boolean }): KeyAction | null {
  if (MODIFIER_KEYS.has(e.key) || e.metaKey) return null
  if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'c') return { kind: 'copy' }
  if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'v') return { kind: 'paste' }
  if ([...e.key].length === 1 && ((!e.ctrlKey && !e.altKey) || e.altGraph)) return { kind: 'text', data: e.key }
  if (!isMapped(e)) return null
  return { kind: 'key', key: { key: e.key, ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey } }
}

export function runStyle(run: Run): CSSProperties {
  const f = run.f ?? 0
  const decoration = [f & 4 ? 'underline' : '', f & 8 ? 'line-through' : ''].filter(Boolean).join(' ')
  return {
    color: run.fg,
    backgroundColor: run.bg,
    fontWeight: f & 1 ? 700 : undefined,
    fontStyle: f & 2 ? 'italic' : undefined,
    textDecoration: decoration || undefined,
    opacity: f & 16 ? 0.7 : undefined,
  }
}

// ---------- Tauri bindings ----------

const core = () => tauri()?.core

export const termAvailable = () => core() !== undefined

export function term<T = void>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const c = core()
  return c ? c.invoke<T>(cmd, args) : Promise.reject(new Error('Terminal indisponible hors du Desk'))
}

// ---------- store (outlives the components: tabs survive navigation and layout changes) ----------

const LAYOUT_KEY = 'aidp-studio.terminals.layout'
function readLayout(): Layout {
  try {
    const v = localStorage.getItem(LAYOUT_KEY)
    return v === 'two' || v === 'grid' ? v : 'one'
  } catch {
    return 'one'
  }
}

let state: DeskState = { tabs: [], active: null, layout: readLayout() }
const stateSubs = new Set<() => void>()
const frames = new Map<number, Frame>()
const frameSubs = new Map<number, Set<() => void>>()
/** Ids of closed terminals: frames still in flight for them are dropped. */
const closed = new Set<number>()
/** Remote terminals attached once whoever asks: `refs` counts the components holding it. */
const attached = new Map<string, { id: Promise<number>; refs: number; pinned: boolean }>()

function setState(next: Partial<DeskState>) {
  state = { ...state, ...next }
  for (const l of stateSubs) l()
}

export const subscribeState = (l: () => void) => {
  stateSubs.add(l)
  return () => void stateSubs.delete(l)
}
export const getState = () => state
export const subscribeFrame = (id: number) => (l: () => void) => {
  let set = frameSubs.get(id)
  if (!set) frameSubs.set(id, (set = new Set()))
  set.add(l)
  return () => void set.delete(l)
}
export const getFrame = (id: number) => frames.get(id)

export function setActive(id: number) {
  setState({ active: id })
}
export function setLayout(layout: Layout) {
  try {
    localStorage.setItem(LAYOUT_KEY, layout)
  } catch {
    // Storage disabled: the layout lasts for this page only.
  }
  setState({ layout })
}

function frameChannel(): { channel: Channel<Frame>; bind: (id: number) => void } {
  const c = core()
  if (!c) throw new Error('Terminal indisponible hors du Desk')
  const channel = new c.Channel<Frame>()
  let id = 0
  let early: Frame | null = null
  const push = (frame: Frame) => {
    if (closed.has(id)) return
    frames.set(id, frame)
    for (const l of frameSubs.get(id) ?? []) l()
  }
  channel.onmessage = (frame) => (id ? push(frame) : void (early = frame))
  return {
    channel,
    bind: (rid) => {
      id = rid
      if (early) push(early)
    },
  }
}

function addTab(tab: DeskTab) {
  setState({ tabs: [...state.tabs, tab], active: tab.id })
}

export async function openShell(cwd: string, title = 'Shell'): Promise<number> {
  const { channel, bind } = frameChannel()
  const id = await term<number>('term_open_local', { onFrame: channel, cwd })
  bind(id)
  addTab({ id, kind: 'shell', title, cwd })
  return id
}

/** Opens a shell tab in `cwd` and types `command` into it. */
export async function runInShell(cwd: string, title: string, command: string): Promise<void> {
  const id = await openShell(cwd, title)
  await term('term_input', { id, data: `${command}\r` })
}

/** Starts a daemon terminal (`POST /terminals`) and follows it. */
export async function openSession(body: Record<string, unknown>, title: string): Promise<number> {
  const { channel, bind } = frameChannel()
  const res = await term<{ id: number; remote: { id: string } }>('term_open_remote', { onFrame: channel, body, token: getToken() })
  bind(res.id)
  addTab({ id: res.id, kind: 'session', title, cwd: String(body['cwd'] ?? ''), remoteId: res.remote.id })
  attached.set(res.remote.id, { id: Promise.resolve(res.id), refs: 0, pinned: true })
  return res.id
}

/** Follows an existing daemon terminal; a `pinned` one stays as a tab of the Terminaux page until closed. */
export function attachRemote(remoteId: string, title: string, cwd: string, pinned: boolean): Promise<number> {
  const known = attached.get(remoteId)
  if (known) {
    known.refs += 1
    known.pinned ||= pinned
    return known.id
  }
  const { channel, bind } = frameChannel()
  const id = term<number>('term_attach_remote', { onFrame: channel, remoteId, token: getToken() }).then((rid) => {
    bind(rid)
    if (pinned || attached.get(remoteId)?.pinned) addTab({ id: rid, kind: 'session', title, cwd, remoteId })
    return rid
  })
  attached.set(remoteId, { id, refs: 1, pinned })
  id.catch(() => attached.delete(remoteId))
  return id
}

/** Pins an already attached terminal as a tab (the user opened it on the Terminaux page). */
export async function pinRemote(remoteId: string, title: string, cwd: string): Promise<void> {
  const known = attached.get(remoteId)
  if (known && !state.tabs.some((tab) => tab.remoteId === remoteId)) {
    known.pinned = true
    addTab({ id: await known.id, kind: 'session', title, cwd, remoteId })
  } else if (!known) {
    await attachRemote(remoteId, title, cwd, true)
  } else {
    known.pinned = true
  }
}

/** A component stops showing a remote terminal: it is detached when nothing else holds it. */
export function releaseRemote(remoteId: string): void {
  const known = attached.get(remoteId)
  if (!known) return
  known.refs = Math.max(0, known.refs - 1)
  if (known.refs === 0 && !known.pinned) {
    attached.delete(remoteId)
    void known.id.then((id) => closeTab(id, false))
  }
}

/** Closes a tab; `kill` also ends a remote terminal on the daemon (a local shell always ends). */
export async function closeTab(id: number, kill = false): Promise<void> {
  const tab = state.tabs.find((t) => t.id === id)
  if (tab?.remoteId) attached.delete(tab.remoteId)
  const tabs = state.tabs.filter((t) => t.id !== id)
  const active = state.active === id ? (tabs[Math.max(0, state.tabs.findIndex((t) => t.id === id) - 1)]?.id ?? null) : state.active
  closed.add(id)
  frames.delete(id)
  frameSubs.delete(id)
  setState({ tabs, active })
  await term('term_close', { id, kill })
}
