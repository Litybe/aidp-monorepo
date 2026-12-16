import { useState, type FormEvent } from 'react'
import { useDeleteMcpServer, useMcpServers, useSaveMcpServer, type McpServer, type McpServerInput, type McpTransport } from '../../api/mcpServers'
import { BUTTON, BUTTON_DANGER, BUTTON_PRIMARY, INPUT, SELECT } from '../../components/ui/classes'

const NAME_PATTERN = /^[a-zA-Z0-9._-]+$/

interface Draft {
  name: string
  transport: McpTransport
  command: string
  args: string
  url: string
  secrets: string
}

const EMPTY_DRAFT: Draft = { name: '', transport: 'stdio', command: '', args: '', url: '', secrets: '' }

function draftOf(server: McpServer): Draft {
  const keys = server.transport === 'http' ? server.headerKeys : server.envKeys
  return {
    name: server.name,
    transport: server.transport,
    command: server.command ?? '',
    args: (server.args ?? []).join(' '),
    url: server.url ?? '',
    secrets: keys.map((key) => `${key}=`).join('\n'),
  }
}

function parseSecrets(text: string): Record<string, string> {
  const entries = text
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      const at = line.indexOf('=')
      return at < 0 ? ([line, ''] as const) : ([line.slice(0, at).trim(), line.slice(at + 1)] as const)
    })
  return Object.fromEntries(entries)
}

function inputOf(draft: Draft): McpServerInput {
  if (draft.transport === 'http') return { transport: 'http', url: draft.url.trim(), headers: parseSecrets(draft.secrets) }
  const args = draft.args.split(/\s+/).filter(Boolean)
  return { transport: 'stdio', command: draft.command.trim(), args, env: parseSecrets(draft.secrets) }
}

function McpServerForm({ initial, editing, onCancel, onSave, error, pending }: { initial: Draft; editing: boolean; onCancel: () => void; onSave: (draft: Draft) => void; error: string | null; pending: boolean }) {
  const [draft, setDraft] = useState(initial)
  const [invalid, setInvalid] = useState<string | null>(null)
  const set = (patch: Partial<Draft>) => setDraft((current) => ({ ...current, ...patch }))
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (!NAME_PATTERN.test(draft.name)) return setInvalid('Nom invalide : lettres, chiffres, « . », « _ » et « - » uniquement.')
    if (draft.transport === 'stdio' && !draft.command.trim()) return setInvalid('Une commande est requise pour stdio.')
    if (draft.transport === 'http' && !/^https?:\/\//.test(draft.url.trim())) return setInvalid('Une URL http:// ou https:// est requise.')
    setInvalid(null)
    onSave(draft)
  }
  const secretsLabel = draft.transport === 'http' ? 'En-têtes (CLÉ=valeur, une par ligne)' : "Variables d'environnement (CLÉ=valeur, une par ligne)"
  return (
    <form aria-label={editing ? 'Éditer un serveur MCP' : 'Ajouter un serveur MCP'} onSubmit={submit} className="space-y-3 rounded-card border border-line bg-card p-4">
      <h3 className="text-sm font-semibold text-ink">{editing ? 'Éditer un serveur MCP' : 'Ajouter un serveur MCP'}</h3>
      <label className="flex flex-col gap-1 text-xs text-ink-muted">
        Nom
        <input className={INPUT} value={draft.name} readOnly={editing} onChange={(event) => set({ name: event.target.value })} />
      </label>
      <label className="flex flex-col gap-1 text-xs text-ink-muted">
        Transport
        <select className={SELECT} value={draft.transport} onChange={(event) => set({ transport: event.target.value as McpTransport })}>
          <option value="stdio">stdio</option>
          <option value="http">http</option>
        </select>
      </label>
      {draft.transport === 'stdio' ? (
        <>
          <label className="flex flex-col gap-1 text-xs text-ink-muted">
            Commande
            <input className={INPUT} value={draft.command} onChange={(event) => set({ command: event.target.value })} />
          </label>
          <label className="flex flex-col gap-1 text-xs text-ink-muted">
            Arguments (séparés par des espaces)
            <input className={INPUT} value={draft.args} onChange={(event) => set({ args: event.target.value })} />
          </label>
        </>
      ) : (
        <label className="flex flex-col gap-1 text-xs text-ink-muted">
          URL
          <input className={INPUT} value={draft.url} onChange={(event) => set({ url: event.target.value })} />
        </label>
      )}
      <label className="flex flex-col gap-1 text-xs text-ink-muted">
        {secretsLabel}
        <textarea className={`${INPUT} font-mono`} rows={3} value={draft.secrets} onChange={(event) => set({ secrets: event.target.value })} />
        {editing ? <span className="text-ink-faint">Une valeur vide conserve la valeur enregistrée.</span> : null}
      </label>
      {invalid || error ? <p role="alert" className="text-sm text-err">{invalid ?? error}</p> : null}
      <div className="flex justify-end gap-2">
        <button type="button" className={BUTTON} onClick={onCancel}>
          Annuler
        </button>
        <button type="submit" className={BUTTON_PRIMARY} disabled={pending}>
          Enregistrer
        </button>
      </div>
    </form>
  )
}

export function McpServersSection({ projectId }: { projectId?: string }) {
  const servers = useMcpServers(projectId)
  const save = useSaveMcpServer(projectId)
  const remove = useDeleteMcpServer(projectId)
  const [form, setForm] = useState<{ initial: Draft; editing: boolean } | null>(null)
  const open = (initial: Draft, editing: boolean) => {
    save.reset()
    setForm({ initial, editing })
  }
  return (
    <section aria-label="Serveurs MCP" className="space-y-2">
      <h2 className="flex items-center gap-2 border-b border-line pb-1.5 text-[13px] font-semibold text-ink">
        Serveurs MCP
        <button type="button" className={`${BUTTON} ml-auto`} onClick={() => open(EMPTY_DRAFT, false)}>
          Ajouter un serveur
        </button>
      </h2>
      {servers.isPending ? <p className="text-ink-faint">Chargement…</p> : null}
      {servers.isError ? <p className="text-err">Serveurs MCP illisibles : {servers.error.message}</p> : null}
      {servers.data?.length === 0 ? <p className="text-sm text-ink-faint">Aucun serveur MCP configuré.</p> : null}
      <ul className="space-y-2">
        {(servers.data ?? []).map((server) => {
          const keys = [...server.envKeys, ...server.headerKeys]
          const editable = server.source !== 'runtime'
          return (
            <li key={server.name} className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-card border border-line bg-card px-3 py-2 text-sm">
              <span className="font-mono font-semibold text-ink">{server.name}</span>
              <span className="rounded-sm border border-line-strong px-1.5 text-[11px] text-ink-muted">{server.transport}</span>
              <span className="min-w-0 flex-1 truncate font-mono text-xs text-ink-muted">{server.transport === 'http' ? server.url : [server.command, ...(server.args ?? [])].join(' ')}</span>
              {keys.length > 0 ? <span className="text-xs text-ink-faint">clés : {keys.join(', ')}</span> : null}
              {editable ? (
                <>
                  <label className="flex items-center gap-1 text-xs text-ink-muted">
                    <input
                      type="checkbox"
                      role="switch"
                      aria-label={`Activer ${server.name}`}
                      checked={server.enabled}
                      onChange={(event) => save.mutate({ name: server.name, input: { enabled: event.target.checked } })}
                    />
                    {server.enabled ? 'actif' : 'inactif'}
                  </label>
                  <button type="button" className={BUTTON} onClick={() => open(draftOf(server), true)}>
                    Éditer
                  </button>
                  <button type="button" className={BUTTON_DANGER} onClick={() => remove.mutate(server.name)}>
                    Supprimer
                  </button>
                </>
              ) : (
                <span className="text-xs text-ink-faint">runtime</span>
              )}
            </li>
          )
        })}
      </ul>
      {remove.isError ? <p className="text-sm text-err">{remove.error.message}</p> : null}
      {form ? (
        <McpServerForm
          initial={form.initial}
          editing={form.editing}
          pending={save.isPending}
          error={save.isError ? save.error.message : null}
          onCancel={() => setForm(null)}
          onSave={(draft) => save.mutate({ name: draft.name, input: inputOf(draft) }, { onSuccess: () => setForm(null) })}
        />
      ) : null}
    </section>
  )
}
