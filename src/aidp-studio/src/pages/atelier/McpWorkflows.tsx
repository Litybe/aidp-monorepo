import { useState } from 'react'
import type { McpWorkflowRow } from '../../api/generated/McpWorkflowRow'
import { useMcpWorkflows, useSaveMcpWorkflow } from '../../api/mcpServers'
import { Async } from '../../components/Async'
import { Button } from '../../components/ui/Button'
import { Switch } from '../../components/ui/Switch'
import { mcpDeniedReason } from '../../lib/mcp'
import { DETAIL, HEAD, OPENER, ROW, TABLE, TAG } from './table'

const COLUMNS = 'lg:grid-cols-[minmax(10rem,1fr)_minmax(0,2fr)_7rem]'

const origin = (row: McpWorkflowRow, overridden: boolean, server: string): string =>
  overridden ? 'surcharge' : [row.rules.includes(server) ? 'règle' : '', row.declared.includes(server) ? 'YAML' : ''].filter(Boolean).join(' + ')

/** The MCP servers each flow and pipeline switches on, and the user's override. */
export function McpWorkflows({ servers, match }: { servers: readonly string[]; match: (text: string) => boolean }) {
  const workflows = useMcpWorkflows()
  const save = useSaveMcpWorkflow()
  const [open, setOpen] = useState<string | null>(null)

  return (
    <section aria-label="MCP par workflow" className="space-y-1.5">
      <h2 className="m-0 text-sm font-semibold text-ink">MCP par workflow</h2>
      <p className="text-xs text-ink-faint">S’ajoutent aux serveurs actifs par défaut, au lancement des sessions.</p>
      {save.isError ? <p role="alert" className="text-xs text-err">Surcharge non enregistrée : {save.error.message}</p> : null}
      <Async query={workflows} what="MCP des workflows">
        {(view) => {
          const rows = view.workflows.filter((row) => match(row.id))
          return (
            <div className={TABLE}>
              <div className={`${HEAD} ${COLUMNS}`}>
                <span>Workflow</span>
                <span>MCP effectifs (origine)</span>
              </div>
              {rows.length === 0 ? <p className="px-3 py-3 text-xs text-ink-faint">Aucun workflow pour ce filtre.</p> : null}
              {rows.map((row) => {
                const key = `${row.kind}/${row.id}`
                const pending = save.isPending && save.variables.row.kind === row.kind && save.variables.row.id === row.id
                /* A pending reset keeps the current list: only the daemon knows what it gives back. */
                const saving = pending ? save.variables.enabled : null
                const effective = saving ?? row.effective
                const overridden = Boolean(saving ?? row.override)
                const toggle = (server: string, on: boolean) => save.mutate({ row, enabled: on ? [...effective, server] : effective.filter((other) => other !== server) })
                return (
                  <div key={key}>
                    <div className={`${ROW} ${COLUMNS} hover:bg-card`}>
                      <Button variant="bare" className={OPENER} aria-expanded={open === key} onClick={() => setOpen(open === key ? null : key)}>
                        <b className="font-mono">{row.id}</b> <span className={TAG}>{row.kind}</span>
                      </Button>
                      <span className="flex min-w-0 basis-full flex-wrap gap-1 lg:basis-auto">
                        {effective.map((server) => <span key={server} className={TAG}>{server} · {origin(row, overridden, server)}</span>)}
                        {effective.length === 0 ? <span className="text-ink-faint">{overridden ? 'aucun (surcharge)' : '—'}</span> : null}
                        {row.denied.map((server) => <span key={server} className="text-warn" title={mcpDeniedReason(server)}>{server} interdit</span>)}
                      </span>
                      {overridden ? (
                        <Button className="relative z-10 ml-auto" disabled={save.isPending} aria-label={`Rétablir ${row.id}`} onClick={() => save.mutate({ row, enabled: null })}>Rétablir</Button>
                      ) : <span />}
                    </div>
                    {open === key ? (
                      <ul className={DETAIL}>
                        {[...new Set([...servers, ...row.effective, ...row.denied])].map((server) => {
                          const denied = row.denied.includes(server)
                          return (
                            <li key={server} className="flex items-center gap-2">
                              <Switch label={`${server} pour ${row.id}`} checked={!denied && effective.includes(server)} disabled={denied || save.isPending} onChange={(on) => toggle(server, on)} />
                              <span className="font-mono">{server}</span>
                              {denied ? <span className="text-warn">{mcpDeniedReason(server)}</span> : null}
                            </li>
                          )
                        })}
                      </ul>
                    ) : null}
                  </div>
                )
              })}
            </div>
          )
        }}
      </Async>
    </section>
  )
}
