import js from '@eslint/js'
import reactHooks from 'eslint-plugin-react-hooks'
import globals from 'globals'
import tseslint from 'typescript-eslint'

const NO_POLLING = [
  {
    selector: "CallExpression[callee.name='setInterval']",
    message: 'No polling: data refreshes through SSE; countdowns use the global Ticker (lib/ticker.ts).',
  },
  {
    selector: "Property[key.name='refetchInterval']",
    message: 'No polling: data refreshes through SSE invalidations.',
  },
]

const SHARED_HELPERS = [
  { selector: "MemberExpression[property.name='writeText']", message: 'Use copyText, copyOrTell or useCopy from lib/clipboard.' },
  { selector: "MemberExpression[object.name='localStorage']", message: 'Use readStored and writeStored from lib/storage.' },
  { selector: "MemberExpression[object.property.name='localStorage']", message: 'Use readStored and writeStored from lib/storage.' },
]

export default tseslint.config(
  { ignores: ['dist', 'node_modules', 'coverage'] },
  {
    files: ['**/*.{ts,tsx}'],
    extends: [js.configs.recommended, ...tseslint.configs.recommended],
    languageOptions: { ecmaVersion: 2022, globals: { ...globals.browser, ...globals.node } },
    plugins: { 'react-hooks': reactHooks },
    rules: {
      ...reactHooks.configs.recommended.rules,
      'no-restricted-syntax': ['error', ...NO_POLLING, ...SHARED_HELPERS],
    },
  },
  {
    files: ['src/**/*.tsx'],
    ignores: ['src/components/ui/**'],
    rules: {
      'no-restricted-syntax': [
        'error',
        ...NO_POLLING,
        ...SHARED_HELPERS,
        { selector: "JSXOpeningElement[name.name='button']", message: 'Use Button from components/ui/Button.' },
        { selector: "JSXOpeningElement[name.name='select']", message: 'Use Select from components/ui/Fields.' },
      ],
    },
  },
  {
    files: ['src/lib/ticker.ts', 'src/lib/clipboard.ts', 'src/lib/storage.ts', '**/*.test.{ts,tsx}', 'src/test/**'],
    rules: { 'no-restricted-syntax': 'off' },
  },
)
