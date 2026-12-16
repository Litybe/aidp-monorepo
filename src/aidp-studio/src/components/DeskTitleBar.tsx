import { useEffect, useState, type ReactNode } from 'react'
import { IS_DESK } from '../api/base'
import { deskWindow } from '../desk/native'

const BUTTON = 'grid h-full w-11 place-items-center text-ink-muted transition-colors hover:bg-raised hover:text-ink'

/** Title bar of the Desk window (native decorations are off): theme colours, draggable, minimise / maximise / close. */
export function DeskTitleBar() {
  const [maximized, setMaximized] = useState(false)
  useEffect(() => {
    const win = deskWindow()
    if (!win) return
    let off: (() => void) | undefined
    const sync = () => void win.isMaximized().then(setMaximized, () => undefined)
    sync()
    void win.onResized(sync).then((fn) => (off = fn), () => undefined)
    return () => off?.()
  }, [])
  const win = deskWindow()
  return (
    <div data-tauri-drag-region onDoubleClick={() => void win?.toggleMaximize()} className="flex h-8 shrink-0 select-none items-center border-b border-line bg-panel pl-2.5" role="toolbar" aria-label="Barre de titre">
      <img src={`${import.meta.env.BASE_URL}favicon.svg`} alt="" width={14} height={14} aria-hidden="true" className="pointer-events-none mr-2 [image-rendering:pixelated]" />
      <span data-tauri-drag-region className="pointer-events-none font-pixel text-xs tracking-[0.04em] text-ink-muted">AIDP Desk</span>
      <span data-tauri-drag-region className="flex-1 self-stretch" />
      <button type="button" aria-label="Réduire" title="Réduire" className={BUTTON} onClick={() => void win?.minimize()}>
        <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor" strokeWidth="1" /></svg>
      </button>
      <button type="button" aria-label={maximized ? 'Restaurer' : 'Agrandir'} title={maximized ? 'Restaurer' : 'Agrandir'} className={BUTTON} onClick={() => void win?.toggleMaximize()}>
        {maximized ? (
          <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor"><path d="M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z" /></svg>
        ) : (
          <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor"><path d="M.5.5h9v9h-9z" /></svg>
        )}
      </button>
      <button type="button" aria-label="Fermer" title="Fermer" className={`${BUTTON} hover:!bg-[#e81123] hover:!text-white`} onClick={() => void win?.close()}>
        <svg aria-hidden="true" width="10" height="10" viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" strokeWidth="1" /></svg>
      </button>
    </div>
  )
}

/** Desk only: stacks the title bar above the app; the app keeps the rest of the height. Elsewhere a pass-through. */
export function DeskFrame({ children }: { children: ReactNode }) {
  if (!IS_DESK) return children
  return (
    <div className="flex h-dvh flex-col">
      <DeskTitleBar />
      <div className="min-h-0 flex-1 [&>*]:h-full!">{children}</div>
    </div>
  )
}
