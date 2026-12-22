/** The Unity tools of the Unity page a chat card can show. */
export const UNITY_TOOLS = ['prefab', 'light', 'anim', 'animator', 'audio', 'data', 'health', 'scenes', 'palette', 'build', 'ops'] as const
export type UnityTool = (typeof UNITY_TOOLS)[number]

/** What a card shows: a tool, on one asset (`Assets/…`) or one ScriptableObject type, or whole. */
export interface UnityRef {
  tool: UnityTool
  path?: string
  script?: string
}

export const UNITY_TOOL_LABELS: Record<UnityTool, string> = {
  prefab: 'Prefab',
  light: 'Light Lab',
  anim: 'Anim',
  animator: 'Animator',
  audio: 'Audio',
  data: 'Data',
  health: 'Health',
  scenes: 'Scenes',
  palette: 'Palette',
  build: 'Build',
  ops: 'Ops',
}

/** The tab of the Unity page each tool lives in. */
export const UNITY_TOOL_TABS: Record<UnityTool, string> = {
  prefab: 'prefabs',
  light: 'light',
  anim: 'anim',
  animator: 'animator',
  audio: 'audio',
  data: 'data',
  health: 'health',
  scenes: 'scenes',
  palette: 'palette',
  build: 'build',
  ops: 'ops',
}

const ALIASES: Record<string, UnityTool> = { prefabs: 'prefab', lightlab: 'light', 'light-lab': 'light', sprite: 'light', sprites: 'light', anims: 'anim', controller: 'animator', clip: 'audio', scriptable: 'data', scene: 'scenes' }

/** Extensions the daemon inspects (`aidp-unity` sprites, audio, anims, animators, prefabs) and the tool of each. */
const ASSET_TOOLS: ReadonlyArray<readonly [RegExp, UnityTool]> = [
  [/\.prefab$/i, 'prefab'],
  [/\.anim$/i, 'anim'],
  [/\.controller$/i, 'animator'],
  [/\.(png|jpe?g|tga|webp)$/i, 'light'],
  [/\.(wav|ogg|mp3|aiff)$/i, 'audio'],
]

/** The tool that shows an asset, from its extension; null for any other file. */
export function toolOfAsset(path: string): UnityTool | null {
  return ASSET_TOOLS.find(([ext]) => ext.test(path))?.[1] ?? null
}

/** `Assets/…` of a path given as `Assets/x`, `@Assets/x`, `D:\Game\Assets\x` or `/home/g/Assets/x`; null without an `Assets` folder. */
export function assetPathOf(raw: string): string | null {
  const path = raw.trim().replace(/^@/, '').replace(/\\/g, '/')
  const at = /(?:^|\/)Assets\//.exec(path)
  if (!at) return null
  return path.slice(at.index + (path[at.index] === '/' ? 1 : 0))
}

/** An asset path with a known extension under an `Assets` folder, not part of a longer name, a trailing full stop left out (bounded: linear on any text). */
const ASSET_IN_TEXT = /(?<![\w.-])Assets[\\/][^\s`'"()<>[\]{}|*?]{1,240}?\.(?:prefab|anim|controller|png|jpe?g|tga|webp|wav|ogg|mp3|aiff)(?!\w|\.\w)/gi

/** At most this many cards under one message: a long listing of assets stays readable. */
export const MAX_UNITY_CARDS = 3
/** At most this many `::unity` cards under one message: each one opens and reads the project. */
export const MAX_UNITY_DIRECTIVES = 6

/** The Unity assets a text cites, each once, in order, at most `MAX_UNITY_CARDS`, with the tool that shows them; `skip` holds the `unityRefKey` of cards already shown. */
export function unityRefsOf(text: string, skip: ReadonlySet<string> = new Set()): UnityRef[] {
  const refs: UnityRef[] = []
  const seen = new Set<string>()
  for (const match of text.matchAll(ASSET_IN_TEXT)) {
    const path = match[0].replace(/\\/g, '/')
    const tool = toolOfAsset(path)
    if (!tool || seen.has(path)) continue
    seen.add(path)
    if (skip.has(unityRefKey({ tool, path }))) continue
    refs.push({ tool, path })
    if (refs.length === MAX_UNITY_CARDS) break
  }
  return refs
}

const UNITY_LINE = /^\s*::unity(?:\{([^}]*)\})?\s*$/
/** Attribute names are short: the bound keeps a long line of letters linear. */
const ATTRIBUTE = /([\w-]{1,32})\s*=\s*(?:"([^"]*)"|'([^']*)')/g
/** A directive line longer than this is text, not a directive. */
const DIRECTIVE_MAX_CHARS = 2000

/** `::unity{tool="prefab" path="Assets/…"}`, `::unity{tool="data" script="EnemyStats"}`, `::unity{tool="health"}`; null for any other line. */
export function parseUnityDirective(line: string): UnityRef | null {
  if (line.length > DIRECTIVE_MAX_CHARS) return null
  const match = UNITY_LINE.exec(line)
  if (!match) return null
  const attributes = new Map([...(match[1] ?? '').matchAll(ATTRIBUTE)].map(([, key = '', a, b]) => [key.toLowerCase(), (a ?? b ?? '').trim()]))
  const rawPath = attributes.get('path') ?? ''
  const path = rawPath ? (assetPathOf(rawPath) ?? rawPath.replace(/\\/g, '/')) : ''
  const named = (attributes.get('tool') ?? '').toLowerCase()
  const tool = (UNITY_TOOLS as readonly string[]).includes(named) ? (named as UnityTool) : (ALIASES[named] ?? (path ? toolOfAsset(path) : named ? null : 'ops'))
  if (!tool) return null
  const script = attributes.get('script') ?? ''
  return { tool, ...(path ? { path } : {}), ...(script ? { script } : {}) }
}

/** Stable identity of a card, to show one asset once per message. */
export const unityRefKey = (ref: UnityRef): string => `${ref.tool}|${ref.path ?? ''}|${ref.script ?? ''}`

interface ProjectPath {
  id: string
  path: string
}

const comparable = (path: string): string => path.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase()

/** The registered project that holds `cwd` (the deepest one when they nest); null when none does. */
export function projectOfPath(projects: readonly ProjectPath[], cwd: string | null | undefined): string | null {
  if (!cwd) return null
  const dir = comparable(cwd)
  let best: ProjectPath | null = null
  for (const project of projects) {
    const root = comparable(project.path)
    if (!root || (dir !== root && !dir.startsWith(`${root}/`))) continue
    if (!best || root.length > comparable(best.path).length) best = project
  }
  return best?.id ?? null
}
