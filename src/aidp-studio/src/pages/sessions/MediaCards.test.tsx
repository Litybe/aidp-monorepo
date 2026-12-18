import { fireEvent, render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { OpenLocalFileContext } from '../issue/markdown'
import { AudioCard, FileCard, VideoCard } from './MediaCards'

vi.mock('../../api/base', async (original) => ({ ...(await original<object>()), IS_DESK: true }))
vi.mock('../../desk/native', async (original) => ({ ...(await original<object>()), openLocalFile: vi.fn(() => Promise.resolve(true)), revealInExplorer: vi.fn(() => Promise.resolve(true)) }))

beforeEach(() => localStorage.clear())

describe('AudioCard', () => {
  it('sets the playback speed and restores the saved position', () => {
    localStorage.setItem('aidp:audio-pos:/a/song.mp3', '12')
    const { container } = render(<AudioCard sessionId="s1" path="/a/song.mp3" />)
    const audio = container.querySelector('audio') as HTMLAudioElement
    fireEvent.click(screen.getByRole('button', { name: '1.5×' }))
    expect(audio.playbackRate).toBe(1.5)
    fireEvent.loadedMetadata(audio)
    expect(audio.currentTime).toBe(12)
    fireEvent.timeUpdate(audio)
    expect(localStorage.getItem('aidp:audio-pos:/a/song.mp3')).toBe(String(audio.currentTime))
    expect(screen.getByText('song.mp3')).toBeInTheDocument()
  })
})

describe('VideoCard', () => {
  it('falls back to open and download when the video cannot play', () => {
    const { container } = render(<VideoCard sessionId="s1" path="C:\\v\\clip.mkv" />)
    fireEvent.error(container.querySelector('video') as HTMLVideoElement)
    expect(container.querySelector('video')).toBeNull()
    expect(screen.getByText('clip.mkv')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Ouvrir' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Télécharger' })).toBeInTheDocument()
  })
})

describe('FileCard', () => {
  it('offers preview, reveal and download for a file', () => {
    const open = vi.fn()
    render(<OpenLocalFileContext.Provider value={open}><FileCard sessionId="s1" path="/a/notes.txt" /></OpenLocalFileContext.Provider>)
    fireEvent.click(screen.getByRole('button', { name: 'Aperçu' }))
    expect(open).toHaveBeenCalledWith('/a/notes.txt')
    expect(screen.getByRole('button', { name: 'Révéler' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Télécharger' })).toBeInTheDocument()
  })
  it('offers only reveal for a folder', () => {
    render(<FileCard sessionId="s1" path="/a/out/" isDir />)
    expect(screen.getByRole('button', { name: 'Révéler' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Télécharger' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Aperçu' })).toBeNull()
  })
})
