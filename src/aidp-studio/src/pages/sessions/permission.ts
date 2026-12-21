/** The daemon relays a tool permission prompt as a one-question `pendingQuestion` (`HostedPermissionWording`), worded `Allow this <provider> action?`. */
export const PERMISSION_QUESTION = /^Allow this .+ action\?$/
/** The answers a permission prompt takes (`hosted_permission::ALLOW` / `DENY`). */
export const ALLOW = 'Allow'
export const DENY = 'Deny'

/** True for the question of a tool permission prompt. */
export const isPermissionQuestion = (question: string): boolean => PERMISSION_QUESTION.test(question)
