import '@testing-library/jest-dom/vitest'
import { cleanup } from '@testing-library/react'
import { afterEach } from 'vitest'

afterEach(() => {
  cleanup()
  // The board remembers its view and filters: nothing may leak from one test to the next.
  globalThis.localStorage?.clear()
})
