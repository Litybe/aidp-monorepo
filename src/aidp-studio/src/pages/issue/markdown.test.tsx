import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import mermaid from 'mermaid'
import { CODE_ARTIFACT_MIN_LINES, isLocalPath, isShellLang, Markdown, MARKDOWN_MAX_CHARS, OpenLocalFileContext, parseMarkdown, renderInline, RunCommandContext, SessionIdContext } from './markdown'

vi.mock('@tanstack/react-router', () => ({ Link: ({ to, children }: { to: string; children: React.ReactNode }) => <a href={to}>{children}</a> }))
vi.mock('mermaid', () => ({ default: { initialize: vi.fn(), render: vi.fn(() => Promise.resolve({ svg: '<svg xmlns="http://www.w3.org/2000/svg"><text>ok</text></svg>' })) } }))

function hrefs(text: string): string[] {
  const { container } = render(<p>{renderInline(text)}</p>)
  return [...container.querySelectorAll('a')].map((a) => a.getAttribute('href') ?? '')
}

describe('renderInline links', () => {
  it('renders markdown links', () => {
    expect(hrefs('see [doc](https://a.io/x) now')).toEqual(['https://a.io/x'])
  })
  it('renders bare urls without trailing punctuation', () => {
    expect(hrefs('go to https://a.io/x, or http://b.io/y.')).toEqual(['https://a.io/x', 'http://b.io/y'])
    expect(hrefs('(see https://a.io/x)')).toEqual(['https://a.io/x'])
    expect(hrefs('https://a.io/w_(x)')).toEqual(['https://a.io/w_(x)'])
  })
})

describe('isLocalPath', () => {
  it('detects drive and absolute paths only', () => {
    expect(isLocalPath('W:/wt/a.png')).toBe(true)
    expect(isLocalPath('C:\\a\\b.png')).toBe(true)
    expect(isLocalPath('/home/a.png')).toBe(true)
    expect(isLocalPath('https://x/a.png')).toBe(false)
    expect(isLocalPath('a.png')).toBe(false)
  })
  it('hides local markdown images', () => {
    const { container } = render(<p>{renderInline('![t](W:/x/t.png)')}</p>)
    expect(container.textContent).toBe('')
  })
})

describe('Markdown task lists', () => {
  it('renders `- [ ]` and `- [x]` items as disabled checkboxes', () => {
    const { container } = render(<Markdown source={['- [ ] Détecter', '- [x] Animer', '- simple'].join(String.fromCharCode(10))} />)
    const boxes = [...container.querySelectorAll('input[type=checkbox]')] as HTMLInputElement[]
    expect(boxes.map((box) => box.checked)).toEqual([false, true])
    expect(boxes.every((box) => box.disabled)).toBe(true)
    expect(container.textContent).toBe('DétecterAnimersimple')
  })
})

describe('shell blocks', () => {
  const source = ['```bash', 'ls -la', '```', '', '```ts', 'const a = 1', '```'].join('\n')
  it('keeps the language of a fence', () => {
    expect(parseMarkdown(source).map((b) => (b.type === 'code' ? b.lang : null))).toEqual(['bash', 'ts'])
    expect(['bash', 'PS1', 'cmd', 'zsh'].every(isShellLang)).toBe(true)
    expect(isShellLang('ts')).toBe(false)
    expect(isShellLang(undefined)).toBe(false)
  })
  it('offers « Exécuter » only on shell blocks, and only with a callback', () => {
    const run = vi.fn()
    const { unmount } = render(<Markdown source={source} chat />)
    expect(screen.queryByRole('button', { name: 'Exécuter dans le terminal' })).toBeNull()
    unmount()
    render(
      <RunCommandContext.Provider value={run}>
        <Markdown source={source} chat />
      </RunCommandContext.Provider>,
    )
    fireEvent.click(screen.getByRole('button', { name: 'Exécuter dans le terminal' }))
    expect(run).toHaveBeenCalledWith('ls -la')
    expect(screen.getAllByRole('button', { name: 'Copier le code' })).toHaveLength(2)
  })
})

const NL = '\n'
const md = (...lines: string[]) => render(<Markdown source={lines.join(NL)} chat />).container

describe('1.1 inline', () => {
  it('renders strike, bold, italic and bold-italic', () => {
    const { container } = render(<p>{renderInline('~~old~~ **b** *i* ***bi***')}</p>)
    expect(container.querySelector('del')?.textContent).toBe('old')
    expect(container.querySelector('strong:not(:has(em))')?.textContent).toBe('b')
    expect(container.querySelector('em:not(strong em)')?.textContent).toBe('i')
    expect(container.querySelector('strong > em')?.textContent).toBe('bi')
  })
})

describe('1.2 alerts', () => {
  it('turns `> [!WARNING]` into a labelled note, not a quote', () => {
    const container = md('> [!WARNING]', '> Sauvegarde **avant**.')
    expect(container.querySelector('blockquote')).toBeNull()
    const note = screen.getByRole('note', { name: 'Attention' })
    expect(note.textContent).toContain('Sauvegarde avant.')
    expect(note.querySelector('svg')).not.toBeNull()
    expect(parseMarkdown('> [!TIP] ok')[0]).toMatchObject({ type: 'alert', kind: 'tip', text: 'ok' })
  })
})

describe('1.3 tables', () => {
  it('parses alignment, inline markdown and pads short rows', () => {
    const container = md('| a | b | c |', '| :--- | :---: | ---: |', '| **x** | y | z |', '| only |')
    const heads = [...container.querySelectorAll('th')]
    expect(heads.map((cell) => cell.style.textAlign)).toEqual(['left', 'center', 'right'])
    expect(container.querySelector('td strong')?.textContent).toBe('x')
    expect(container.querySelectorAll('tbody tr')).toHaveLength(2)
    expect(container.querySelectorAll('tbody tr:last-child td')).toHaveLength(3)
    expect(container.querySelector('.overflow-x-auto > table')).not.toBeNull()
  })
  it('keeps a lone pipe line as a paragraph', () => {
    expect(parseMarkdown('a | b').map((block) => block.type)).toEqual(['paragraph'])
  })
})

describe('1.5 syntax colours', () => {
  it('colours a known language without changing the text, and leaves unknown ones plain', async () => {
    const code = '{\n  "a": 1\n}'
    const container = md('```json', ...code.split(NL), '```', '', '```klingon', 'qapla', '```')
    await waitFor(() => expect(container.querySelectorAll('pre')[0]?.querySelectorAll('span').length).toBeGreaterThan(0))
    const pres = container.querySelectorAll('pre')
    expect(pres[0]?.textContent).toBe(code)
    expect(pres[1]?.querySelectorAll('span')).toHaveLength(0)
    expect(pres[1]?.textContent).toBe('qapla')
  })
  it('copies the exact text', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    md('```ts', '  const  a = 1', '```')
    fireEvent.click(screen.getByRole('button', { name: 'Copier le code' }))
    expect(writeText).toHaveBeenCalledWith('  const  a = 1')
    expect(await screen.findByRole('button', { name: 'Code copié' })).toBeDefined()
  })
})

describe('1.6 artefact card', () => {
  const long = Array.from({ length: CODE_ARTIFACT_MIN_LINES }, (_, row) => `// line ${row}`)
  it('folds a long finished block into a card that opens and closes', () => {
    const container = md('```ts', '// src/big.ts', ...long, '```')
    expect(container.querySelector('pre')).toBeNull()
    expect(screen.getByText('src/big.ts')).toBeDefined()
    expect(screen.getByRole('button', { name: 'Télécharger le code' })).toBeDefined()
    fireEvent.click(screen.getByRole('button', { name: 'Ouvrir' }))
    expect(container.querySelector('pre')?.className).toContain('max-h-96')
    fireEvent.click(screen.getByRole('button', { name: 'Replier' }))
    expect(container.querySelector('pre')).toBeNull()
  })
  it('keeps a short block inline', () => {
    expect(md('```ts', 'a', '```').querySelector('pre')).not.toBeNull()
  })
})

describe('1.8 safe html', () => {
  it('renders the allowed subset without attributes and escapes the rest', () => {
    const container = md('<details open><summary>Titre</summary>', '', 'corps <kbd onclick="x()">Ctrl</kbd> <mark>m</mark>', '', '</details>', '', 'a <script>alert(1)</script> <img src=x> <a href="javascript:void(0)">l</a> <b style="x">b</b>')
    expect(container.querySelector('details')?.hasAttribute('open')).toBe(true)
    expect(container.querySelector('summary')?.textContent).toBe('Titre')
    expect(container.querySelector('kbd')?.getAttributeNames()).toEqual(['class'])
    expect(container.querySelector('script, img, a, iframe')).toBeNull()
    expect(container.textContent).toContain('<script>alert(1)</script> <img src=x> <a href="javascript:void(0)">l</a>')
    expect(container.querySelector('b, strong')).not.toBeNull()
  })
  it('caps nesting at 6 levels', () => {
    const { container } = render(<p>{renderInline('<b><i><u><s><sup><sub><span>deep</span></sub></sup></s></u></i></b>')}</p>)
    expect(container.querySelector('span')).toBeNull()
    expect(container.textContent).toContain('<span>deep')
  })
})

describe('1.9 long message', () => {
  it('folds a message above the limit and shows it raw on demand', () => {
    const source = `# titre${NL}${'x'.repeat(MARKDOWN_MAX_CHARS + 5)}`
    const { container } = render(<Markdown source={source} chat />)
    expect(screen.getByText((text) => text.startsWith('Message long (200') && text.endsWith(' car.)'))).toBeDefined()
    expect(container.querySelector('pre')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Afficher' }))
    expect(container.querySelector('pre')?.textContent).toBe(source)
    expect(screen.queryByRole('heading')).toBeNull()
    expect(screen.getByRole('button', { name: 'Copier le message' })).toBeDefined()
  })
})

describe('2.1 http images', () => {
  it('renders a lazy no-referrer thumbnail, opens a lightbox, falls back on error', () => {
    const { container } = render(<p>{renderInline('![logo](https://e.io/a.png)')}</p>)
    const img = container.querySelector('img')
    expect(img?.getAttribute('loading')).toBe('lazy')
    expect(img?.getAttribute('referrerpolicy')).toBe('no-referrer')
    fireEvent.click(screen.getByRole('button', { name: 'logo' }))
    expect(screen.getByRole('dialog')).toBeDefined()
    fireEvent.keyDown(document, { key: 'Escape' })
    expect(screen.queryByRole('dialog')).toBeNull()
    fireEvent.error(container.querySelector('img') as HTMLImageElement)
    expect(container.querySelector('img')).toBeNull()
    expect(container.querySelector('a')?.getAttribute('href')).toBe('https://e.io/a.png')
  })
})

describe('4.3 local file links', () => {
  const link = (url: string) => renderInline(`[${url.split('/').pop()}](${url})`)
  it('never renders a file:// anchor; opens clean paths through the context', () => {
    const open = vi.fn()
    const { container } = render(
      <OpenLocalFileContext.Provider value={open}>
        <p>{link('file:///C:/a/b.ts')}</p>
        <p>{link('src/foo/bar.ts:42')}</p>
        <p>{link('/home/u/x.md')}</p>
      </OpenLocalFileContext.Provider>,
    )
    expect(container.querySelector('a')).toBeNull()
    for (const button of screen.getAllByTitle("Ouvrir l'aperçu")) fireEvent.click(button)
    expect(open.mock.calls.map((call) => call[0])).toEqual(['C:/a/b.ts', 'src/foo/bar.ts', '/home/u/x.md'])
  })
  it('falls back to inert code without a context', () => {
    const { container } = render(<p>{link('file:///C:/a/b.ts')}</p>)
    expect(container.querySelector('a, button')).toBeNull()
    expect(container.querySelector('code')?.textContent).toBe('b.ts')
  })
})

describe('9.3 streaming', () => {
  const source = ['```ts', 'const a = 1', '```'].join(NL)
  it('keeps code plain with a label and never folds while streaming', async () => {
    const big = ['```ts', ...Array.from({ length: CODE_ARTIFACT_MIN_LINES + 2 }, () => 'a'), '```'].join(NL)
    const { container, rerender } = render(<Markdown source={big} chat streaming />)
    expect(screen.getByText('En cours…')).toBeDefined()
    expect(container.querySelector('pre')?.querySelectorAll('span')).toHaveLength(0)
    expect(screen.queryByRole('button', { name: 'Ouvrir' })).toBeNull()
    rerender(<Markdown source={big} chat />)
    expect(screen.queryByText('En cours…')).toBeNull()
    expect(screen.getByRole('button', { name: 'Ouvrir' })).toBeDefined()
    rerender(<Markdown source={source} chat />)
    await waitFor(() => expect(container.querySelector('pre span')).not.toBeNull())
  })
})

describe('4.3 undecodable path', () => {
  it('keeps a literal % without throwing', () => {
    const open = vi.fn()
    render(
      <OpenLocalFileContext.Provider value={open}>
        <p>{renderInline('[100%.txt](/home/u/100%.txt)')}</p>
      </OpenLocalFileContext.Provider>,
    )
    fireEvent.click(screen.getByTitle("Ouvrir l'aperçu"))
    expect(open).toHaveBeenCalledWith('/home/u/100%.txt')
  })
})

describe('1.4 math', () => {
  it('keeps currencies as text and renders real inline math', async () => {
    const { container } = render(<p>{renderInline('coûte $5, ou $10 et $20, soit $100 ; mais $x^2$ oui')}</p>)
    expect(container.textContent).toContain('$5, ou $10 et $20, soit $100')
    await waitFor(() => expect(container.querySelectorAll('.katex')).toHaveLength(1))
    expect(container.querySelector('code')).toBeNull()
  })
  it('parses single and multi-line $$ blocks and fenced math', async () => {
    expect(parseMarkdown('$$a+b$$').map((b) => (b.type === 'math' ? b.text : b.type))).toEqual(['a+b'])
    expect(parseMarkdown(['$$', 'x = 1', '$$'].join(NL))[0]).toMatchObject({ type: 'math', text: 'x = 1' })
    expect(parseMarkdown('$$ ouvert sans fin').map((b) => b.type)).toEqual(['paragraph'])
    const container = md('$$\\frac{a}{b}$$', '', '```latex', 'E=mc^2', '```')
    await waitFor(() => expect(container.querySelectorAll('.katex-display')).toHaveLength(2))
    expect(container.querySelectorAll('.overflow-x-auto.text-center')).toHaveLength(2)
  })
  it('shows the raw source while streaming', () => {
    const { container } = render(<Markdown source="$$x^2$$" chat streaming />)
    expect(container.querySelector('pre')?.textContent).toBe('x^2')
    expect(container.querySelector('.katex')).toBeNull()
  })
})

describe('1.7 mermaid and svg', () => {
  Object.assign(URL, { createObjectURL: vi.fn(() => 'blob:x'), revokeObjectURL: vi.fn() })
  const dangerous = '<svg width="10"><script>alert(1)</script></svg>'
  it('renders a mermaid preview as an <img>, toggles to source', async () => {
    const container = md('```mermaid', 'graph TD; A-->B', '```')
    await waitFor(() => expect(container.querySelector('img')?.getAttribute('src')).toBe('blob:x'))
    // The card's icons are decorative (aria-hidden); the diagram itself is never inlined as svg markup.
    expect(container.querySelector('svg:not([aria-hidden="true"]), script')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Source' }))
    expect(container.querySelector('pre')?.textContent).toBe('graph TD; A-->B')
    expect(container.querySelector('img')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Aperçu' }))
    fireEvent.click(await screen.findByTitle('Agrandir'))
    expect(screen.getByRole('dialog')).toBeDefined()
  })
  it('shows raw source and « En cours… » while streaming', () => {
    const { container } = render(<Markdown source={['```mermaid', 'graph TD; A-->B', '```'].join(NL)} chat streaming />)
    expect(screen.getByText('En cours…')).toBeDefined()
    expect(container.querySelector('pre')?.textContent).toBe('graph TD; A-->B')
    expect(screen.queryByRole('button', { name: 'Aperçu' })).toBeNull()
  })
  it('falls back to the source when mermaid rejects', async () => {
    vi.mocked(mermaid.render).mockRejectedValueOnce(new Error('Parse error'))
    const container = md('```mermaid', 'nope', '```')
    expect(await screen.findByText('Rendu impossible — source affichée')).toBeDefined()
    expect(container.querySelector('pre')?.textContent).toBe('nope')
    expect(container.querySelector('img')).toBeNull()
  })
  it('previews a short svg inline (never as markup) and folds a long one', async () => {
    const short = md('```svg', dangerous, '```')
    await waitFor(() => expect(short.querySelector('img')).not.toBeNull())
    expect(short.querySelector('script')).toBeNull()
    expect(URL.createObjectURL).toHaveBeenCalledWith(expect.objectContaining({ type: 'image/svg+xml;charset=utf-8' }))
    fireEvent.click(screen.getByRole('button', { name: 'Source' }))
    expect(short.querySelector('pre')?.textContent).toBe(dangerous)
    expect(screen.queryByRole('button', { name: 'Ouvrir' })).toBeNull()
  })
  it('folds a long svg into a card', async () => {
    const body = Array.from({ length: CODE_ARTIFACT_MIN_LINES }, (_, row) => `<rect x="${row}"/>`)
    const container = md('```svg', '<svg>', ...body, '</svg>', '```')
    expect(container.querySelector('pre, img')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Ouvrir' }))
    await waitFor(() => expect(container.querySelector('img')).not.toBeNull())
    expect(screen.getByRole('button', { name: 'Replier' })).toBeDefined()
  })
  it('leaves mermaid and svg fences raw outside chat', () => {
    const { container } = render(<Markdown source={['```mermaid', 'graph TD', '```'].join(NL)} />)
    expect(container.querySelector('pre')?.textContent).toBe('graph TD')
    expect(screen.queryByRole('button')).toBeNull()
  })
})

describe('renderInline code vs math', () => {
  it('keeps `$a$ et $b$` as one inline code', () => {
    const { container } = render(<p>{renderInline('`$a$ et $b$`')}</p>)
    expect(container.querySelector('code')?.textContent).toBe('$a$ et $b$')
  })
})

describe('MEDIA: lines', () => {
  const show = (source: string, id: string | null = 's1') => render(<SessionIdContext.Provider value={id}><Markdown source={source} chat /></SessionIdContext.Provider>)
  it('shows a card per kind and nothing for an image', () => {
    const { container } = show('MEDIA:/a/x.mp3\n\nMEDIA:/a/x.mp4\n\nMEDIA:/a/x.zip\n\nMEDIA:/a/dir/\n\nMEDIA:/a/x.png')
    expect(container.querySelector('audio')).not.toBeNull()
    expect(container.querySelector('video')).not.toBeNull()
    expect(screen.getByText('x.zip')).toBeInTheDocument()
    expect(screen.getByText('dir')).toBeInTheDocument()
    expect(container.querySelector('img')).toBeNull()
    expect(screen.queryByText(/x\.png/)).toBeNull()
  })
  it('keeps the plain text without a session', () => {
    show('MEDIA:/a/x.mp3', null)
    expect(screen.getByText('MEDIA:/a/x.mp3')).toBeInTheDocument()
  })
  it('ignores a MEDIA line inside a fence', () => {
    expect(parseMarkdown('```\nMEDIA:/a/x.mp3\n```').map((b) => b.type)).toEqual(['code'])
  })
})

describe('Lot 6 directives', () => {
  it('parses preview, cards and bare embeds', () => {
    expect(parseMarkdown('::preview{file="a.html"}\n::preview{file=\'b.htm\'}')).toEqual([{ type: 'preview', file: 'a.html' }, { type: 'preview', file: 'b.htm' }])
    expect(parseMarkdown('::theme\n::card{type="theme"}\n::connections\n::card{type="connections"}').map((b) => (b as { card?: string }).card)).toEqual(['theme', 'theme', 'connections', 'connections'])
    expect(parseMarkdown('https://youtu.be/abcdef12345')[0]).toMatchObject({ type: 'embed' })
    expect(parseMarkdown('voir https://youtu.be/abcdef12345')[0]).toMatchObject({ type: 'paragraph' })
  })
  it('renders cards, consent embed and PR chip', () => {
    const { container } = render(<Markdown source={'::theme\n\n::connections\n\nhttps://youtu.be/abcdef12345\n\nvoir https://github.com/a/b/pull/12'} />)
    expect(screen.getByRole('button', { name: 'Sombre' })).toBeInTheDocument()
    expect(screen.getByText('Connexions & configuration')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: "Charger l'aperçu" })).toBeInTheDocument()
    expect(container.querySelector('iframe')).toBeNull()
    expect(screen.getByRole('link', { name: 'a/b#12' })).toBeInTheDocument()
  })
})
