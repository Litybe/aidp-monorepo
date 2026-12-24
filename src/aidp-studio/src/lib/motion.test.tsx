import { act, render, renderHook, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { Flip } from '../components/ui/Flip'
import { conversationSlide, leavePop } from './motion'
import { useChangeCount } from './useChangeCount'

const played: { el: Element; frames: Keyframe[] }[] = []

function withAnimations() {
  Element.prototype.animate = function (this: Element, frames: Keyframe[]) {
    played.push({ el: this, frames })
    return {} as Animation
  } as typeof Element.prototype.animate
}

afterEach(() => {
  played.length = 0
  delete (Element.prototype as Partial<Element>).animate
  document.querySelectorAll('.anim-copy').forEach((copy) => copy.remove())
})

describe('conversationSlide', () => {
  it('pushes into a conversation, pops out of it, and leaves other moves alone', () => {
    expect(conversationSlide('/sessions', '/sessions/a')).toBe('push')
    expect(conversationSlide('/sessions/a', '/sessions')).toBe('pop')
    expect(conversationSlide('/sessions/a', '/sessions/b')).toBeNull()
    expect(conversationSlide('/', '/board')).toBeNull()
    expect(conversationSlide(undefined, '/sessions/a')).toBeNull()
  })
})

describe('leavePop', () => {
  it('shows an inert copy of the removed element until its exit ends', async () => {
    withAnimations()
    const { rerender } = render(<div ref={leavePop}>menu</div>)
    rerender(<div ref={leavePop} className="open">menu</div>)
    await act(async () => {})
    expect(document.querySelector('.anim-copy')).toBeNull()
    rerender(<p>rien</p>)
    await act(async () => {})
    const copy = document.querySelector<HTMLElement>('.anim-copy')
    expect(copy).toHaveTextContent('menu')
    expect(copy).toHaveAttribute('aria-hidden', 'true')
    await waitFor(() => expect(document.querySelector('.anim-copy')).toBeNull())
  })

  it('removes at once when the browser cannot animate', async () => {
    const { rerender } = render(<div ref={leavePop}>menu</div>)
    rerender(<p>rien</p>)
    await act(async () => {})
    expect(document.querySelector('.anim-copy')).toBeNull()
  })
})

describe('Flip', () => {
  it('slides an item that moved, and flies a copy of one that changed column', () => {
    withAnimations()
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
      const column = Number(this.closest('section')?.dataset['flipGroup'] ?? 0)
      const row = this.tagName === 'ARTICLE' ? [...(this.parentElement?.children ?? [])].indexOf(this) : 0
      return { left: column * 100, top: row * 20, width: 100, height: 20 } as DOMRect
    })
    const root = { current: null as HTMLDivElement | null }
    const board = (columns: string[][]) => (
      <div ref={root}>
        <Flip root={root} watch={columns} />
        {columns.map((keys, id) => (
          <section key={id} data-flip-group={id}>
            {keys.map((key) => <article key={key} data-flip={key}>{key}</article>)}
          </section>
        ))}
      </div>
    )
    const { rerender } = render(board([['a', 'b'], []]))
    rerender(board([['b'], ['a']]))
    expect(played.find((p) => p.el === screen.getByText('b'))?.frames[0]).toEqual({ transform: 'translate(0px, 20px)' })
    expect(played.find((p) => p.el.classList.contains('anim-copy'))?.frames[0]).toEqual({ transform: 'translate(-100px, 0px)' })
  })
})

describe('useChangeCount', () => {
  it('starts at zero and counts the changes', () => {
    const { result, rerender } = renderHook(({ value }) => useChangeCount(value), { initialProps: { value: 1 } })
    rerender({ value: 1 })
    expect(result.current).toBe(0)
    rerender({ value: 2 })
    expect(result.current).toBe(1)
  })
})
