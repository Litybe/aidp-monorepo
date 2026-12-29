import { describe, expect, it } from 'vitest'
import { unwrapHubCall } from './stream'

describe('hub mcp_call', () => {
  const input = { server: 'unity-mcp', tool: 'Unity_RunCommand', arguments: { Code: 'x' } }

  it.each(['mcp__hub__mcp_call', 'mcp__editor_hub_1a2b3c__mcp_call', 'mcp_hub_mcp_call'])('reads %s as the upstream call', (name) => {
    expect(unwrapHubCall(name, input)).toEqual({ name: 'mcp__unity-mcp__Unity_RunCommand', input: { Code: 'x' } })
  })

  it('reads the arguments Hermes ACP records as content text', () => {
    const acp = { title: 'mcp__editor_hub_1a2b3c__mcp_call', kind: 'other', content: [{ type: 'content', content: { type: 'text', text: JSON.stringify(input) } }] }
    expect(unwrapHubCall(acp.title, acp)).toEqual({ name: 'mcp__unity-mcp__Unity_RunCommand', input: { Code: 'x' } })
  })

  it('leaves any other tool as it is', () => {
    expect(unwrapHubCall('mcp__hub__mcp_search', input)).toEqual({ name: 'mcp__hub__mcp_search', input })
  })
})
