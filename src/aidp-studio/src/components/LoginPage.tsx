import { useState, type FormEvent } from 'react'
import { notifyServerChange, setToken } from '../api/auth'
import { getServerUrl, IS_ANDROID, normalizeServerUrl, setServerUrl } from '../api/base'

/** Shown after a `401`: the daemon wants `AIDP_UI_TOKEN` (any access off the PC itself). */
export function LoginPage() {
  const [value, setValue] = useState('')
  const [remember, setRemember] = useState(false)
  const [server, setServer] = useState(getServerUrl() ?? '')
  const [serverError, setServerError] = useState(false)
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (IS_ANDROID) {
      const url = normalizeServerUrl(server)
      setServerError(url === null)
      if (url === null) return
      setServerUrl(url)
    }
    if (value.trim() !== '') setToken(value, remember)
    else if (IS_ANDROID) notifyServerChange()
  }
  return (
    <div className="flex min-h-screen items-center justify-center bg-canvas p-4 pt-[max(1rem,env(safe-area-inset-top))] text-sm text-ink">
      <form onSubmit={submit} className="flex w-full max-w-sm flex-col gap-4 rounded-card border border-line bg-card p-5">
        <h1 className="font-serif text-[22px] font-medium tracking-[-0.005em] text-ink">Connexion</h1>
        <p className="text-ink-muted">Cet accès demande le jeton de l&apos;interface (AIDP_UI_TOKEN).</p>
        {IS_ANDROID ? (
          <label className="flex flex-col gap-1">
            Adresse du daemon
            <input
              type="url"
              inputMode="url"
              placeholder="http://192.168.1.10:3001"
              autoCapitalize="off"
              spellCheck={false}
              aria-invalid={serverError}
              className="min-h-11 rounded border border-line-strong bg-canvas px-3 text-base text-ink"
              value={server}
              onChange={(event) => setServer(event.target.value)}
            />
            {serverError ? <span role="alert" className="text-err">Adresse http:// ou https:// attendue.</span> : null}
          </label>
        ) : null}
        <label className="flex flex-col gap-1">
          Jeton
          <input
            type="password"
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            className="min-h-11 rounded border border-line-strong bg-canvas px-3 text-base text-ink"
            value={value}
            onChange={(event) => setValue(event.target.value)}
          />
        </label>
        <label className="flex min-h-11 items-center gap-2">
          <input type="checkbox" className="size-5" checked={remember} onChange={(event) => setRemember(event.target.checked)} />
          Se souvenir sur cet appareil
        </label>
        <button type="submit" className="min-h-11 rounded-sm bg-accent px-4 font-semibold text-on-accent hover:brightness-105">
          Se connecter
        </button>
      </form>
    </div>
  )
}
