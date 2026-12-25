import userEvent from '@testing-library/user-event'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { ModelEffortPicker } from './ModelEffortPicker'
import { getUiPrefs, resetUiPrefs } from '../../api/uiPrefs'

const flat = [
  { id: 'sonnet', label: 'Sonnet', efforts: ['low', 'high'] },
  { id: 'opus', label: 'Opus', efforts: ['low', 'high'] },
]
const hermes = [
  { id: 'anthropic:opus', label: 'Opus', efforts: [] },
  { id: 'openai:gpt', label: 'GPT', efforts: [] },
]

function setup(choices = flat, efforts: string[] = ['low', 'high'], effort = 'high') {
  const onChangeModel = vi.fn()
  const onChangeEffort = vi.fn()
  const onRefresh = vi.fn()
  render(<ModelEffortPicker choices={choices} modelId={choices[0]!.id} efforts={efforts} effort={effort} onChangeModel={onChangeModel} onChangeEffort={onChangeEffort} onRefresh={onRefresh} refreshing={false} />)
  const trigger = screen.getByRole('button', { name: "Changer de modèle et d'effort" })
  return { trigger, onChangeModel, onChangeEffort, onRefresh }
}

describe('ModelEffortPicker', () => {
  it('shows model and effort, opens and closes the card', async () => {
    const { trigger } = setup()
    expect(trigger.textContent).toContain('Sonnet')
    expect(trigger.textContent).toContain('high')
    expect(screen.queryByRole('dialog')).toBeNull()
    fireEvent.click(trigger)
    expect(screen.getByRole('dialog')).toBeTruthy()
    expect(trigger.getAttribute('aria-expanded')).toBe('true')
    await userEvent.click(document.body)
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('selects a model and closes', () => {
    const { trigger, onChangeModel } = setup()
    fireEvent.click(trigger)
    fireEvent.click(screen.getByRole('button', { name: 'Opus' }))
    expect(onChangeModel).toHaveBeenCalledWith('opus')
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('sends the effort of the slider once it is released', () => {
    const { trigger, onChangeEffort } = setup(flat, ['none', 'minimal', 'low', 'high'])
    fireEvent.click(trigger)
    const slider = screen.getByRole('slider', { name: 'Effort' })
    expect(slider).toHaveValue('3')
    fireEvent.change(slider, { target: { value: '1' } })
    fireEvent.change(slider, { target: { value: '0' } })
    expect(slider).toHaveAttribute('aria-valuetext', 'none')
    expect(onChangeEffort).not.toHaveBeenCalled()
    fireEvent.pointerUp(slider)
    fireEvent.blur(slider)
    expect(onChangeEffort.mock.calls).toEqual([['none']])
  })

  it('keeps an effort set from the keyboard when the card closes', async () => {
    const { trigger, onChangeEffort } = setup()
    fireEvent.click(trigger)
    const slider = screen.getByRole('slider', { name: 'Effort' })
    slider.focus()
    fireEvent.change(slider, { target: { value: '0' } })
    await userEvent.keyboard('{Escape}')
    await waitFor(() => expect(onChangeEffort.mock.calls).toEqual([['low']]))
  })

  it('offers ultra as a switch, only when the model has it', () => {
    const { trigger, onChangeEffort } = setup(flat, ['low', 'high', 'ultra'])
    fireEvent.click(trigger)
    expect(screen.getByRole('slider', { name: 'Effort' })).toHaveAttribute('max', '1')
    fireEvent.click(screen.getByRole('switch', { name: 'Mode ultra' }))
    expect(onChangeEffort).toHaveBeenCalledWith('ultra')
  })

  it('keeps the slider unlocked on the remembered level in ultra and exits ultra when picking a notch', () => {
    const levels = ['none', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max', 'ultra']
    const onChangeEffort = vi.fn()
    const { rerender } = render(
      <ModelEffortPicker
        choices={[{ id: 'sonnet', label: 'Sonnet', efforts: levels, defaultEffort: 'medium' }]}
        modelId="sonnet"
        efforts={levels}
        effort="low"
        onChangeModel={vi.fn()}
        onChangeEffort={onChangeEffort}
        onRefresh={vi.fn()}
        refreshing={false}
      />,
    )
    fireEvent.click(screen.getByRole('button', { name: "Changer de modèle et d'effort" }))
    // Toggle Ultra ON from 'low'
    fireEvent.click(screen.getByRole('switch', { name: 'Mode ultra' }))
    expect(onChangeEffort).toHaveBeenLastCalledWith('ultra')

    rerender(
      <ModelEffortPicker
        choices={[{ id: 'sonnet', label: 'Sonnet', efforts: levels, defaultEffort: 'medium' }]}
        modelId="sonnet"
        efforts={levels}
        effort="ultra"
        onChangeModel={vi.fn()}
        onChangeEffort={onChangeEffort}
        onRefresh={vi.fn()}
        refreshing={false}
      />,
    )
    const slider = screen.getByRole('slider', { name: 'Effort' })
    expect(slider).not.toBeDisabled()
    expect(slider).toHaveValue('2')
    expect(slider).toHaveAttribute('data-ultra', 'true')
    expect(slider).toHaveAttribute('aria-valuetext', 'ultra')

    // Switching Ultra OFF restores 'low' (beforeUltra)
    fireEvent.click(screen.getByRole('switch', { name: 'Mode ultra' }))
    expect(onChangeEffort).toHaveBeenLastCalledWith('low')

    // Clicking a notch directly while in Ultra leaves Ultra and commits that level
    fireEvent.click(screen.getByRole('button', { name: 'xhigh' }))
    expect(onChangeEffort).toHaveBeenLastCalledWith('xhigh')

    // Dragging a notch from Ultra commits only on release
    onChangeEffort.mockClear()
    fireEvent.change(slider, { target: { value: '4' } })
    expect(onChangeEffort).not.toHaveBeenCalled()
    fireEvent.pointerUp(slider)
    expect(onChangeEffort).toHaveBeenCalledWith('high')
  })

  it('leaves ultra on a press of the notch already under the thumb', () => {
    const { trigger, onChangeEffort } = setup(flat, ['low', 'high', 'ultra'], 'ultra')
    fireEvent.click(trigger)
    const slider = screen.getByRole('slider', { name: 'Effort' })
    expect(slider).toHaveValue('1')
    fireEvent.pointerUp(slider)
    expect(onChangeEffort.mock.calls).toEqual([['high']])
  })

  it('keeps the chosen notch while the daemon has not answered', () => {
    const { trigger, onChangeEffort } = setup(flat, ['low', 'high'], 'high')
    fireEvent.click(trigger)
    const slider = screen.getByRole('slider', { name: 'Effort' })
    fireEvent.change(slider, { target: { value: '0' } })
    fireEvent.pointerUp(slider)
    expect(onChangeEffort.mock.calls).toEqual([['low']])
    expect(slider).toHaveValue('0')

    fireEvent.click(screen.getByRole('button', { name: 'high' }))
    expect(onChangeEffort.mock.calls).toEqual([['low'], ['high']])
    expect(slider).toHaveValue('1')
  })

  it('returns to the notch when ultra was asked but not confirmed', () => {
    const { trigger, onChangeEffort } = setup(flat, ['low', 'high', 'ultra'], 'high')
    fireEvent.click(trigger)
    fireEvent.click(screen.getByRole('switch', { name: 'Mode ultra' }))
    fireEvent.click(screen.getByRole('button', { name: 'high' }))
    expect(onChangeEffort.mock.calls).toEqual([['ultra'], ['high']])
  })

  it('renders short clickable tick labels with full names and handles a single effort level', () => {
    const levels = ['none', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max']
    const { trigger, onChangeEffort } = setup(flat, levels, 'low')
    fireEvent.click(trigger)
    expect(screen.getByText('min')).toBeInTheDocument()
    expect(screen.getByText('med')).toBeInTheDocument()
    expect(screen.getByText('xh')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'medium' }))
    expect(onChangeEffort).toHaveBeenCalledWith('medium')

    const onSingle = vi.fn()
    render(
      <ModelEffortPicker
        choices={[{ id: 'one', label: 'One', efforts: ['high'] }]}
        modelId="one"
        efforts={['high']}
        effort="high"
        onChangeModel={vi.fn()}
        onChangeEffort={onSingle}
        onRefresh={vi.fn()}
        refreshing={false}
      />,
    )
    const triggers = screen.getAllByRole('button', { name: "Changer de modèle et d'effort" })
    fireEvent.click(triggers[1]!)
    expect(screen.getAllByRole('slider', { name: 'Effort' }).at(-1)).toHaveAttribute('max', '0')
  })

  it('refreshes the models, even with an empty list', () => {
    const onRefresh = vi.fn()
    render(<ModelEffortPicker choices={[]} modelId={null} efforts={[]} effort="" onChangeModel={vi.fn()} onChangeEffort={vi.fn()} onRefresh={onRefresh} refreshing={false} />)
    fireEvent.click(screen.getByRole('button', { name: "Changer de modèle et d'effort" }))
    fireEvent.click(screen.getByRole('button', { name: 'Actualiser la liste des modèles' }))
    expect(onRefresh).toHaveBeenCalledOnce()
    expect(screen.queryByRole('switch', { name: 'Mode ultra' })).toBeNull()
  })

  it('groups Hermes models by provider and hides effort without levels', () => {
    const { trigger } = setup(hermes, [])
    fireEvent.click(trigger)
    expect(screen.getByText('anthropic')).toBeTruthy()
    expect(screen.getByText('openai')).toBeTruthy()
    expect(screen.queryByText('Effort')).toBeNull()
  })

  it('closes on Escape', async () => {
    const { trigger } = setup()
    fireEvent.click(trigger)
    screen.getByRole('slider', { name: 'Effort' }).focus()
    await userEvent.keyboard('{Escape}')
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    await waitFor(() => expect(trigger).toHaveFocus())
  })

  it('folds and unfolds a provider group from its header', () => {
    const { trigger } = setup(hermes, [])
    fireEvent.click(trigger)
    expect(screen.queryByRole('button', { name: 'GPT' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: /openai/ }))
    expect(screen.getByRole('button', { name: 'GPT' })).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: /anthropic/ }))
    expect(screen.queryByRole('button', { name: 'Opus' })).toBeNull()
  })

  it('stars a model: favourites go first in their provider and persist', () => {
    localStorage.clear()
    resetUiPrefs()
    const { trigger } = setup()
    fireEvent.click(trigger)
    fireEvent.click(screen.getByRole('button', { name: 'Ajouter Opus aux favoris' }))
    expect(getUiPrefs().favoriteModels).toEqual(['opus'])
    const names = screen.getAllByRole('button', { name: /^(Sonnet|Opus)$/ }).map((b) => b.textContent)
    expect(names[0]).toContain('Opus')
    fireEvent.click(screen.getByRole('button', { name: 'Retirer Opus des favoris' }))
    expect(getUiPrefs().favoriteModels).toEqual([])
  })
})
