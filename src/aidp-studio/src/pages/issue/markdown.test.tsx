import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { isLocalPath, Markdown, renderInline } from './markdown'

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
