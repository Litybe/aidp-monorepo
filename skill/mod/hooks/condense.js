import { journal } from './log.js'

const ERR = /error|warning|failed|panicked|traceback|exception|fatal|test result:/i

// Pure: keep errors (+-2 lines), first 20 and last 40 lines, in order.
export function condense(text, { max = 4000, rawPath } = {}) {
  if (text.length <= max) return text
  const lines = text.split('\n')
  const keep = new Set()
  const add = (a, b) => { for (let i = Math.max(a, 0); i < Math.min(b, lines.length); i++) keep.add(i) }
  add(0, 20)
  add(lines.length - 40, lines.length)
  lines.forEach((l, i) => { if (ERR.test(l)) add(i - 2, i + 3) })
  if (keep.size >= lines.length) return text
  const out = []
  let prev = -1
  for (const i of [...keep].sort((a, b) => a - b)) {
    if (i > prev + 1) out.push(`[... ${i - prev - 1} lines omitted ...]`)
    out.push(lines[i])
    prev = i
  }
  if (prev < lines.length - 1) out.push(`[... ${lines.length - 1 - prev} lines omitted ...]`)
  out.push(`[condensed: ${lines.length} lines total${rawPath ? `; full output in ${rawPath}` : ''}]`)
  return out.join('\n')
}

export const register = on => {
  on('tool.call', { tool: 'Bash' }, async ($, e, next) => {
    const ran = await next(e)
    try {
      if ((await $.env.get('AIDP_MOD_CONDENSE')) === '0' || ran.deny !== undefined) return ran
      const max = Number(await $.env.get('AIDP_MOD_CONDENSE_MAX')) || 4000
      // A failed call's result is a plain string; a successful one is { stdout, stderr }.
      const r = ran.result
      const text = typeof r === 'string' ? r : r?.stdout
      if (typeof text !== 'string' || text.length <= max) return ran
      const j = await journal($)
      if (!j.dir) return ran
      const rawPath = `${j.dir}/${Date.now()}-${Math.random().toString(36).slice(2, 6)}.log`
      const short = condense(text, { max, rawPath })
      if (short === text) return ran
      await $.fs.write(rawPath, text)
      j.append('condense', { bytesBefore: text.length, bytesAfter: short.length, command: String(e.command ?? '').slice(0, 80), rawPath })
      // A failed call's string result is not a valid output: answer with the { stdout, stderr, interrupted } shape.
      return { ...ran, result: typeof r === 'string' ? { stdout: short, stderr: '', interrupted: false } : { ...r, stdout: short } }
    } catch {
      return ran
    }
  })
}
