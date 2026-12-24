import { useState } from 'react'

/** How many times `value` changed since the first render: a `key` that replays an entrance on each change, never on load. */
export function useChangeCount(value: unknown): number {
  const [state, setState] = useState({ value, count: 0 })
  if (state.value !== value) setState({ value, count: state.count + 1 })
  return state.count
}
