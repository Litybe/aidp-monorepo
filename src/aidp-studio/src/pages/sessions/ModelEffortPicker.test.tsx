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

function setup(choices = flat, efforts: string[] = ['low', 'high']) {
  const onChangeModel = vi.fn()
  const onChangeEffort = vi.fn()
  render(<ModelEffortPicker choices={choices} modelId={choices[0]!.id} efforts={efforts} effort="high" onChangeModel={onChangeModel} onChangeEffort={onChangeEffort} />)
  const trigger = screen.getByRole('button', { name: "Changer de modèle et d'effort" })
  return { trigger, onChangeModel, onChangeEffort }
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

  it('selects an effort', () => {
    const { trigger, onChangeEffort } = setup()
    fireEvent.click(trigger)
    fireEvent.click(screen.getByRole('button', { name: 'low' }))
    expect(onChangeEffort).toHaveBeenCalledWith('low')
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
    screen.getByRole('button', { name: 'low' }).focus()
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
