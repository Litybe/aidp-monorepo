import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { brotliCompressSync, constants as zlib, gzipSync } from 'node:zlib'
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import type { Plugin } from 'vite'
import { configDefaults, defineConfig } from 'vitest/config'

const DAEMON = process.env.AIDP_GATEWAY_URL || 'http://127.0.0.1:3001'
const DEV_HOST = process.env.AIDP_STUDIO_HOST || '127.0.0.1'
const DEV_PORT = Number(process.env.AIDP_STUDIO_PORT) || 5173
const COMPRESSIBLE = /\.(js|css|html|svg|json|txt|webmanifest)$/
const MIN_COMPRESS_BYTES = 1024

function* filesOf(dir: string): Generator<string> {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) yield* filesOf(path)
    else yield path
  }
}

/** Writes `.br` and `.gz` next to each text asset; the daemon sends them as is (no on-the-fly compression). */
function precompress(): Plugin {
  let outDir = 'dist'
  return {
    name: 'aidp-precompress',
    apply: 'build',
    configResolved(config) {
      outDir = config.build.outDir
    },
    closeBundle() {
      for (const path of filesOf(outDir)) {
        if (!COMPRESSIBLE.test(path)) continue
        const source = readFileSync(path)
        if (source.length < MIN_COMPRESS_BYTES) continue
        const brotli = brotliCompressSync(source, {
          params: { [zlib.BROTLI_PARAM_QUALITY]: zlib.BROTLI_MAX_QUALITY },
        })
        const gzip = gzipSync(source, { level: 9 })
        if (brotli.length < source.length) writeFileSync(`${path}.br`, brotli)
        if (gzip.length < source.length) writeFileSync(`${path}.gz`, gzip)
      }
    },
  }
}

const CSP =
  "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data: https:; connect-src 'self' wss://generativelanguage.googleapis.com; frame-src 'self' https://www.youtube-nocookie.com https://open.spotify.com; object-src 'none'; base-uri 'self'"

/** Tauri IPC from a page it loads over http (the Desk shell on the daemon's web build): `ipc:` and WebView2's `http://ipc.localhost`. */
const TAURI_IPC = 'ipc: http://ipc.localhost'

/** The policy forbids Vite's inline HMR preamble and ws:, so it only lands in the built page. */
function csp(mode: string): Plugin {
  // The APK talks to a daemon on the LAN, whose address is typed by the user.
  const open = mode === 'android' || mode === 'desk'
  const policy = open ? CSP.replace('data: https:;', 'data: http: https:;').replace('connect-src \'self\'', 'connect-src \'self\' http: https:') : CSP.replace('connect-src \'self\'', `connect-src 'self' ${TAURI_IPC}`)
  return {
    name: 'aidp-csp',
    apply: 'build',
    transformIndexHtml: () => [
      { tag: 'meta', attrs: { 'http-equiv': 'Content-Security-Policy', content: policy }, injectTo: 'head-prepend' },
    ],
  }
}

const APP_VERSION = (JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as { version: string }).version

export default defineConfig(({ mode }) => ({
  define: { __APP_VERSION__: JSON.stringify(APP_VERSION) },
  plugins: [react(), tailwindcss(), csp(mode), precompress()],
  build: {
    target: 'es2022',
    sourcemap: false,
    modulePreload: { polyfill: false },
    reportCompressedSize: true,
  },
  server: {
    host: DEV_HOST,
    port: DEV_PORT,
    strictPort: true,
    proxy: {
      '/api': { target: DAEMON, changeOrigin: false, ws: false },
    },
  },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./src/test/setup.ts'],
    // Agent worktrees hold full copies of the repo: never collect their tests.
    exclude: [...configDefaults.exclude, '.claude/**'],
    css: false,
    restoreMocks: true,
    // Above the wait of the async queries (`src/test/setup.ts`), so that they report what is missing.
    testTimeout: 20_000,
  },
}))
