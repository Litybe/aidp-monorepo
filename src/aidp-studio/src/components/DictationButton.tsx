import { BUTTON, SBTN_ICON } from './ui/classes'
import { Icon } from './ui/Icon'
import { useDictation } from './useDictation'

/** Mic toggle for a textarea (`compact`: the 32 px icon button of the conversation composer): live preview next to it, each final transcript passed to `onAppend` (callers append with a functional setState); renders nothing when unsupported. */
export function DictationButton({ onAppend, compact = false }: { onAppend: (text: string) => void; compact?: boolean }) {
  const { supported, recording, interim, error, toggle } = useDictation(onAppend)
  if (!supported) return null
  return (
    <>
      <button
        type="button"
        aria-label="Dicter"
        aria-pressed={recording}
        title="Dicter"
        className={`${compact ? `${SBTN_ICON} max-md:size-10 max-md:rounded-full max-md:bg-raised` : `${BUTTON} size-11 shrink-0 px-0`} ${recording ? 'animate-pulse border-rose-500 text-rose-400' : ''}`}
        onClick={toggle}
      >
        <Icon name={recording ? 'stop' : 'mic'} size={compact ? 16 : 20} />
      </button>
      {interim || error ? (
        <span className={`basis-full text-xs ${error ? 'text-amber-300' : 'text-ink-faint'}`} role="status">
          {error ?? interim}
        </span>
      ) : null}
    </>
  )
}
