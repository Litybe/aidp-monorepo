import { useEffect, useMemo, useRef, useState } from 'react'
import type { KeyboardEvent as ReactKeyboardEvent, MouseEvent as ReactMouseEvent, ReactNode } from 'react'
import { IS_DESK } from '../../api/base'
import { BUTTON_GHOST, INPUT } from '../../components/ui/classes'
import { revealInExplorer } from '../../desk/native'
import { copyText } from '../../lib/clipboard'
import { showToast } from '../../lib/toast'
import {
  buildFileTree,
  collectFolderPaths,
  collectSubtreeFolderPaths,
  findAncestorFolderPaths,
  flattenTree,
  highlightMatch,
  joinProjectPath,
  loadOpenFolders,
  normalizeAssetPath,
  saveOpenFolders,
  type TreeFolderNode,
  type TreeItem,
  type TreeNode,
  type TreeSort,
} from './fileTreeUtils'
import { useUnityStatus } from './queries'

export interface FileTreeColumn<T extends TreeItem> {
  key: string
  label: string
  headerClassName?: string
  className?: string
  renderFile: (item: T) => ReactNode
  renderFolder?: (folder: TreeFolderNode<T>) => ReactNode
}

export interface FileTreeProps<T extends TreeItem> {
  items: readonly T[]
  storageKey: string
  ariaLabel: string
  selected?: string | null
  onSelect?: (item: T) => void
  /** Controlled search query; if omitted and `searchPlaceholder` is set, FileTree renders its own input. */
  search?: string
  onSearchChange?: (value: string) => void
  searchPlaceholder?: string
  searchAriaLabel?: string
  /** Extra predicate for filtering when using internal/controlled search. */
  matchesSearch?: (item: T, needle: string) => boolean
  /** Extra controls placed next to the search input (e.g. LightLab filter buttons). */
  toolbar?: ReactNode
  /** Inline badges slot rendered next to file names. */
  renderBadges?: (item: T) => ReactNode
  /** Optional byte extractor so folders compute summed sizes. */
  getBytes?: (item: T) => number
  /** Optional initial sort for table mode (folders always stay before files). */
  defaultSort?: TreeSort
  /** Keep input file order inside each folder when no sort is active. */
  preserveFileOrder?: boolean
  /** Optional custom label for file rows (file path remains in title). */
  getLabel?: (item: T) => string
  /** Optional right-side columns for the table variant (with sticky header). */
  columns?: readonly FileTreeColumn<T>[]
  /** Label of the primary tree column header in table mode. */
  primaryHeader?: string
  /** CSS grid template for table mode (e.g. `minmax(0,1fr) 96px`). */
  gridTemplateColumns?: string
  /** Optional max height class for the scroll region. */
  maxHeightClass?: string
  /** Optional empty message when there are no items after filtering. */
  emptyMessage?: string
  /** Optional callback to report the filtered file count (e.g. for header counters). */
  onFilteredCountChange?: (count: number) => void
}

interface ContextMenuState<T extends TreeItem> {
  x: number
  y: number
  node: TreeNode<T>
}

const INDENT_PX = 12
const TYPE_AHEAD_MS = 700

function ChevronIcon({ open }: { open: boolean }) {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" className={`h-3 w-3 shrink-0 transition-transform duration-100 ${open ? 'rotate-90 text-ink-muted' : 'text-ink-faint'}`}>
      <path d="M6 4l4 4-4 4" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  )
}

function FolderIcon({ open }: { open: boolean }) {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" className="h-3.5 w-3.5 shrink-0 text-ink-muted">
      <path d={open ? 'M2 4.5a1 1 0 011-1h3.2l1.2 1.2h5.6a1 1 0 011 1V12a1 1 0 01-1 1H3a1 1 0 01-1-1V4.5z' : 'M2 4a1 1 0 011-1h3.3l1.1 1.3H13a1 1 0 011 1V12a1 1 0 01-1 1H3a1 1 0 01-1-1V4z'} fill="currentColor" fillOpacity="0.2" stroke="currentColor" strokeWidth="1.2" />
    </svg>
  )
}

function FileIcon() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" className="h-3.5 w-3.5 shrink-0 text-ink-faint">
      <path d="M4 2.5h5.5L12 5v8.5H4V2.5z" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinejoin="round" />
    </svg>
  )
}

function ExpandAllIcon() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" className="h-3.5 w-3.5">
      <path d="M3 4.5h10M3 8h10M3 11.5h10" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
      <path d="M4 3l-1 1.5L4 6M12 3l1 1.5-1 1.5" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  )
}

function CollapseAllIcon() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" className="h-3.5 w-3.5">
      <path d="M3 4.5h10M3 8h10M3 11.5h10" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
      <path d="M4 6l1-1.5L4 3M12 6l-1-1.5 1-1.5" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  )
}

function Highlighted({ text, query }: { text: string; query: string }) {
  const parts = highlightMatch(text, query)
  return (
    <>
      {parts.map((part, i) =>
        part.match ? (
          <mark key={i} className="rounded-xs bg-accent/30 text-ink">
            {part.text}
          </mark>
        ) : (
          <span key={i}>{part.text}</span>
        ),
      )}
    </>
  )
}

export function FileTree<T extends TreeItem>(props: FileTreeProps<T>): ReactNode {
  const {
    items,
    storageKey,
    ariaLabel,
    selected = null,
    onSelect,
    search: controlledSearch,
    onSearchChange,
    searchPlaceholder,
    searchAriaLabel = 'Recherche',
    matchesSearch,
    toolbar,
    renderBadges,
    getBytes,
    defaultSort,
    preserveFileOrder,
    getLabel,
    columns,
    primaryHeader = 'Nom',
    gridTemplateColumns,
    maxHeightClass = 'max-h-[36rem]',
    emptyMessage = 'Aucun élément.',
    onFilteredCountChange,
  } = props

  const [internalSearch, setInternalSearch] = useState('')
  const search = controlledSearch ?? internalSearch
  const setSearch = onSearchChange ?? setInternalSearch
  const searchActive = search.trim().length > 0

  const [prevStorageKey, setPrevStorageKey] = useState(storageKey)
  const [openFolders, setOpenFolders] = useState<Set<string>>(() => loadOpenFolders(storageKey))
  if (prevStorageKey !== storageKey) {
    setPrevStorageKey(storageKey)
    setOpenFolders(loadOpenFolders(storageKey))
  }
  const [sort, setSort] = useState<TreeSort | undefined>(defaultSort)
  const [focusPath, setFocusPath] = useState<string | null>(null)
  const [menu, setMenu] = useState<ContextMenuState<T> | null>(null)
  const searchRef = useRef<HTMLInputElement>(null)
  const rowRefs = useRef<Map<string, HTMLDivElement>>(new Map())
  const wasFocusInTreeRef = useRef(false)
  const pendingScrollRef = useRef<string | null>(null)
  const typeAheadRef = useRef<{ buffer: string; timer: number | null }>({ buffer: '', timer: null })

  const normSelected = selected ? normalizeAssetPath(selected) : null

  const statusQuery = useUnityStatus()
  const projectPath = statusQuery.data?.editor.projectPath ?? null

  const filtered = useMemo(() => {
    const needle = search.trim().toLowerCase()
    if (!needle) return items
    return items.filter((item) =>
      matchesSearch ? matchesSearch(item, needle) : item.path.toLowerCase().includes(needle),
    )
  }, [items, search, matchesSearch])

  useEffect(() => {
    onFilteredCountChange?.(filtered.length)
  }, [filtered.length, onFilteredCountChange])

  const treeOptions = useMemo(
    () => ({ sort, preserveFileOrder, getLabel }),
    [sort, preserveFileOrder, getLabel],
  )
  const tree = useMemo(() => buildFileTree(filtered, getBytes, treeOptions), [filtered, getBytes, treeOptions])
  const allFolderPaths = useMemo(() => collectFolderPaths(tree), [tree])

  const [revealedKey, setRevealedKey] = useState<string | null>(null)
  const selectedAncestors = useMemo(
    () => (normSelected ? findAncestorFolderPaths(tree, normSelected) : []),
    [tree, normSelected],
  )
  const revealKey = normSelected && selectedAncestors.length > 0 ? `${storageKey}\0${normSelected}` : null
  let effectiveOpenFolders = openFolders
  if (revealKey && revealKey !== revealedKey) {
    setRevealedKey(revealKey)
    if (!selectedAncestors.every((p) => openFolders.has(p))) {
      const next = new Set(openFolders)
      for (const p of selectedAncestors) next.add(p)
      effectiveOpenFolders = next
      setOpenFolders(next)
    }
  }

  const rows = useMemo(
    () => flattenTree(tree, effectiveOpenFolders, searchActive),
    [tree, effectiveOpenFolders, searchActive],
  )

  useEffect(() => {
    if (!normSelected) {
      pendingScrollRef.current = null
      return
    }
    if (pendingScrollRef.current === normSelected) return
    const el = rowRefs.current.get(normSelected)
    if (!el) return
    pendingScrollRef.current = normSelected
    el.scrollIntoView?.({ block: 'nearest' })
  }, [normSelected, rows])

  useEffect(() => {
    saveOpenFolders(storageKey, openFolders)
  }, [storageKey, openFolders])

  useEffect(() => {
    const typeAhead = typeAheadRef.current
    return () => {
      if (typeAhead.timer !== null) window.clearTimeout(typeAhead.timer)
    }
  }, [])

  useEffect(() => {
    if (!menu) return
    const close = () => setMenu(null)
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') close()
    }
    window.addEventListener('pointerdown', close)
    window.addEventListener('keydown', onKey)
    window.addEventListener('scroll', close, true)
    return () => {
      window.removeEventListener('pointerdown', close)
      window.removeEventListener('keydown', onKey)
      window.removeEventListener('scroll', close, true)
    }
  }, [menu])

  const activeFocusPath = useMemo(() => {
    if (focusPath && rows.some((r) => r.node.path === focusPath)) return focusPath
    if (normSelected && rows.some((r) => r.node.path === normSelected)) return normSelected
    return rows[0]?.node.path ?? null
  }, [focusPath, normSelected, rows])

  useEffect(() => {
    if (!focusPath || focusPath === activeFocusPath) return
    if (!wasFocusInTreeRef.current) return
    if (activeFocusPath) rowRefs.current.get(activeFocusPath)?.focus()
  }, [focusPath, activeFocusPath, rows])

  const setAndFocus = (path: string) => {
    setFocusPath(path)
    rowRefs.current.get(path)?.focus()
  }

  const toggleFolder = (path: string) => {
    const next = new Set(openFolders)
    if (next.has(path)) next.delete(path)
    else next.add(path)
    setOpenFolders(next)
  }

  const expandAll = () => setOpenFolders(new Set(allFolderPaths))
  const collapseAll = () => setOpenFolders(new Set())
  const expandSubtree = (folder: TreeFolderNode<T>) => {
    const next = new Set(openFolders)
    for (const p of collectSubtreeFolderPaths(folder)) next.add(p)
    setOpenFolders(next)
  }

  const collapseSubtree = (folder: TreeFolderNode<T>) => {
    const next = new Set(openFolders)
    for (const p of collectSubtreeFolderPaths(folder)) next.delete(p)
    setOpenFolders(next)
  }

  const handleContainerKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    const target = event.target as HTMLElement | null
    if (target?.tagName === 'INPUT' || target?.tagName === 'TEXTAREA' || target?.tagName === 'SELECT') return
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'f') {
      if (searchRef.current) {
        event.preventDefault()
        searchRef.current.focus()
        searchRef.current.select()
      }
      return
    }
    if (rows.length === 0) return
    const idx = rows.findIndex((r) => r.node.path === activeFocusPath)
    const current = idx >= 0 ? rows[idx] : rows[0]
    if (!current) return

    if (event.key === 'ArrowDown') {
      event.preventDefault()
      const next = rows[(idx + 1) % rows.length]
      if (next) setAndFocus(next.node.path)
      return
    }
    if (event.key === 'ArrowUp') {
      event.preventDefault()
      const prev = rows[(idx - 1 + rows.length) % rows.length]
      if (prev) setAndFocus(prev.node.path)
      return
    }
    if (event.key === 'ArrowRight') {
      event.preventDefault()
      if (current.node.kind === 'folder') {
        if (!current.isOpen) {
          toggleFolder(current.node.path)
        } else {
          const next = rows[idx + 1]
          if (next && next.parentPath === current.node.path) setAndFocus(next.node.path)
        }
      }
      return
    }
    if (event.key === 'ArrowLeft') {
      event.preventDefault()
      if (current.node.kind === 'folder' && current.isOpen && !searchActive) {
        toggleFolder(current.node.path)
      } else if (current.parentPath !== null) {
        setAndFocus(current.parentPath)
      }
      return
    }
    if (event.key === 'Home') {
      event.preventDefault()
      const first = rows[0]
      if (first) setAndFocus(first.node.path)
      return
    }
    if (event.key === 'End') {
      event.preventDefault()
      const last = rows[rows.length - 1]
      if (last) setAndFocus(last.node.path)
      return
    }
    if (event.key === 'Enter') {
      event.preventDefault()
      if (current.node.kind === 'folder') {
        if (!searchActive) toggleFolder(current.node.path)
      } else {
        onSelect?.(current.node.item)
      }
      return
    }
    if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey && event.key !== ' ') {
      const buf = (typeAheadRef.current.buffer + event.key.toLowerCase()).slice(0, 32)
      typeAheadRef.current.buffer = buf
      if (typeAheadRef.current.timer !== null) window.clearTimeout(typeAheadRef.current.timer)
      typeAheadRef.current.timer = window.setTimeout(() => {
        typeAheadRef.current.buffer = ''
        typeAheadRef.current.timer = null
      }, TYPE_AHEAD_MS)
      const start = (idx + 1) % rows.length
      for (let i = 0; i < rows.length; i++) {
        const candidate = rows[(start + i) % rows.length]
        if (!candidate) continue
        const name = candidate.node.name.toLowerCase()
        const label = candidate.node.label.toLowerCase()
        if (name.startsWith(buf) || label.startsWith(buf)) {
          setAndFocus(candidate.node.path)
          break
        }
      }
    }
  }

  const handleContextMenu = (event: ReactMouseEvent, node: TreeNode<T>) => {
    event.preventDefault()
    event.stopPropagation()
    const x = Math.max(0, Math.min(event.clientX, window.innerWidth - 200))
    const y = Math.max(0, Math.min(event.clientY, window.innerHeight - 160))
    setMenu({ x, y, node })
  }

  const isTable = columns !== undefined && columns.length > 0
  const canSortSize = Boolean(getBytes) && Boolean(columns?.some((c) => c.key === 'size'))
  const canSort = Boolean(defaultSort) || canSortSize
  const toggleSort = (field: 'name' | 'size') => {
    setSort((prev) => {
      if (prev?.field === field) return { field, dir: prev.dir === 'asc' ? 'desc' : 'asc' }
      return { field, dir: field === 'size' ? 'desc' : 'asc' }
    })
  }
  const sortArrow = (field: 'name' | 'size') =>
    sort?.field === field ? (sort.dir === 'desc' ? ' ↓' : ' ↑') : ''
  const resolvedGrid = isTable
    ? (gridTemplateColumns ?? `minmax(0,1fr) ${columns.map(() => 'auto').join(' ')}`)
    : undefined

  const menuItemClass =
    'flex w-full items-center gap-2 rounded-xs px-2.5 py-1.5 text-left text-xs text-ink hover:bg-raised'

  return (
    <div className="flex min-w-0 flex-col gap-2" onKeyDown={handleContainerKeyDown}>
      <div className="flex flex-wrap items-center gap-1.5">
        {searchPlaceholder !== undefined ? (
          <input
            ref={searchRef}
            type="search"
            className={`${INPUT} min-w-0 flex-1 py-1 text-xs`}
            aria-label={searchAriaLabel}
            placeholder={searchPlaceholder}
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        ) : null}
        {toolbar}
        <div className="ml-auto flex shrink-0 items-center gap-0.5">
          <button
            type="button"
            className={`${BUTTON_GHOST} h-6 w-6 px-0`}
            title="Tout déplier"
            aria-label="Tout déplier"
            onClick={expandAll}
            disabled={searchActive}
          >
            <ExpandAllIcon />
          </button>
          <button
            type="button"
            className={`${BUTTON_GHOST} h-6 w-6 px-0`}
            title="Tout replier"
            aria-label="Tout replier"
            onClick={collapseAll}
            disabled={searchActive}
          >
            <CollapseAllIcon />
          </button>
        </div>
      </div>

      <div className="overflow-x-auto rounded-sm border border-line bg-panel">
        <div className={`${maxHeightClass} min-w-0 overflow-y-auto`}>
          {isTable ? (
            <div
              className="sticky top-0 z-10 grid items-center gap-2 border-b border-line bg-panel px-2 py-1 text-[10px] font-semibold uppercase tracking-wider text-ink-faint"
              style={{ gridTemplateColumns: resolvedGrid }}
            >
              {canSort ? (
                <button
                  type="button"
                  className="flex items-center gap-0.5 text-left uppercase tracking-wider hover:text-ink"
                  onClick={() => toggleSort('name')}
                >
                  {primaryHeader}{sortArrow('name')}
                </button>
              ) : (
                <span>{primaryHeader}</span>
              )}
              {columns.map((col) =>
                col.key === 'size' && canSortSize ? (
                  <button
                    key={col.key}
                    type="button"
                    className={`uppercase tracking-wider hover:text-ink ${col.headerClassName ?? ''}`}
                    onClick={() => toggleSort('size')}
                  >
                    {col.label}{sortArrow('size')}
                  </button>
                ) : (
                  <span key={col.key} className={col.headerClassName}>
                    {col.label}
                  </span>
                ),
              )}
            </div>
          ) : null}

          {rows.length === 0 ? (
            <p className="px-3 py-4 text-xs text-ink-muted">
              {searchActive ? 'Aucun résultat' : emptyMessage}
            </p>
          ) : (
            <div
              role="tree"
              aria-label={ariaLabel}
              className="relative py-1"
              onFocus={() => {
                wasFocusInTreeRef.current = true
              }}
              onBlur={(event) => {
                if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
                  wasFocusInTreeRef.current = false
                }
              }}
            >
              {rows.map(({ node, depth, isOpen }) => {
                const isSelected = node.kind === 'file' && node.path === normSelected
                const isFocused = node.path === activeFocusPath
                const indentLeft = depth * INDENT_PX + 8
                const rowContent = (
                  <span
                    className="relative flex min-w-0 flex-1 items-center gap-1.5"
                    style={{ paddingLeft: indentLeft }}
                  >
                    {Array.from({ length: depth }).map((_, i) => (
                      <span
                        key={i}
                        aria-hidden="true"
                        className="pointer-events-none absolute top-0 bottom-0 w-px bg-line/60"
                        style={{ left: i * INDENT_PX + 13 }}
                      />
                    ))}
                    {node.kind === 'folder' ? (
                      <span className="flex w-3 shrink-0 items-center justify-center">
                        <ChevronIcon open={isOpen} />
                      </span>
                    ) : (
                      <span className="w-3 shrink-0" />
                    )}
                    {node.kind === 'folder' ? <FolderIcon open={isOpen} /> : <FileIcon />}
                    <span
                      className={`min-w-0 truncate ${node.kind === 'file' ? 'font-mono text-[11px] text-ink-muted' : node.label.includes('/') ? 'font-mono text-[11px] text-ink-soft' : 'text-xs text-ink-soft'}`}
                    >
                      <Highlighted text={node.label} query={search} />
                    </span>
                    {node.kind === 'folder' ? (
                      <span className="ml-auto shrink-0 rounded-card border border-line px-1.5 text-[10px] text-ink-faint tabular-nums">
                        {node.fileCount}
                      </span>
                    ) : renderBadges ? (
                      <span className="ml-auto flex shrink-0 items-center gap-1">
                        {renderBadges(node.item)}
                      </span>
                    ) : null}
                  </span>
                )

                return (
                  <div
                    key={`${node.kind}:${node.path}`}
                    ref={(el) => {
                      if (el) rowRefs.current.set(node.path, el)
                      else rowRefs.current.delete(node.path)
                    }}
                    role="treeitem"
                    aria-level={depth + 1}
                    aria-expanded={node.kind === 'folder' ? isOpen : undefined}
                    aria-selected={isSelected}
                    aria-current={isSelected || undefined}
                    tabIndex={isFocused ? 0 : -1}
                    title={node.path}
                    data-tree-path={node.path}
                    className={`relative flex items-center gap-2 pr-2 text-xs select-none transition-colors hover:bg-raised/70 ${isTable ? 'grid min-h-[24px] py-0.5' : 'min-h-[26px] py-0.5'} ${onSelect || node.kind === 'folder' ? 'cursor-pointer' : ''} ${isSelected ? 'bg-accent-soft text-ink shadow-[inset_2px_0_0_var(--color-accent)]' : 'text-ink-soft'}`}
                    style={isTable ? { gridTemplateColumns: resolvedGrid } : undefined}
                    onClick={() => {
                      setFocusPath(node.path)
                      if (node.kind === 'folder') {
                        if (!searchActive) toggleFolder(node.path)
                      } else {
                        onSelect?.(node.item)
                      }
                    }}
                    onContextMenu={(event) => handleContextMenu(event, node)}
                  >
                    {rowContent}
                    {isTable ? (
                      <>
                        {columns.map((col) => (
                          <div key={col.key} className={col.className}>
                            {node.kind === 'folder'
                              ? (col.renderFolder?.(node) ?? null)
                              : col.renderFile(node.item)}
                          </div>
                        ))}
                      </>
                    ) : null}
                  </div>
                )
              })}
            </div>
          )}
        </div>
      </div>

      {menu ? (
        <div
          role="menu"
          style={{ position: 'fixed', left: menu.x, top: menu.y, zIndex: 50, boxShadow: 'var(--shadow-popover)' }}
          className="min-w-44 rounded-sm border border-line-strong bg-card p-1"
          onPointerDown={(event) => event.stopPropagation()}
        >
          <button
            type="button"
            role="menuitem"
            className={menuItemClass}
            onClick={() => {
              void copyText(menu.node.path).then((ok) => showToast(ok ? 'Chemin copié' : 'Copie impossible'))
              setMenu(null)
            }}
          >
            Copier le chemin
          </button>
          <button
            type="button"
            role="menuitem"
            className={menuItemClass}
            onClick={() => {
              void copyText(menu.node.name).then((ok) => showToast(ok ? 'Nom copié' : 'Copie impossible'))
              setMenu(null)
            }}
          >
            Copier le nom
          </button>
          {menu.node.kind === 'folder' ? (
            <>
              <div className="my-1 h-px bg-line" />
              <button
                type="button"
                role="menuitem"
                className={menuItemClass}
                onClick={() => {
                  expandSubtree(menu.node as TreeFolderNode<T>)
                  setMenu(null)
                }}
              >
                Déplier tout
              </button>
              <button
                type="button"
                role="menuitem"
                className={menuItemClass}
                onClick={() => {
                  collapseSubtree(menu.node as TreeFolderNode<T>)
                  setMenu(null)
                }}
              >
                Replier tout ce dossier
              </button>
            </>
          ) : null}
          {IS_DESK && projectPath ? (
            <>
              <div className="my-1 h-px bg-line" />
              <button
                type="button"
                role="menuitem"
                className={menuItemClass}
                onClick={() => {
                  void revealInExplorer(joinProjectPath(projectPath, menu.node.path))
                  setMenu(null)
                }}
              >
                Afficher dans l'Explorateur
              </button>
            </>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}
