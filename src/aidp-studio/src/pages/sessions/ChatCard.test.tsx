import { QueryClientProvider } from '@tanstack/react-query'
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { testQueryClient } from '../../test/harness'
import { Markdown } from '../issue/markdown'
import { linesOfEvent } from '../issue/stream'
import { CARD_ACTION, ChatCard, ChatErrorLine, folderOf } from './ChatCard'
import { PermissionPrompt, permissionRequest } from './SessionPage'

const recorded = (event: Record<string, unknown>) => ({ type: 'event', event: { ts: 1, ...event } })

describe('ChatCard', () => {
  it('shows the family tile, a title that breaks after path separators, the meta, actions and tools', () => {
    render(
      <ChatCard family="unity" icon="unity" label="Carte" title="Assets/Prefabs/Hero.prefab" meta="Prefab Unity" actions={<button type="button" className={CARD_ACTION}>Afficher ici</button>} tools={<button type="button" aria-label="Copier" />} />,
    )
    const card = screen.getByRole('region', { name: 'Carte' })
    expect(card.querySelector('[aria-hidden="true"]')?.className).toContain('text-accent')
    expect(screen.getByText('Assets/Prefabs/Hero.prefab').querySelectorAll('wbr')).toHaveLength(2)
    expect(within(card).getByText('Prefab Unity')).toBeInTheDocument()
    expect(within(card).getByRole('button', { name: 'Afficher ici' })).toBeInTheDocument()
    expect(within(card).getByRole('button', { name: 'Copier' })).toBeInTheDocument()
  })

  it('takes the folder of a path', () => {
    expect(folderOf('D:/AIDP/out/rapport.html')).toBe('D:/AIDP/out')
    expect(folderOf('C:\\x\\y.txt')).toBe('C:\\x')
    expect(folderOf('rapport.html')).toBe('')
  })
})

describe('errors in the chat', () => {
  it('flags failed turns, daemon errors and failed stream-json results', () => {
    expect(linesOfEvent(recorded({ kind: 'turn_end', isError: true, result: 'boom' }))[0]).toMatchObject({ kind: 'result', isError: true, text: 'Erreur : boom' })
    expect(linesOfEvent(recorded({ kind: 'error', message: 'daemon perdu' }))[0]).toMatchObject({ isError: true })
    expect(linesOfEvent({ type: 'result', is_error: true, subtype: 'error_max_turns' })[0]).toMatchObject({ isError: true, text: 'Erreur : error_max_turns' })
    expect(linesOfEvent({ type: 'result', result: 'fini' })[0]?.isError).toBeUndefined()
  })

  it('shows a red card with the message and copies it', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    render(<ul><ChatErrorLine text="Erreur : la commande a échoué (code 1)" /></ul>)
    const card = screen.getByRole('listitem', { name: 'Erreur' })
    expect(card.className).toContain('border-err/45')
    expect(within(card).getByText('la commande a échoué (code 1)')).toBeInTheDocument()
    fireEvent.click(within(card).getByRole('button', { name: "Copier l'erreur" }))
    expect(writeText).toHaveBeenCalledWith('la commande a échoué (code 1)')
    expect(await within(card).findByRole('button', { name: 'Erreur copiée' })).toBeInTheDocument()
  })
})

describe('Markdown alerts', () => {
  it('give each kind its own colour', () => {
    render(<Markdown source={['> [!NOTE]', '> a', '', '> [!WARNING]', '> b', '', '> [!CAUTION]', '> c'].join('\n')} chat />)
    expect(screen.getByRole('note', { name: 'Note' }).className).toContain('border-l-code-n')
    expect(screen.getByRole('note', { name: 'Attention' }).className).toContain('border-l-code-k')
    expect(screen.getByRole('note', { name: 'Danger' }).className).toContain('border-l-err')
  })
})

describe('permission prompt', () => {
  it('reads the tool and what it will run', () => {
    expect(permissionRequest('Bash\n{"command":"npm run build","description":"Build"}')).toEqual({ tool: 'Bash', body: 'npm run build' })
    expect(permissionRequest('Edit\n{"file_path":"src/a.ts","old_string":"x"}')).toEqual({ tool: 'Edit', body: 'src/a.ts' })
    expect(permissionRequest('Mcp\n{"a":1}')).toEqual({ tool: 'Mcp', body: '{\n  "a": 1\n}' })
    expect(permissionRequest('Bash\n{"command":"ls -la …')).toEqual({ tool: 'Bash', body: '{"command":"ls -la …' })
    expect(permissionRequest('Bash')).toEqual({ tool: 'Bash', body: '' })
  })

  it('names the tool in its title and puts Autoriser after Refuser', async () => {
    render(
      <QueryClientProvider client={testQueryClient()}>
        <PermissionPrompt sessionId="s1" question="Allow this Claude action?" detail={'Bash\n{"command":"rm -rf build"}'} />
      </QueryClientProvider>,
    )
    const prompt = screen.getByRole('region', { name: "Demande d'autorisation" })
    expect(prompt.textContent).toContain("Autoriser l'outil Bash ?")
    expect(within(prompt).getByText('rm -rf build').tagName).toBe('PRE')
    await waitFor(() => expect(within(prompt).getAllByRole('button').map((button) => button.textContent)).toEqual(['Refuser', 'Autoriser']))
  })
})
