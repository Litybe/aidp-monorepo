import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { dismissToast, useToasts } from '../lib/toast'
import { mockApi, renderPage } from '../test/harness'
import { RefreshQuotasButton } from './RefreshQuotasButton'

function clearToasts() {
  const ids: number[] = []
  function Probe() {
    for (const toast of useToasts()) ids.push(toast.id)
    return null
  }
  const { unmount } = render(<Probe />)
  unmount()
  for (const id of ids) dismissToast(id)
}

function ToastObserver() {
  const toasts = useToasts()
  return (
    <div data-testid="toasts">
      {toasts.map((toast) => (
        <span key={toast.id}>{toast.text}</span>
      ))}
    </div>
  )
}

function Harness({ mode }: { mode: 'label' | 'icon' }) {
  return (
    <>
      <RefreshQuotasButton mode={mode} />
      <ToastObserver />
    </>
  )
}

describe('RefreshQuotasButton', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    clearToasts()
  })

  it('posts to /usage/provider-quotas/refresh and disables while in flight', async () => {
    let resolveResponse!: (res: Response) => void
    const fetchSpy = vi.fn().mockImplementation(
      () =>
        new Promise<Response>((resolve) => {
          resolveResponse = resolve
        }),
    )
    vi.stubGlobal('fetch', fetchSpy)
    renderPage(() => <Harness mode="label" />, { pattern: '/', url: '/' })
    const button = await screen.findByRole('button', { name: 'Actualiser les quotas' })
    expect(button).toHaveTextContent('Actualiser')
    fireEvent.click(button)
    await waitFor(() => expect(button).toBeDisabled())
    expect(button).toHaveAttribute('aria-busy', 'true')
    expect(button).toHaveTextContent('Actualisation…')
    resolveResponse(
      new Response(JSON.stringify({ providers: [], subscriptions: [] }), {
        status: 200,
        headers: { 'content-type': 'application/json' },
      }),
    )
    await waitFor(() => expect(button).not.toBeDisabled())
    expect(fetchSpy).toHaveBeenCalledWith(
      expect.stringContaining('/usage/provider-quotas/refresh'),
      expect.objectContaining({ method: 'POST' }),
    )
  })

  it('shows an error toast when the refresh endpoint fails', async () => {
    mockApi({
      'POST /usage/provider-quotas/refresh': { status: 500, body: { error: 'sonde HS' } },
    })
    renderPage(() => <Harness mode="icon" />, { pattern: '/', url: '/' })
    fireEvent.click(await screen.findByRole('button', { name: 'Actualiser les quotas' }))
    expect(await screen.findByText(/Actualisation des quotas impossible : sonde HS/)).toBeInTheDocument()
  })
})
