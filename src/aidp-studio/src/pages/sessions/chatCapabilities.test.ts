import { capabilitiesOf } from './chatCapabilities'

describe('capabilitiesOf', () => {
  it('limits gemini, frees claude and unknown runners', () => {
    expect(capabilitiesOf('gemini').modes).not.toContain('auto')
    expect(capabilitiesOf('gemini').note).toMatch(/manuelle/)
    expect(capabilitiesOf('antigravity').modes).toEqual(['bypass'])
    expect(capabilitiesOf('antigravity').note).toMatch(/manuelle/)
    expect(capabilitiesOf('hermes').modes).toEqual(['bypass'])
    expect(capabilitiesOf('claude').modes).toContain('auto')
    expect(capabilitiesOf('whatever').modes).toContain('auto')
    expect(capabilitiesOf(null).modes).toHaveLength(6)
  })
})
