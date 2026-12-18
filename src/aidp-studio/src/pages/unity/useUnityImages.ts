import { useEffect, useState } from 'react'
import { useActiveProjectParam } from '../../components/ProjectSelector'
import { fetchUnityFile } from './queries'

/** The bitmaps of texture `paths` under `Assets/`, loaded once each; a missing file is just absent. */
export function useUnityImages(paths: string[]): Map<string, ImageBitmap> {
  const { project } = useActiveProjectParam()
  const [images, setImages] = useState<Map<string, ImageBitmap>>(new Map())
  const key = [...new Set(paths)].sort().join('|')
  useEffect(() => {
    const controller = new AbortController()
    const wanted = key ? key.split('|') : []
    void Promise.allSettled(wanted.map(async (path) => [path, await createImageBitmap(await fetchUnityFile(project, path, controller.signal))] as const)).then((results) => {
      if (controller.signal.aborted) return
      const loaded = new Map<string, ImageBitmap>()
      for (const result of results) if (result.status === 'fulfilled') loaded.set(result.value[0], result.value[1])
      setImages(loaded)
    })
    return () => controller.abort()
  }, [project, key])
  return images
}
