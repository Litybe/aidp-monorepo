import '@testing-library/jest-dom/vitest'
import { cleanup, configure } from '@testing-library/react'
import { afterEach } from 'vitest'
import { clearComposerDrafts } from '../pages/sessions/composerDrafts'

// Menus and dialogs load on demand: on a busy machine the first import takes more than the default second.
configure({ asyncUtilTimeout: 5000 })

afterEach(() => {
  cleanup()
  clearComposerDrafts()
  // The board remembers its view and filters: nothing may leak from one test to the next.
  globalThis.localStorage?.clear()
})
