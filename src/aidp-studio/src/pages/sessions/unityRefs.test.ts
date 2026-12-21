import { describe, expect, it } from 'vitest'
import { assetPathOf, parseUnityDirective, projectOfPath, toolOfAsset, unityRefKey, unityRefsOf } from './unityRefs'

describe('Unity assets in a message', () => {
  it('maps each inspected extension to its tool', () => {
    expect(toolOfAsset('Assets/Hero.prefab')).toBe('prefab')
    expect(toolOfAsset('Assets/Walk.anim')).toBe('anim')
    expect(toolOfAsset('Assets/Hero.controller')).toBe('animator')
    expect(toolOfAsset('Assets/hero.PNG')).toBe('light')
    expect(toolOfAsset('Assets/jump.aiff')).toBe('audio')
    expect(toolOfAsset('Assets/Player.cs')).toBeNull()
  })

  it('brings any path back to Assets/', () => {
    expect(assetPathOf('Assets/A/b.prefab')).toBe('Assets/A/b.prefab')
    expect(assetPathOf('@Assets/A/b.prefab')).toBe('Assets/A/b.prefab')
    expect(assetPathOf('D:\\Game\\Assets\\A\\b.prefab')).toBe('Assets/A/b.prefab')
    expect(assetPathOf('/home/g/Assets/b.anim')).toBe('Assets/b.anim')
    expect(assetPathOf('src/b.prefab')).toBeNull()
  })

  it('finds cited assets once, in order, at most three', () => {
    const text = [
      'Corrigé `Assets/Prefabs/Hero.prefab` et @Assets/Anims/Walk.anim.',
      'Voir D:\\Game\\Assets\\Sprites\\hero_idle.png, puis Assets/Prefabs/Hero.prefab encore.',
      'Pas Assets/Prefabs/Hero.prefab.meta ni MyAssets/x.prefab ni Assets/Player.cs.',
      'Et Assets/Audio/jump.wav',
    ].join('\n')
    expect(unityRefsOf(text)).toEqual([
      { tool: 'prefab', path: 'Assets/Prefabs/Hero.prefab' },
      { tool: 'anim', path: 'Assets/Anims/Walk.anim' },
      { tool: 'light', path: 'Assets/Sprites/hero_idle.png' },
    ])
    expect(unityRefsOf('rien ici')).toEqual([])
  })

  it('leaves out the cards already shown before counting three', () => {
    const text = 'Assets/A.prefab, Assets/B.prefab, Assets/C.prefab et Assets/D.prefab'
    expect(unityRefsOf(text, new Set([unityRefKey({ tool: 'prefab', path: 'Assets/A.prefab' })])).map((ref) => ref.path)).toEqual(['Assets/B.prefab', 'Assets/C.prefab', 'Assets/D.prefab'])
  })

  it('stays fast on a long text built to stall it', () => {
    const started = performance.now()
    unityRefsOf('Assets/'.repeat(20_000))
    parseUnityDirective(`::unity{${'a'.repeat(1_900)}}`)
    expect(performance.now() - started).toBeLessThan(500)
  })
})

describe('::unity directive', () => {
  it('reads the tool, the asset and the script', () => {
    expect(parseUnityDirective('::unity{tool="prefab" path="Assets/Prefabs/Hero.prefab"}')).toEqual({ tool: 'prefab', path: 'Assets/Prefabs/Hero.prefab' })
    expect(parseUnityDirective(" ::unity{path='D:\\Game\\Assets\\Walk.anim'} ")).toEqual({ tool: 'anim', path: 'Assets/Walk.anim' })
    expect(parseUnityDirective('::unity{tool="data" script="EnemyStats"}')).toEqual({ tool: 'data', script: 'EnemyStats' })
    expect(parseUnityDirective('::unity{tool="Light-Lab"}')).toEqual({ tool: 'light' })
    expect(parseUnityDirective('::unity{tool="health"}')).toEqual({ tool: 'health' })
    expect(parseUnityDirective('::unity')).toEqual({ tool: 'ops' })
  })

  it('ignores anything else', () => {
    expect(parseUnityDirective('::unity{tool="nope"}')).toBeNull()
    expect(parseUnityDirective('voir ::unity{tool="health"}')).toBeNull()
    expect(parseUnityDirective('::preview{file="a.html"}')).toBeNull()
    expect(parseUnityDirective(`::unity{tool="health" note="${'x'.repeat(2_000)}"}`)).toBeNull()
  })
})

describe('project of a session', () => {
  const projects = [
    { id: 'game', path: 'D:\\Game' },
    { id: 'tools', path: 'D:/Game/Tools/' },
    { id: 'other', path: 'D:/Other' },
  ]
  it('takes the deepest registered project holding the directory', () => {
    expect(projectOfPath(projects, 'd:/game/Assets')).toBe('game')
    expect(projectOfPath(projects, 'D:\\Game\\Tools\\x')).toBe('tools')
    expect(projectOfPath(projects, 'D:/Gamex')).toBeNull()
    expect(projectOfPath(projects, null)).toBeNull()
  })
})
