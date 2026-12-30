import { useDeferredValue, useMemo, useState } from 'react'
import type { CiPlatformProgress } from '../../../api/generated/CiPlatformProgress'
import type { CiTestProgress } from '../../../api/generated/CiTestProgress'
import type { CiTestStatus } from '../../../api/generated/CiTestStatus'
import type { CiTestsReport } from '../../../api/generated/CiTestsReport'
import { CopyButton } from '../../../components/CopyButton'
import { StatusIcon } from '../../../components/StatusIcon'
import { Button } from '../../../components/ui/Button'
import { CARD, H3 } from '../../../components/ui/classes'
import { EmptyState } from '../../../components/ui/EmptyState'
import { TextInput } from '../../../components/ui/Fields'
import { Icon } from '../../../components/ui/Icon'
import { Segmented } from '../../../components/ui/Segmented'
import { formatDurationMs } from '../../../lib/format'
import { safeUrl } from '../../../lib/safeUrl'
import type { IconStatus } from '../../../lib/status'
import { useTicker } from '../../../realtime/context'
import { type CiFilter, type CiGroup, ciCounts, ciGroups, className, isCiRunning, methodName, secondsLeft } from './ciModel'

/** Rendering bounds: a run has thousands of tests. */
const GROUP_PAGE = 30
const TEST_PAGE = 50
const FAILURE_PAGE = 20

const TEST_ICON: Record<CiTestStatus, IconStatus> = { pending: 'pending', running: 'running', passed: 'success', failed: 'failure', skipped: 'skipped' }
const FILTERS = [['all', 'Tous'], ['failed', 'KO'], ['passed', 'OK'], ['todo', 'À jouer']] as const
/** PlayMode first: it is the long one. */
const byPlatform = (platforms: readonly CiPlatformProgress[]) => [...platforms].sort((a, b) => b.platform.localeCompare(a.platform))

const seconds = (value: number) => formatDurationMs(Math.max(0, Math.round(value)) * 1000)

function Head({ report, running, fetchedAt }: { report: CiTestsReport; running: boolean; fetchedAt: number }) {
  const { run, platforms } = report
  const { failed } = ciCounts(platforms)
  const now = useTicker((tick) => (running ? tick : 0))
  const elapsed = ((running ? Math.max(now, fetchedAt) : Date.parse(run.updatedAt)) - Date.parse(run.startedAt)) / 1000
  const left = running ? secondsLeft(platforms, Math.max(0, now - fetchedAt) / 1000) : null
  const url = safeUrl(run.url)
  const current = platforms.find((platform) => !platform.finished && platform.current)?.platform
  const [status, title]: [IconStatus, string] =
    run.state === 'interrupted'
      ? ['skipped', 'Run interrompu']
      : running
        ? ['running', current ? `Tests ${current} en cours` : 'Tests en cours']
        : failed
          ? ['failure', `CI en échec — ${failed} KO`]
          : ['success', 'CI verte']
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
      <p className="flex min-w-0 flex-1 basis-48 items-center gap-2 font-semibold text-ink">
        <StatusIcon status={status} />
        {title}
      </p>
      <span className="text-xs text-ink-muted tabular-nums">
        {seconds(elapsed)}
        {left === null ? '' : ` · environ ${Math.max(1, Math.ceil(left / 60))} min restantes`}
      </span>
      {url ? (
        <a href={url} target="_blank" rel="noreferrer noopener" className="inline-flex items-center gap-1 text-xs text-accent hover:underline">
          <Icon name="github" size={12} />
          GitHub
        </a>
      ) : null}
    </div>
  )
}

function PlatformBar({ platform }: { platform: CiPlatformProgress }) {
  const { done, total, passed, failed, skipped } = ciCounts([platform])
  const width = (count: number) => `${total ? (100 * count) / total : 0}%`
  return (
    <div className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-1 text-xs sm:grid-cols-[6rem_minmax(0,1fr)_8rem]">
      <span className="font-semibold text-ink">{platform.platform}</span>
      <div
        role="progressbar"
        aria-label={platform.platform}
        aria-valuemin={0}
        aria-valuenow={done}
        aria-valuemax={total}
        className="order-last col-span-2 flex h-2 overflow-hidden rounded-xs bg-raised sm:order-none sm:col-span-1"
      >
        <span className="bg-ok" style={{ width: width(passed) }} />
        <span className="bg-err" style={{ width: width(failed), minWidth: failed ? 4 : 0 }} />
        <span className="bg-line-strong" style={{ width: width(skipped) }} />
      </div>
      <span className="text-right text-ink-muted tabular-nums">
        <b className="text-ink">{done}</b> / {total}
      </span>
    </div>
  )
}

function Current({ platform }: { platform: CiPlatformProgress }) {
  const test = platform.current
  const elapsed = useTicker((now) => (test ? Math.max(0, Math.round((now - Date.parse(test.startedAt)) / 1000)) : 0))
  if (!test) return null
  const known = platform.tests.find((entry) => entry.name === test.name)
  return (
    <p className="flex items-center gap-2 border-t border-line pt-2 text-xs text-ink-soft">
      <StatusIcon status="running" />
      <span className="text-ink-muted">En cours :</span>
      <span className="min-w-0 flex-1 truncate font-mono">{known ? `${className(known.group)} · ${methodName(known)}` : test.name}</span>
      <span className="text-ink-muted tabular-nums">{seconds(elapsed)}</span>
    </p>
  )
}

function Failures({ tests }: { tests: readonly CiTestProgress[] }) {
  const [limit, setLimit] = useState(FAILURE_PAGE)
  if (tests.length === 0) return null
  return (
    <section aria-label="Échecs" className="space-y-2">
      <h3 className={H3}>{`Échecs (${tests.length})`}</h3>
      {tests.slice(0, limit).map((test) => (
        <article key={test.name} className="rounded-card border border-err bg-card p-3">
          <div className="flex items-start gap-2">
            <StatusIcon status="failure" className="mt-0.5" />
            <p className="min-w-0 flex-1 font-mono text-xs font-semibold wrap-anywhere text-ink">{`${className(test.group)} · ${methodName(test)}`}</p>
            <CopyButton text={[test.name, test.message, test.stack].filter(Boolean).join('\n')} />
          </div>
          {test.message || test.stack ? (
            <pre className="mt-2 max-h-48 overflow-auto rounded-sm bg-canvas p-2 font-mono text-xs whitespace-pre-wrap wrap-anywhere text-ink-soft">
              {[test.message, test.stack].filter(Boolean).join('\n')}
            </pre>
          ) : null}
        </article>
      ))}
      {tests.length > limit ? <Button onClick={() => setLimit(limit + FAILURE_PAGE)}>{`Afficher plus (${tests.length - limit} échecs)`}</Button> : null}
    </section>
  )
}

function Group({ group }: { group: CiGroup }) {
  const [open, setOpen] = useState(false)
  const [limit, setLimit] = useState(TEST_PAGE)
  const status: IconStatus = group.failed ? 'failure' : group.running ? 'running' : group.done === group.tests.length ? 'success' : 'pending'
  return (
    <li className="border-t border-line">
      <Button variant="bare" aria-expanded={open} onClick={() => setOpen(!open)} className="flex min-h-10 w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-raised">
        <Icon name={open ? 'chevronDown' : 'chevronRight'} size={12} className="text-ink-faint" />
        <StatusIcon status={status} />
        <span className="min-w-0 flex-1 truncate font-mono text-xs text-ink" title={group.name}>
          {group.name}
        </span>
        {group.failed ? <span className="text-xs text-err tabular-nums">{`${group.failed} KO`}</span> : null}
        <span className="text-xs text-ink-muted tabular-nums">{`${group.done}/${group.tests.length}`}</span>
      </Button>
      {open ? (
        <ul className="pb-1">
          {group.shown.slice(0, limit).map((test) => (
            <li key={test.name} className="flex items-center gap-2 py-0.5 pr-3 pl-8 text-xs">
              <StatusIcon status={TEST_ICON[test.status]} size={12} />
              <span className="min-w-0 truncate font-mono text-ink-soft" title={test.name}>
                {methodName(test)}
              </span>
              {test.flaky ? <span className="text-warn">instable</span> : null}
            </li>
          ))}
          {group.shown.length > limit ? (
            <li className="py-1 pl-8">
              <Button size="sm" onClick={() => setLimit(limit + TEST_PAGE)}>{`Afficher plus (${group.shown.length - limit} tests)`}</Button>
            </li>
          ) : null}
        </ul>
      ) : null}
    </li>
  )
}

function PlatformList({ platform, filter, search }: { platform: CiPlatformProgress; filter: CiFilter; search: string }) {
  const [limit, setLimit] = useState(GROUP_PAGE)
  const groups = useMemo(() => ciGroups(platform.tests, filter, search), [platform.tests, filter, search])
  if (groups.length === 0) return null
  return (
    <section aria-label={`Tests ${platform.platform}`}>
      <h3 className={`border-t border-line px-3 pt-3 pb-1 ${H3}`}>{platform.platform}</h3>
      <ul>
        {groups.slice(0, limit).map((group) => (
          <Group key={group.name} group={group} />
        ))}
      </ul>
      {groups.length > limit ? (
        <div className="border-t border-line px-3 py-2">
          <Button size="sm" onClick={() => setLimit(limit + GROUP_PAGE)}>{`Afficher plus (${groups.length - limit} classes)`}</Button>
        </div>
      ) : null}
    </section>
  )
}

function TestList({ platforms }: { platforms: readonly CiPlatformProgress[] }) {
  const [filter, setFilter] = useState<CiFilter>('all')
  const [search, setSearch] = useState('')
  const deferred = useDeferredValue(search)
  const empty = platforms.every((platform) => ciGroups(platform.tests, filter, deferred).length === 0)
  return (
    <div className="overflow-hidden rounded-card border border-line bg-card">
      <div className="flex flex-wrap items-center gap-2 p-3">
        <Segmented label="Filtrer les tests" choices={FILTERS} value={filter} onChange={setFilter} className="shrink-0 whitespace-nowrap" />
        <TextInput type="search" aria-label="Chercher un test" placeholder="Chercher un test ou une classe" value={search} onChange={(event) => setSearch(event.target.value)} className="min-w-0 flex-1 basis-40" />
      </div>
      {platforms.map((platform) => (
        <PlatformList key={platform.platform} platform={platform} filter={filter} search={deferred} />
      ))}
      {empty ? <p className="border-t border-line p-3 text-xs text-ink-faint">Aucun test ne correspond.</p> : null}
    </div>
  )
}

export function CiTab({ report, atCiStep, fetchedAt }: { report: CiTestsReport | null; atCiStep: boolean; fetchedAt: number }) {
  if (!report) {
    return atCiStep ? <EmptyState icon="clock" title="En attente du démarrage des tests" /> : <EmptyState title="Aucun run de tests CI pour cette issue." />
  }
  const running = isCiRunning(report, atCiStep)
  const platforms = byPlatform(report.platforms)
  const { passed, failed, skipped, remaining } = ciCounts(platforms)
  return (
    <div className="min-w-0 space-y-3">
      <div className={`${CARD} space-y-3`}>
        <Head report={report} running={running} fetchedAt={fetchedAt} />
        {[...platforms].reverse().map((platform) => (
          <PlatformBar key={platform.platform} platform={platform} />
        ))}
        <p className="flex flex-wrap gap-x-3 text-xs tabular-nums">
          <span className="text-ok">{`${passed} OK`}</span>
          <span className={failed ? 'text-err' : 'text-ink-muted'}>{`${failed} KO`}</span>
          <span className="text-ink-muted">{`${skipped} ignorés`}</span>
          <span className="text-ink-muted">{`${remaining} restants`}</span>
        </p>
        {running ? platforms.map((platform) => <Current key={platform.platform} platform={platform} />) : null}
      </div>
      <Failures tests={platforms.flatMap((platform) => platform.tests.filter((test) => test.status === 'failed'))} />
      <TestList platforms={platforms} />
    </div>
  )
}
