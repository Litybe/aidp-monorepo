// hooks.json takes one module path, so this fans out to both modules.
import { register as condense } from './condense.js'
import { register as route } from './route.js'

export const register = (on, options) => {
  condense(on, options)
  route(on, options)
}
