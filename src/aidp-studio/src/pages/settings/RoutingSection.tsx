import { Async } from '../../components/Async'
import type { RoutingSettings } from '../../api/types/settings'
import { Group, SectionShell } from './settingsParts'
import { ProvidersProvider, RoutingMatrixSection } from './ProvidersCard'
import { useRouting } from './queries'
import { RoutingForm } from './RoutingForm'

/** « Routage »: which flow takes an issue, and which provider answers a call. */
export function RoutingSection() {
  const routing = useRouting()
  return (
    <SectionShell title="Routage" description="Quel flow traite quelle issue, et quel fournisseur répond à quel appel.">
      <Group title="Issues vers flows">
        <Async query={routing} what="Routage">
          {(settings: RoutingSettings) => <RoutingForm settings={settings} />}
        </Async>
      </Group>
      <Group title="Appels vers fournisseurs">
        <ProvidersProvider>
          <RoutingMatrixSection />
        </ProvidersProvider>
      </Group>
    </SectionShell>
  )
}
