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

  it('locks the slider in ultra and goes back to a level when it is switched off', () => {
    const { trigger, onChangeEffort } = setup(flat, ['low', 'high', 'ultra'], 'ultra')
    fireEvent.click(trigger)
    expect(screen.getByRole('slider', { name: 'Effort' })).toBeDisabled()
    fireEvent.click(screen.getByRole('switch', { name: 'Mode ultra' }))
    expect(onChangeEffort).toHaveBeenCalledWith('high')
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
