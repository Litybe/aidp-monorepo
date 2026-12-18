import { createCssVariablesTheme, createHighlighterCore, type HighlighterCore, type LanguageInput, type ThemedToken } from 'shiki/core'
import { createJavaScriptRegexEngine } from 'shiki/engine/javascript'

type Loader = () => Promise<{ default: LanguageInput }>

/** One lazy chunk per grammar: nothing is fetched until a block of that language is shown. No WASM (JS regex engine), so the CSP needs no `wasm-unsafe-eval`. */
const LOADERS: Record<string, Loader> = {
  typescript: () => import('shiki/langs/typescript.mjs'),
  tsx: () => import('shiki/langs/tsx.mjs'),
  javascript: () => import('shiki/langs/javascript.mjs'),
  jsx: () => import('shiki/langs/jsx.mjs'),
  json: () => import('shiki/langs/json.mjs'),
  rust: () => import('shiki/langs/rust.mjs'),
  csharp: () => import('shiki/langs/csharp.mjs'),
  python: () => import('shiki/langs/python.mjs'),
  shellscript: () => import('shiki/langs/shellscript.mjs'),
  powershell: () => import('shiki/langs/powershell.mjs'),
  html: () => import('shiki/langs/html.mjs'),
  css: () => import('shiki/langs/css.mjs'),
  sql: () => import('shiki/langs/sql.mjs'),
  yaml: () => import('shiki/langs/yaml.mjs'),
  toml: () => import('shiki/langs/toml.mjs'),
  markdown: () => import('shiki/langs/markdown.mjs'),
  diff: () => import('shiki/langs/diff.mjs'),
  xml: () => import('shiki/langs/xml.mjs'),
  hlsl: () => import('shiki/langs/hlsl.mjs'),
  glsl: () => import('shiki/langs/glsl.mjs'),
  go: () => import('shiki/langs/go.mjs'),
  cpp: () => import('shiki/langs/cpp.mjs'),
  c: () => import('shiki/langs/c.mjs'),
}

const ALIASES: Record<string, string> = {
  ts: 'typescript', js: 'javascript', rs: 'rust', cs: 'csharp', py: 'python', bash: 'shellscript', sh: 'shellscript', zsh: 'shellscript', shell: 'shellscript',
  ps1: 'powershell', yml: 'yaml', md: 'markdown', 'c++': 'cpp', golang: 'go',
}

/** File extension of a language, for « Télécharger ». */
const EXTENSIONS: Record<string, string> = {
  typescript: 'ts', tsx: 'tsx', javascript: 'js', jsx: 'jsx', json: 'json', rust: 'rs', csharp: 'cs', python: 'py', shellscript: 'sh', powershell: 'ps1', html: 'html',
  css: 'css', sql: 'sql', yaml: 'yml', toml: 'toml', markdown: 'md', diff: 'diff', xml: 'xml', hlsl: 'hlsl', glsl: 'glsl', go: 'go', cpp: 'cpp', c: 'c',
}

/** A huge block stays plain text: tokenising it would freeze the page. */
const HIGHLIGHT_MAX_CHARS = 50_000

export function canonicalLang(lang: string | undefined): string | null {
  const key = (lang ?? '').toLowerCase()
  const name = ALIASES[key] ?? key
  return name in LOADERS ? name : null
}

export const extensionOf = (lang: string | undefined): string => EXTENSIONS[canonicalLang(lang) ?? ''] ?? 'txt'

let highlighter: Promise<HighlighterCore> | null = null
const loaded = new Map<string, Promise<void>>()

const THEME = createCssVariablesTheme({ name: 'aidp', variablePrefix: '--shiki-', variableDefaults: {}, fontStyle: true })

/** Tokens per line (rendered as React spans, never as HTML), or null for an unknown language, a huge block or a grammar that fails to load. */
export async function highlight(code: string, lang: string | undefined): Promise<ThemedToken[][] | null> {
  const name = canonicalLang(lang)
  const loader = name ? LOADERS[name] : undefined
  if (!name || !loader || code.length > HIGHLIGHT_MAX_CHARS) return null
  try {
    highlighter ??= createHighlighterCore({ themes: [THEME], langs: [], engine: createJavaScriptRegexEngine() })
    const core = await highlighter
    let pending = loaded.get(name)
    if (!pending) {
      pending = loader().then((module) => core.loadLanguage(module.default))
      loaded.set(name, pending)
    }
    await pending
    return core.codeToTokens(code, { lang: name, theme: 'aidp' }).tokens
  } catch {
    loaded.delete(name)
    return null
  }
}
