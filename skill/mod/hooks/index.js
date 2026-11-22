// hooks.json takes one module path, so this fans out to both modules.
import { register as condense } from './condense.js'
import { register as usage } from './usage.js'

export const register = (on, options) => {
  condense(on, options)
  usage(on, options)
}
