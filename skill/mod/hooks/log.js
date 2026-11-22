// Per-session JSONL journal shared by the hooks. $.fs has no append, so the whole buffer is
// rewritten after each line; nothing is ever read back.

// Pure: journal directory, or undefined when there is nowhere safe to write.
export function logDir({ override, scratchpad, temp, tmpdir }) {
  if (override) return override
  const base = scratchpad || temp || tmpdir
  return base ? `${base}/aidp-mod` : undefined
}

// Pure: one journal line.
export function logLine(kind, ctx, data) {
  return JSON.stringify({
    ts: new Date().toISOString(),
    kind,
    sessionId: ctx.sessionId,
    cwd: ctx.cwd,
    run: ctx.run ?? null,
    stage: ctx.stage ?? null,
    ...data,
  })
}

const started = Date.now()
const lines = []
let chain = Promise.resolve()
let ctxPromise

async function context($) {
  const sessionId = await $.session.id()
  const dir = logDir({
    override: await $.env.get('AIDP_MOD_USAGE_LOG'),
    scratchpad: (await $.session.info()).scratchpadDir,
    temp: await $.env.get('TEMP'),
    tmpdir: await $.env.get('TMPDIR'),
  })
  return {
    dir,
    file: dir && `${dir}/${sessionId}-${started}.jsonl`,
    sessionId,
    cwd: await $.session.cwd(),
    run: (await $.env.get('AIDP_RUN')) || null,
    stage: (await $.env.get('AIDP_STAGE')) || null,
  }
}

// Returns { dir, append(kind, data) }; dir is undefined when logging is off. Never throws.
export async function journal($) {
  try {
    ctxPromise ??= context($)
    const ctx = await ctxPromise
    return {
      dir: ctx.dir,
      append(kind, data) {
        if (!ctx.file) return
        lines.push(logLine(kind, ctx, data))
        const text = lines.join('\n') + '\n'
        chain = chain.then(() => $.fs.write(ctx.file, text)).catch(() => {})
      },
    }
  } catch {
    return { dir: undefined, append() {} }
  }
}
