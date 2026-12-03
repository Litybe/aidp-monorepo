import { Async } from '../../components/Async'
import type { ModelsSettings } from '../../api/types/settings'
import { sinceDate, USAGE_DAYS, useUsage } from '../budget/queries'
import { useState } from 'react'
import { ModelsForm } from './ModelsForm'
import { useModels } from './queries'
import { Group, SectionShell } from './settingsParts'

/** Mean tokens per session of each stage, for the model table (empty until `groupBy=stage` exists). */
function useStageAverages(from: string): ReadonlyMap<string, number> {
  const usage = useUsage('stage', from)
  const averages = new Map<string, number>()
  for (const bucket of usage.data?.buckets ?? []) if (bucket.sessions > 0) averages.set(bucket.key, bucket.totalTokens / bucket.sessions)
  return averages
}

/** « Modèles »: which model tier each kind of work uses at each stage. */
export function ModelsSection() {
  const [from] = useState(() => sinceDate(USAGE_DAYS, Date.now()))
  const query = useModels()
  const averages = useStageAverages(from)
  return (
    <SectionShell title="Modèles" description="Le niveau de modèle (low à fabulous) utilisé à chaque étape, selon le type de travail. « défaut » laisse le template décider.">
      <Group title="Politique de modèles">
        <Async query={query} what="Politique de modèles">
          {(settings: ModelsSettings) => <ModelsForm settings={settings} averages={averages} />}
        </Async>
      </Group>
    </SectionShell>
  )
}
