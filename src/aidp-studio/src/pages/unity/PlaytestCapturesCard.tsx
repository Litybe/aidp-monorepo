import { Async } from '../../components/Async'
import { CaptureGrid } from '../../components/CaptureGrid'
import { useActiveProjectParam } from '../../components/ProjectSelector'
import { CARD, H2 } from '../../components/ui/classes'
import { orderCaptures } from '../../lib/captures'
import { unityCaptureUrl, useUnityCaptures } from './queries'

/** Captures and GIF written by the latest playtest in `<projet>/.aidp/playtest/results/<id>/`. */
export function PlaytestCapturesCard() {
  const query = useUnityCaptures()
  const { project } = useActiveProjectParam()
  return (
    <section className={CARD} aria-label="Captures du dernier playtest">
      <h2 className={H2}>Captures du dernier playtest</h2>
      <Async query={query} what="Captures du playtest">
        {(captures) => {
          const items = orderCaptures(captures.files).map((file) => ({
            key: file.path,
            src: unityCaptureUrl(project, file.path),
            path: file.path,
            kind: file.kind,
          }))
          if (items.length === 0) {
            return <p className="text-ink-muted">{captures.id ? `Le playtest ${captures.id} n'a pas laissé de capture.` : 'Aucun playtest enregistré.'}</p>
          }
          return (
            <div className="space-y-2">
              <p className="text-xs text-ink-muted">
                {captures.id} · {captures.passed === false ? 'échoué' : 'réussi'}
              </p>
              <CaptureGrid items={items} />
            </div>
          )
        }}
      </Async>
    </section>
  )
}
