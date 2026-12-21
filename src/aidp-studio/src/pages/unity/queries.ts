import { useState } from 'react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import type { TestMode, TestRunReply } from './testRun'
import { f2Keys } from '../../api/f2Keys'
import { apiGet } from '../../api/client'
import { authFetch } from '../../api/auth'
import type { AnimatorDetail, AnimatorSummary, AnimDetail, AnimSummary, AudioClip, PrefabDetail, PrefabFieldPatch, PrefabPatchResult, PaletteReport, PrefabSummary, ProfilerSnapshot, BuildResponse, ScenesReport, ScriptableTable, ScriptableTypeSummary, SpriteInfo, UnityAssetDeps, UnityHealthReport } from './inspectTypes'
import { apiSend, retryOptional } from '../../api/send'
import type { UnityConsoleResponse } from '../../api/generated/UnityConsoleResponse'
import type { UnityCaptures, UnityStatus } from '../../api/types/unity'
import { apiBase } from '../../api/base'
import { useActiveProjectParam } from '../../components/ProjectSelector'

function projectQuery(project: string | null): string {
  return project ? `?project=${encodeURIComponent(project)}` : ''
}

/** `GET /api/unity/status` (C3). A 404 means the daemon predates P3: the callers show « bientôt disponible ». */
export function useUnityStatus() {
  const { project, ready } = useActiveProjectParam()
  return useQuery({
    queryKey: f2Keys.unityStatus(project),
    queryFn: ({ signal }) => apiGet<UnityStatus>(`/unity/status${projectQuery(project)}`, signal),
    enabled: ready,
    retry: retryOptional,
  })
}

/** `GET /api/unity/playtest/captures`: PNG and GIF of the latest playtest. A 404 means an older daemon. */
export function useUnityCaptures() {
  const { project, ready } = useActiveProjectParam()
  return useQuery({
    queryKey: f2Keys.unityCaptures(project),
    queryFn: ({ signal }) => apiGet<UnityCaptures>(`/unity/playtest/captures${projectQuery(project)}`, signal),
    enabled: ready,
    retry: retryOptional,
  })
}

/** URL of a playtest capture, for `<img src>`; `path` is as the listing gives it. */
export function unityCaptureUrl(project: string | null, path: string): string {
  const encoded = path.split('/').map(encodeURIComponent).join('/')
  return `${apiBase()}/unity/playtest/files/${encoded}${projectQuery(project)}`
}

/** `GET /api/unity/console`: live console entries from compile, heartbeat and Editor.log. */
export function useUnityConsole(level: string) {
  const { project, ready } = useActiveProjectParam()
  const params = new URLSearchParams()
  if (project) params.set('project', project)
  if (level && level !== 'all') params.set('level', level)
  const qs = params.toString()
  return useQuery({
    queryKey: f2Keys.unityConsole(project, level),
    queryFn: ({ signal }) => apiGet<UnityConsoleResponse>(`/unity/console${qs ? `?${qs}` : ''}`, signal),
    enabled: ready,
    retry: retryOptional,
  })
}

/** `POST /api/unity/lock/release`: frees an orphan lock. */
export function useReleaseLock() {
  const { project } = useActiveProjectParam()
  const client = useQueryClient()
  return useMutation({
    mutationFn: () => apiSend<unknown>('POST', `/unity/lock/release${projectQuery(project)}`),
    onSuccess: () => client.invalidateQueries({ queryKey: f2Keys.unity }),
  })
}

/** `POST /api/unity/tests` (409 when a run holds the editor) then polls `GET /api/unity/tests/result`. */
export function useUnityTestRun() {
  const { project } = useActiveProjectParam()
  const [started, setStarted] = useState<{ id: string; mode: TestMode } | null>(null)
  const start = useMutation({
    mutationFn: (input: { mode: TestMode; filter: string }) =>
      apiSend<{ id: string; mode: TestMode }>('POST', `/unity/tests${projectQuery(project)}`, input),
    onSuccess: (data) => setStarted({ id: data.id, mode: data.mode }),
  })
  const result = useQuery({
    queryKey: ['unity', 'tests', project ?? '', started?.id ?? ''],
    queryFn: ({ signal }) =>
      apiGet<TestRunReply>(
        `/unity/tests/result?id=${started?.id}&mode=${started?.mode}${project ? `&project=${encodeURIComponent(project)}` : ''}`,
        signal,
      ),
    enabled: started !== null,
    // eslint-disable-next-line no-restricted-syntax -- the bridge's result file raises no daemon event
    refetchInterval: (query) => (query.state.data?.pending === false ? false : 3000),
  })
  return { start, result, started }
}

/** `GH-214` becomes `#214`; anything else is kept as is. */
export function ticketLabel(ticketKey: string): string {
  const match = /^GH-(\d+)$/.exec(ticketKey)
  return match ? `#${match[1]}` : ticketKey
}

/** Short text of the top bar: `ouvert, verrou #214`, `ouvert`, `fermé`. */
export function unitySummary(status: UnityStatus): { text: string; tone: 'ok' | 'muted' } {
  if (!status.editor.running) return { text: 'fermé', tone: 'muted' }
  const holder = status.lock.held ? status.lock.holder : null
  if (holder) return { text: `ouvert, verrou ${ticketLabel(holder.ticketKey)}`, tone: 'ok' }
  return { text: status.lock.held ? 'ouvert, verrou pris' : 'ouvert', tone: 'ok' }
}

/** `GET /api/unity/<kind>`: a static inspection of the project's `Assets/`; read once, refreshed on demand. */
function useInspection<T>(kind: string, extra = '', enabled = true, key = 'path') {
  const { project, ready } = useActiveProjectParam()
  const params = new URLSearchParams()
  if (project) params.set('project', project)
  if (extra) params.set(key, extra)
  const qs = params.toString()
  return useQuery({
    queryKey: f2Keys.unityInspect(kind, project, extra),
    queryFn: ({ signal }) => apiGet<T>(`/unity/${kind}${qs ? `?${qs}` : ''}`, signal),
    enabled: ready && enabled,
    retry: retryOptional,
    staleTime: 60_000,
  })
}

export const useUnityHealth = () => useInspection<UnityHealthReport>('health')
export const useUnitySprites = () => useInspection<SpriteInfo[]>('sprites')
export const useUnityAudio = () => useInspection<AudioClip[]>('audio')
export const useUnityDeps = (path: string | null) => useInspection<UnityAssetDeps>('deps', path ?? '', path !== null)

export const useUnityPrefabs = () => useInspection<PrefabSummary[]>('prefabs')
export const useUnityPrefab = (path: string | null) => useInspection<PrefabDetail>('prefab', path ?? '', path !== null)
export const useUnityAnims = () => useInspection<AnimSummary[]>('anims')
export const useUnityAnimators = () => useInspection<AnimatorSummary[]>('animators')
export const useUnityAnimator = (path: string | null) => useInspection<AnimatorDetail>('animator', path ?? '', path !== null)
export const useUnityScriptables = () => useInspection<ScriptableTypeSummary[]>('scriptables')
export const useUnityScriptableTable = (script: string | null) => useInspection<ScriptableTable>('scriptables/table', script ?? '', script !== null, 'script')
export const useUnityBuild = () => useInspection<BuildResponse>('build')

export interface PaletteParams {
  palette: string
  file: string
  tolerance: number
}

/** `GET /api/unity/palette`: the guard scan; a new `params` triggers a new scan. */
export function useUnityPalette(params: PaletteParams) {
  const { project, ready } = useActiveProjectParam()
  const search = new URLSearchParams()
  if (project) search.set('project', project)
  if (params.palette) search.set('palette', params.palette)
  if (params.file) search.set('palette_file', params.file)
  if (params.tolerance > 0) search.set('tolerance', String(params.tolerance))
  const qs = search.toString()
  return useQuery({
    queryKey: f2Keys.unityInspect('palette', project, qs),
    queryFn: ({ signal }) => apiGet<PaletteReport>(`/unity/palette${qs ? `?${qs}` : ''}`, signal),
    enabled: ready,
    retry: retryOptional,
    staleTime: 60_000,
  })
}

export type ProfilerInput = Pick<ProfilerSnapshot, 'label' | 'frame_time_ms' | 'gc_alloc_kb'> & Partial<Pick<ProfilerSnapshot, 'fps' | 'memory_mb' | 'draw_calls'>>

/** `POST /api/unity/profiler/snapshot`: stores a reading in the daemon state, never in the project. */
export function useRecordProfiler() {
  const { project } = useActiveProjectParam()
  const client = useQueryClient()
  return useMutation({
    mutationFn: (input: ProfilerInput) => apiSend<ProfilerSnapshot>('POST', '/unity/profiler/snapshot', { ...(project ? { project } : {}), ...input }),
    onSuccess: () => void client.invalidateQueries({ queryKey: f2Keys.unity }),
  })
}

export const useUnityScenes = () => useInspection<ScenesReport>('scenes')
export const useUnityAnim = (path: string | null) => useInspection<AnimDetail>('anim', path ?? '', path !== null)

function usePatchAt(route: string) {
  const { project } = useActiveProjectParam()
  const client = useQueryClient()
  return useMutation({
    mutationFn: (input: { path: string; patches: PrefabFieldPatch[]; dryRun: boolean }) =>
      apiSend<PrefabPatchResult>('POST', route, {
        ...(project ? { project } : {}),
        path: input.path,
        patches: input.patches,
        dry_run: input.dryRun,
      }),
    onSuccess: (result) => {
      if (!result.dry_run && result.applied > 0) void client.invalidateQueries({ queryKey: f2Keys.unity })
    },
  })
}

/** `POST /api/unity/prefab/patch`: `dryRun` returns the diff only; a real patch refreshes the inspections. */
export const usePatchPrefab = () => usePatchAt('/unity/prefab/patch')

/** `POST /api/unity/scriptable/patch`: same contract for `.asset` ScriptableObjects. */
export const usePatchScriptable = () => usePatchAt('/unity/scriptable/patch')

/** URL of a media file under `Assets/` (`GET /api/unity/file`), for `<img src>` or `authFetch`. */
export function unityFileUrl(project: string | null, path: string): string {
  const params = new URLSearchParams({ path })
  if (project) params.set('project', project)
  return `${apiBase()}/unity/file?${params.toString()}`
}

/** The bytes of a media file under `Assets/`, fetched with the token header. */
export async function fetchUnityFile(project: string | null, path: string, signal?: AbortSignal): Promise<Blob> {
  const response = await authFetch(unityFileUrl(project, path), signal ? { signal } : {})
  if (!response.ok) throw new Error(response.status === 413 ? 'Fichier trop gros (> 20 Mo)' : `Fichier indisponible (${response.status})`)
  return response.blob()
}

/** `Assets/Art/hero.png` -> `hero`. */
export function assetStem(path: string): string {
  const name = path.split('/').pop() ?? path
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(0, dot) : name
}

/** `12 345` bytes -> `12,1 Ko`. */
export function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} Mo`
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} Ko`
  return `${bytes} o`
}
