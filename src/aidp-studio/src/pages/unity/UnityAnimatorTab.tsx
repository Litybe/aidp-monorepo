import { useMemo, useState } from 'react'
import { Async } from '../../components/Async'
import { BUTTON, CARD, H2, INPUT } from '../../components/ui/classes'
import { borderPoint, conditionLabel, fitBounds, graphRects, initialValues, settle } from './animatorSim'
import type { SimValues } from './animatorSim'
import { AgentRefActions } from './AgentRefActions'
import type { AnimatorDetail, AnimatorLayer, AnimatorState, AnimatorSummary, AnimatorTransition } from './inspectTypes'
import { useUnityAnimator, useUnityAnimators } from './queries'

const VIEW_W = 640
const VIEW_H = 400
const ANY = 'any'

type Pick = { kind: 'state'; id: string } | { kind: 'transition'; id: string } | null

function stateFill(state: AnimatorState | null, active: boolean): string {
  if (active) return '#16a34a'
  if (!state) return '#0e7490'
  if (state.is_default) return '#15803d'
  if (state.is_orphan) return '#b45309'
  return '#3f3f46'
}

function Graph({ layer, current, pick, onPick }: { layer: AnimatorLayer; current: string; pick: Pick; onPick: (pick: Pick) => void }) {
  const rects = useMemo(() => graphRects(layer), [layer])
  const fit = useMemo(() => fitBounds([...rects.values()], VIEW_W, VIEW_H, 24), [rects])
  const edges: AnimatorTransition[] = [...layer.any_state_transitions.map((t) => ({ ...t, src_state: ANY })), ...layer.states.flatMap((s) => s.transitions)]
  const px = (v: number, axis: 'x' | 'y') => v * fit.scale + (axis === 'x' ? fit.ox : fit.oy)
  return (
    <svg viewBox={`0 0 ${VIEW_W} ${VIEW_H}`} role="img" aria-label="Graphe de l'animator" className="w-full rounded border border-line bg-raised">
      <defs>
        <marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
          <path d="M0 0 L10 5 L0 10 z" fill="#a1a1aa" />
        </marker>
      </defs>
      {edges.map((t) => {
        const from = rects.get(t.src_state ?? '')
        const to = t.dst_state ? rects.get(t.dst_state) : undefined
        if (!from || !to) return null
        const a = borderPoint(from, { x: to.x + to.w / 2, y: to.y + to.h / 2 })
        const b = borderPoint(to, { x: from.x + from.w / 2, y: from.y + from.h / 2 })
        const chosen = pick?.kind === 'transition' && pick.id === t.file_id
        return (
          <g key={`${t.src_state}:${t.file_id}`} onClick={() => onPick({ kind: 'transition', id: t.file_id })} className="cursor-pointer">
            <line x1={px(a.x, 'x')} y1={px(a.y, 'y')} x2={px(b.x, 'x')} y2={px(b.y, 'y')} stroke="transparent" strokeWidth="10" />
            <line x1={px(a.x, 'x')} y1={px(a.y, 'y')} x2={px(b.x, 'x')} y2={px(b.y, 'y')} stroke={chosen ? '#facc15' : '#a1a1aa'} strokeWidth={chosen ? 2.5 : 1.2} markerEnd="url(#arrow)" />
          </g>
        )
      })}
      {[...rects.entries()].map(([id, rect]) => {
        const state = layer.states.find((s) => s.file_id === id) ?? null
        const active = id === current
        const chosen = pick?.kind === 'state' && pick.id === id
        return (
          <g key={id} onClick={() => onPick(id === ANY ? null : { kind: 'state', id })} className="cursor-pointer" style={active ? { filter: 'drop-shadow(0 0 6px #4ade80)' } : undefined}>
            <rect x={px(rect.x, 'x')} y={px(rect.y, 'y')} width={rect.w * fit.scale} height={rect.h * fit.scale} rx="6" fill={stateFill(state, active)} stroke={chosen ? '#facc15' : state?.missing_motion ? '#ef4444' : '#71717a'} strokeWidth={chosen || state?.missing_motion ? 2.5 : 1} />
            <text x={px(rect.x, 'x') + (rect.w * fit.scale) / 2} y={px(rect.y, 'y') + (rect.h * fit.scale) / 2 + 4} textAnchor="middle" fontSize="11" fill="#fafafa">
              {state ? state.name : 'AnyState'}
            </text>
          </g>
        )
      })}
    </svg>
  )
}

function useSim(detail: AnimatorDetail, layer: AnimatorLayer) {
  const start = layer.default_state ?? layer.states[0]?.file_id ?? ''
  const [values, setValues] = useState<SimValues>(() => initialValues(detail.parameters))
  const [current, setCurrent] = useState(start)
  const [walked, setWalked] = useState<string[]>([])
  const apply = (next: SimValues, elapsed = false) => {
    const result = settle(layer, detail.parameters, next, current, elapsed)
    setValues(result.values)
    setCurrent(result.state)
    setWalked(result.walked)
  }
  const reset = () => {
    setValues(initialValues(detail.parameters))
    setCurrent(start)
    setWalked([])
  }
  return { values, current, walked, apply, reset }
}

function SimPanel({ detail, layer, sim }: { detail: AnimatorDetail; layer: AnimatorLayer; sim: ReturnType<typeof useSim> }) {
  const name = (id: string) => layer.states.find((s) => s.file_id === id)?.name ?? id
  return (
    <section className={`${CARD} flex flex-col gap-2`} aria-label="Simulateur">
      <h2 className={H2}>Simulateur</h2>
      <p className="text-xs" role="status">
        État actif : <strong>{name(sim.current)}</strong>
        {sim.walked.length > 0 ? <span className="text-ink-muted"> (via {sim.walked.map(name).join(' → ')})</span> : null}
      </p>
      {detail.parameters.length === 0 ? <p className="text-xs text-ink-muted">Aucun paramètre.</p> : null}
      <ul className="flex flex-col gap-1">
        {detail.parameters.map((p) => (
          <li key={p.name} className="flex items-center gap-2 text-xs">
            <span className="w-32 shrink-0 break-all font-mono">{p.name}</span>
            <span className="w-12 text-ink-muted">{p.kind}</span>
            {p.kind === 'bool' ? <input type="checkbox" aria-label={p.name} checked={Boolean(sim.values[p.name])} onChange={(e) => sim.apply({ ...sim.values, [p.name]: e.target.checked })} /> : null}
            {p.kind === 'float' || p.kind === 'int' ? (
              <input
                type="number"
                aria-label={p.name}
                className={`${INPUT} w-24 py-0.5`}
                step={p.kind === 'int' ? 1 : 0.1}
                value={Number(sim.values[p.name] ?? 0)}
                onChange={(e) => sim.apply({ ...sim.values, [p.name]: Number(e.target.value) })}
              />
            ) : null}
            {p.kind === 'trigger' ? (
              <>
                <button type="button" className={`${BUTTON} px-2 py-0.5`} onClick={() => sim.apply({ ...sim.values, [p.name]: true })}>
                  Fire
                </button>
                {sim.values[p.name] ? <span className="text-amber-500">armé</span> : null}
              </>
            ) : null}
          </li>
        ))}
      </ul>
      <div className="flex gap-2">
        <button type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} onClick={() => sim.apply(sim.values, true)}>
          Fin de clip
        </button>
        <button type="button" className={`${BUTTON} px-2 py-0.5 text-xs`} onClick={sim.reset}>
          Reset
        </button>
      </div>
    </section>
  )
}

function TransitionLine({ t, names }: { t: AnimatorTransition; names: (id: string | null) => string }) {
  return (
    <li className="text-xs">
      {t.src_state === null || t.src_state === ANY ? 'AnyState' : names(t.src_state)} → {t.is_exit ? 'Exit' : names(t.dst_state)}
      <span className="block font-mono text-ink-muted">
        {t.conditions.length > 0 ? t.conditions.map(conditionLabel).join(' && ') : 'aucune condition'}
        {t.has_exit_time ? ` · exit ${t.exit_time}` : ''} · {t.duration}s
      </span>
    </li>
  )
}

function Details({ detail, layer, pick }: { detail: AnimatorDetail; layer: AnimatorLayer; pick: Pick }) {
  const names = (id: string | null) => layer.states.find((s) => s.file_id === id)?.name ?? id ?? '?'
  const state = pick?.kind === 'state' ? layer.states.find((s) => s.file_id === pick.id) : undefined
  const all = [...layer.any_state_transitions, ...layer.states.flatMap((s) => s.transitions)]
  const transition = pick?.kind === 'transition' ? all.find((t) => t.file_id === pick.id) : undefined
  return (
    <section className={`${CARD} flex flex-col gap-2`} aria-label="Détails animator">
      <h2 className={H2}>Détails</h2>
      {state ? (
        <>
          <p className="flex flex-wrap items-center gap-2 text-sm">
            <strong>{state.name}</strong>
            <AgentRefActions reference={{ path: detail.path, guid: detail.guid, detail: `state ${state.name} (${state.file_id}) du controller ${detail.name}`, command: `aidp unity animator --project . --path ${detail.path}` }} />
          </p>
          <p className="break-all font-mono text-xs">{state.motion_path ?? (state.missing_motion ? 'motion introuvable' : 'blend tree')}</p>
          <p className="text-xs text-ink-muted">vitesse {state.speed}</p>
          <ul className="flex flex-col gap-1">{state.transitions.map((t) => <TransitionLine key={t.file_id} t={t} names={names} />)}</ul>
        </>
      ) : null}
      {transition ? <ul><TransitionLine t={transition} names={names} /></ul> : null}
      {!state && !transition ? <p className="text-xs text-ink-muted">Clique un état ou une flèche.</p> : null}
      <h3 className="text-xs font-semibold">Issues ({detail.issues.length})</h3>
      <ul className="flex max-h-48 flex-col gap-0.5 overflow-auto text-xs">
        {detail.issues.map((issue, i) => (
          <li key={i} className={issue.kind === 'dead_end_state' ? 'text-ink-muted' : issue.kind === 'orphan_state' ? 'text-amber-500' : 'text-err'}>
            {issue.kind} · {issue.layer}{issue.state ? ` / ${issue.state}` : ''} · {issue.message}
          </li>
        ))}
      </ul>
    </section>
  )
}

function LayerView({ detail, layer }: { detail: AnimatorDetail; layer: AnimatorLayer }) {
  const [pick, setPick] = useState<Pick>(null)
  const sim = useSim(detail, layer)
  return (
    <div className="grid gap-4 @5xl:grid-cols-[2fr_1fr]">
      <div className="flex flex-col gap-3">
        <Graph layer={layer} current={sim.current} pick={pick} onPick={setPick} />
        <SimPanel detail={detail} layer={layer} sim={sim} />
      </div>
      <Details detail={detail} layer={layer} pick={pick} />
    </div>
  )
}

/** One animator controller: state graph, simulator and details (also a chat card). */
export function UnityAnimatorDetail({ path }: { path: string }) {
  const query = useUnityAnimator(path)
  const [layerIndex, setLayerIndex] = useState(0)
  return (
    <Async query={query} what="Animator Unity">
      {(detail) => {
        const layer = detail.layers[layerIndex] ?? detail.layers[0]
        return (
          <section className="flex min-w-0 flex-col gap-3" aria-label={`Animator ${detail.name}`}>
            <div className="flex flex-wrap items-center gap-2">
              <h2 className={H2}>{detail.name || detail.path}</h2>
              <select className={`${INPUT} py-0.5 text-xs`} aria-label="Layer" value={layerIndex} onChange={(e) => setLayerIndex(Number(e.target.value))}>
                {detail.layers.map((l, i) => (
                  <option key={l.name} value={i}>{l.name}</option>
                ))}
              </select>
              <AgentRefActions reference={{ path: detail.path, guid: detail.guid, detail: `${detail.issues.length} issue(s)`, command: `aidp unity animator --project . --path ${detail.path}` }} />
            </div>
            {layer ? <LayerView key={`${detail.path}:${layer.name}`} detail={detail} layer={layer} /> : <p className="text-sm text-ink-muted">Aucun layer.</p>}
          </section>
        )
      }}
    </Async>
  )
}

function AnimatorList({ items, selected, onSelect }: { items: AnimatorSummary[]; selected: string | null; onSelect: (path: string) => void }) {
  const [search, setSearch] = useState('')
  const shown = useMemo(() => {
    const needle = search.trim().toLowerCase()
    return items.filter((a) => !needle || a.path.toLowerCase().includes(needle) || a.name.toLowerCase().includes(needle))
  }, [items, search])
  return (
    <section className={CARD} aria-label="Animators">
      <h2 className={H2}>Animators ({shown.length})</h2>
      <input className={`${INPUT} mb-2 w-full`} aria-label="Recherche" placeholder="Rechercher un controller" value={search} onChange={(e) => setSearch(e.target.value)} />
      <ul className="flex max-h-[36rem] flex-col gap-1 overflow-auto">
        {shown.map((a) => (
          <li key={a.path}>
            <button type="button" aria-current={a.path === selected} className="w-full rounded px-1 py-1 text-left hover:bg-raised aria-[current=true]:bg-raised" onClick={() => onSelect(a.path)}>
              <span className="block break-all font-mono text-xs">{a.path}</span>
              <span className="flex flex-wrap gap-2 text-[11px] text-ink-muted">
                <span>{a.state_count} states</span>
                <span>{a.param_count} params</span>
                {a.orphan_state_count > 0 ? <span className="text-amber-500">{a.orphan_state_count} orphelins</span> : null}
                {a.missing_motion_count > 0 ? <span className="text-err">{a.missing_motion_count} motions manquants</span> : null}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  )
}

export function UnityAnimatorTab({ initial = null }: { initial?: string | null }) {
  const query = useUnityAnimators()
  const [selected, setSelected] = useState<string | null>(initial)
  return (
    <Async query={query} what="Animators du projet Unity">
      {(items) => (
        <div className="grid gap-4 @3xl:grid-cols-[1fr_3fr]">
          <AnimatorList items={items} selected={selected} onSelect={setSelected} />
          {selected ? <UnityAnimatorDetail path={selected} /> : <p className="text-sm text-ink-muted">Choisis un animator.</p>}
        </div>
      )}
    </Async>
  )
}
