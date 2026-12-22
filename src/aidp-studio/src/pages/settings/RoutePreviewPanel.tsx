import { Button } from '../../components/ui/Button'
import { Select, TextArea, TextInput } from '../../components/ui/Fields'
import { tierLabel } from '../../api/types/settings'
import { useState, type FormEvent } from 'react'
import { PROVIDER_KINDS, PROVIDER_ROLES, type ProviderSettings } from '../../api/types/providers'
import { H3 } from '../../components/ui/classes'
import { Pill } from '../../components/ui/Pill'
import { Errors, FIELD, SELECT_FIELD, TOUCH } from './providersParts'
import { previewBody, type PreviewDraft } from './providersDraft'
import { useRoutePreview } from './queries'

/** « Aperçu du routage »: asks the daemon which provider a given call would use (saved configuration). */
export function RoutePreviewPanel({ settings }: { settings: ProviderSettings }) {
  const preview = useRoutePreview()
  const [draft, setDraft] = useState<PreviewDraft>({
    role: '',
    model: settings.tiers.includes('high') ? 'high' : (settings.tiers[0] ?? 'high'),
    kind: '',
    template: '',
    stage: '',
    prompt: '',
  })
  const set = (patch: Partial<PreviewDraft>) => setDraft((current) => ({ ...current, ...patch }))
  const submit = (event: FormEvent) => {
    event.preventDefault()
    preview.mutate(previewBody(draft))
  }
  const result = preview.data
  return (
    <form onSubmit={submit} className="flex flex-col gap-3" aria-label="Aperçu du routage">
      <h3 className={H3}>Aperçu du routage</h3>
      <p className="text-xs text-ink-faint">Teste la configuration enregistrée sur le daemon, pas les modifications non enregistrées.</p>
      <div className="grid gap-3 md:grid-cols-3">
        <label className="flex flex-col gap-1 text-xs text-ink-muted">
          Rôle
          <Select className={SELECT_FIELD} value={draft.role} onChange={(event) => set({ role: event.target.value })}>
            <option value="">(aucun)</option>
            {PROVIDER_ROLES.map((role) => (
              <option key={role} value={role}>
                {role}
              </option>
            ))}
          </Select>
        </label>
        <label className="flex flex-col gap-1 text-xs text-ink-muted">
          Tier
          <Select className={SELECT_FIELD} value={draft.model} onChange={(event) => set({ model: event.target.value })}>
            {settings.tiers.map((tier) => (
              <option key={tier} value={tier}>
                {tierLabel(tier)}
              </option>
            ))}
          </Select>
        </label>
        <label className="flex flex-col gap-1 text-xs text-ink-muted">
          Nature
          <Select className={SELECT_FIELD} value={draft.kind} onChange={(event) => set({ kind: event.target.value })}>
            <option value="">(aucune)</option>
            {PROVIDER_KINDS.map((kind) => (
              <option key={kind} value={kind}>
                {kind}
              </option>
            ))}
          </Select>
        </label>
        <label className="flex flex-col gap-1 text-xs text-ink-muted">
          Template
          <TextInput className={FIELD} value={draft.template} onChange={(event) => set({ template: event.target.value })} />
        </label>
        <label className="flex flex-col gap-1 text-xs text-ink-muted">
          Stage
          <TextInput className={FIELD} value={draft.stage} onChange={(event) => set({ stage: event.target.value })} />
        </label>
        <label className="flex flex-col gap-1 text-xs text-ink-muted md:col-span-3">
          Prompt (optionnel)
          <TextArea className={`${FIELD} h-20`} value={draft.prompt} onChange={(event) => set({ prompt: event.target.value })} />
        </label>
      </div>
      <div className="flex flex-wrap items-center gap-3">
        <Button type="submit" className={TOUCH} disabled={preview.isPending || draft.model === ''}>
          Tester
        </Button>
        {preview.error instanceof Error ? <Errors messages={[preview.error.message]} /> : null}
      </div>
      {result ? (
        <div className="flex flex-col gap-2 rounded-md border border-line bg-raised p-3 text-xs" aria-live="polite">
          <p>
            <span className="text-ink-muted">Règle : </span>
            <span className="break-all text-ink">{result.rule ?? 'défaut'}</span>
          </p>
          <p>
            <span className="text-ink-muted">Chaîne : </span>
            <span className="break-all text-ink">{result.chain.length > 0 ? result.chain.join(' → ') : '—'}</span>
          </p>
          <ul className="flex flex-col gap-1">
            {result.availability.map((entry) => (
              <li key={entry.provider} className="flex flex-wrap items-center gap-1.5">
                <span className="break-all text-ink">{entry.provider}</span>
                <Pill tone={entry.available ? 'ok' : 'warn'}>{entry.available ? 'disponible' : 'indisponible'}</Pill>
                {entry.reason ? <span className="break-all text-ink-faint">{entry.reason}</span> : null}
              </li>
            ))}
          </ul>
          {result.noneAvailable || result.chosen === null ? (
            <p role="alert" className="text-err">
              Aucun fournisseur disponible pour cet appel.
            </p>
          ) : (
            <p>
              <span className="text-ink-muted">Fournisseur choisi : </span>
              <span className="break-all font-semibold text-ok">{result.chosen}</span>
            </p>
          )}
        </div>
      ) : null}
    </form>
  )
}
