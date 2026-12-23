import type { FormEvent } from 'react'
import { fieldErrors } from '../../api/http'
import type { GeneralSettings } from '../../api/types/general'
import { getKey, useGeneralDraft, type GeneralKey } from './generalDraft'
import { useSaveGeneral } from './queries'
import { useReportDirty } from './settingsParts'

/** The draft, the save and the props of the fields and footer of a form over some keys of `/api/settings/general`. */
export function useGeneralForm(settings: GeneralSettings, keys: readonly GeneralKey[]) {
  const save = useSaveGeneral()
  const form = useGeneralDraft(settings, keys)
  useReportDirty(form.dirty)
  return {
    form,
    locked: (key: GeneralKey) => settings.env[key] !== undefined,
    field: (key: GeneralKey) => ({
      keyName: key,
      env: settings.env[key],
      restart: settings.restart.includes(key),
      modified: form.isSet(key) && JSON.stringify(form.shown(key)) !== JSON.stringify(getKey(settings.values, key)),
      errors: fieldErrors(save.error, key),
    }),
    submit: (event: FormEvent) => {
      event.preventDefault()
      if (form.patch) save.mutate(form.patch)
    },
    footer: { dirty: form.dirty, pending: save.isPending, error: save.error, saved: save.data, reload: save.data?.reloadRequired === true, onCancel: form.cancel },
  }
}
