import type { UnityRef } from '../sessions/unityRefs'
import { UnityAnimDetail, UnityAnimTab } from './UnityAnimTab'
import { UnityAnimatorDetail, UnityAnimatorTab } from './UnityAnimatorTab'
import { UnityAudioClip, UnityAudioTab } from './UnityAudioTab'
import { UnityBuildTab } from './UnityBuildTab'
import { UnityDataDetail, UnityDataTab } from './UnityDataTab'
import { UnityHealthTab } from './UnityHealthTab'
import { UnityLightLabTab, UnitySpriteLab } from './UnityLightLabTab'
import { UnityOpsTab } from './UnityPage'
import { UnityPaletteTab } from './UnityPaletteTab'
import { UnityPrefabDetail, UnityPrefabsTab } from './UnityPrefabsTab'
import { UnityScenesTab } from './UnityScenesTab'

/** The Unity page's own tool for a chat card: on its asset when the card names one, else the whole tab. Loaded on demand. */
export default function UnityToolView({ unityRef }: { unityRef: UnityRef }) {
  const { tool, path, script } = unityRef
  switch (tool) {
    case 'prefab':
      return path ? <UnityPrefabDetail path={path} /> : <UnityPrefabsTab />
    case 'light':
      return path ? <UnitySpriteLab path={path} /> : <UnityLightLabTab />
    case 'anim':
      return path ? <UnityAnimDetail path={path} /> : <UnityAnimTab />
    case 'animator':
      return path ? <UnityAnimatorDetail path={path} /> : <UnityAnimatorTab />
    case 'audio':
      return path ? <UnityAudioClip path={path} /> : <UnityAudioTab />
    case 'data':
      return script ? <UnityDataDetail script={script} /> : <UnityDataTab />
    case 'health':
      return <UnityHealthTab />
    case 'scenes':
      return <UnityScenesTab />
    case 'palette':
      return <UnityPaletteTab />
    case 'build':
      return <UnityBuildTab />
    case 'ops':
      return <UnityOpsTab />
  }
}
