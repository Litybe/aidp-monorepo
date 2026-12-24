import { TextInput } from '../../components/ui/Fields'
import { Button } from '../../components/ui/Button'
import { createContext, useContext, useEffect, useId, useState, type ReactNode } from 'react'
import type { SaveFlags } from '../../api/types/budget'
import { SaveStatus } from '../../components/SaveStatus'
import { CARD } from '../../components/ui/classes'
import { Pill } from '../../components/ui/Pill'
import { Errors, FIELD, TOUCH } from './providersParts'

/** Lets the visible section tell the page it holds edits that a section change would lose. */
export const DirtyContext = createContext<(id: string, dirty: boolean) => void>(() => {})

/** Each form of a section reports under its own id: a section can hold several. */
export function useReportDirty(dirty: boolean): void {
  const report = useContext(DirtyContext)
  const id = useId()
  useEffect(() => {
    report(id, dirty)
    return () => report(id, false)
  }, [id, dirty, report])
}

/** A section: its title, what it controls, then its groups. */
export function SectionShell({ title, description, children }: { title: string; description: string; children: ReactNode }) {
  return (
    <section className="flex min-w-0 flex-col gap-4" aria-label={title}>
      <header>
        <h2 className="text-lg font-semibold text-ink">{title}</h2>
        <p className="mt-0.5 text-sm text-ink-faint">{description}</p>
      </header>
      {children}
    </section>
  )
}

/** A titled group of fields inside a section. */
export function Group({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <fieldset className={`${CARD} relative flex min-w-0 flex-col gap-4`}>
      <legend className="sr-only">{title}</legend>
      <div>
        <h3 className="text-sm font-semibold text-ink">{title}</h3>
        {hint ? <p className="text-xs text-ink-faint">{hint}</p> : null}
      </div>
      {children}
    </fieldset>
  )
}

interface FieldProps {
  label: string
  /** One line saying what the field changes. */
  help?: string | undefined
  /** The technical key, small and muted. */
  keyName?: string | undefined
  /** Name of the env var that overrides the field (the control is then disabled by the caller). */
  env?: string | undefined
  restart?: boolean
  modified?: boolean
  errors?: string[]
  /** Associates the label with a control. */
  htmlFor?: string
  children: ReactNode
}

export function Field({ label, help, keyName, env, restart = false, modified = false, errors = [], htmlFor, children }: FieldProps) {
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
        <label htmlFor={htmlFor} className="text-sm text-ink">
          {label}
        </label>
        {keyName ? <code className="text-[0.6875rem] text-ink-faint">{keyName}</code> : null}
        {modified ? <Pill tone="accent">modifié</Pill> : null}
        {restart ? <Pill tone="warn">redémarrage requis</Pill> : null}
      </div>
      {help ? <p className="text-xs text-ink-faint">{help}</p> : null}
      {children}
      {env ? <p className="text-xs text-accent">{`défini par la variable ${env}`}</p> : null}
      <Errors messages={errors} />
    </div>
  )
}

interface NumberFieldProps {
  id: string
  value: number
  /** Called only with a valid number inside the range. */
  onChange: (value: number) => void
  min?: number
  max?: number
  integer?: boolean
  disabled?: boolean
  label?: string
}

/** A number input that lets the text be empty or half typed, and reports only valid numbers. */
export function NumberField({ id, value, onChange, min, max, integer = false, disabled = false, label }: NumberFieldProps) {
  const [text, setText] = useState(String(value))
  const [seen, setSeen] = useState(value)
  if (seen !== value) {
    setSeen(value)
    if (text.trim() === '' || Number(text) !== value) setText(String(value))
  }
  return (
    <TextInput
      id={id}
      aria-label={label}
      className={`${FIELD} md:max-w-48`}
      type="number"
      inputMode={integer ? 'numeric' : 'decimal'}
      step={integer ? 1 : 'any'}
      {...(min === undefined ? {} : { min })}
      {...(max === undefined ? {} : { max })}
      disabled={disabled}
      value={text}
      onChange={(event) => {
        setText(event.target.value)
        const n = Number(event.target.value)
        if (event.target.value.trim() !== '' && Number.isFinite(n) && (!integer || Number.isInteger(n))) onChange(n)
      }}
    />
  )
}

interface FooterProps {
  dirty: boolean
  pending: boolean
  error: unknown
  saved: SaveFlags | undefined
  onCancel: () => void
  /** The daemon asked for a restart (reply of a save). */
  reload?: boolean
  /** Extra reason to forbid saving (e.g. the last fetch failed). */
  blocked?: boolean
}

/** Sticky bar of a section: unsaved marker, Annuler, Enregistrer, outcome. Put it inside the section's `<form>`. */
export function SectionFooter({ dirty, pending, error, saved, onCancel, reload = false, blocked = false }: FooterProps) {
  return (
    <div className="sticky -bottom-3 z-10 md:-bottom-6 -mx-4 flex flex-col gap-1 border-t border-line bg-card px-4 py-3">
      {reload ? (
        <p className="text-xs text-accent" role="status">
          Redémarrage du daemon requis pour appliquer ces réglages.
        </p>
      ) : null}
      <div className="flex flex-wrap items-center gap-3">
        <Button type="submit" variant="primary" className="min-h-11 md:min-h-0" disabled={!dirty || pending || blocked}>
          {pending ? 'Enregistrement…' : 'Enregistrer'}
        </Button>
        <Button className={TOUCH} disabled={!dirty || pending} onClick={onCancel}>
          Annuler
        </Button>
        {dirty ? <Pill tone="warn" dot>modifications non enregistrées</Pill> : null}
        <SaveStatus error={error} saved={saved} />
      </div>
    </div>
  )
}

/** A line « Chemin : valeur » for read-only information. */
export function ReadOnlyRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <>
      <dt className="text-ink-muted">{label}</dt>
      <dd className="break-all text-ink">{children}</dd>
    </>
  )
}
