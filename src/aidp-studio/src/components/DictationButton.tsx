import { BUTTON } from './ui/classes'
import { Icon } from './ui/Icon'
import { useDictation } from './useDictation'

/** Mic toggle for a textarea: live preview next to it, each final transcript passed to `onAppend` (callers append with a functional setState); renders nothing when unsupported. */
export function DictationButton({ onAppend }: { onAppend: (text: string) => void }) {
  const { supported, recording, interim, error, toggle } = useDictation(onAppend)
  if (!supported) return null
  return (
    <>
      <button
        type="button"
        aria-label="Dicter"
        aria-pressed={recording}
        title="Dicter"
        className={`${BUTTON} size-11 shrink-0 px-0 ${recording ? 'animate-pulse border-rose-500 text-rose-400' : ''}`}
        onClick={toggle}
      >
        <Icon name={recording ? 'stop' : 'mic'} size={20} />
      </button>
      {interim || error ? (
        <span className={`basis-full text-xs ${error ? 'text-amber-300' : 'text-ink-faint'}`} role="status">
          {error ?? interim}
        </span>
      ) : null}
    </>
  )
}
