import { describe, it, expect } from 'vitest'
import { createImageSelectionTracker } from './imageSelection.js'

function makeFile(name) {
  return new File(['content'], name, { type: 'image/avif' })
}

describe('createImageSelectionTracker', () => {
  it('sends nothing when the preloaded selection is untouched', () => {
    const tracker = createImageSelectionTracker()
    const files = [makeFile('a.avif'), makeFile('b.avif')]

    tracker.setOriginal(files)

    expect(tracker.hasChanged([...files])).toBe(false)
    expect(tracker.filesToSend([...files])).toEqual([])
  })

  it('detects reordered, removed and added images', () => {
    const tracker = createImageSelectionTracker()
    const [a, b] = [makeFile('a.avif'), makeFile('b.avif')]

    tracker.setOriginal([a, b])

    expect(tracker.hasChanged([b, a])).toBe(true)
    expect(tracker.hasChanged([a])).toBe(true)
    expect(tracker.hasChanged([a, b, makeFile('c.avif')])).toBe(true)
    expect(tracker.filesToSend([b, a])).toEqual([b, a])
  })

  it('without a preloaded selection, sends whatever the user picked', () => {
    const tracker = createImageSelectionTracker()
    const picked = [makeFile('new.avif')]

    expect(tracker.hasOriginal).toBe(false)
    expect(tracker.filesToSend([])).toEqual([])
    expect(tracker.filesToSend(picked)).toEqual(picked)
  })

  it('clear() forgets the preloaded selection', () => {
    const tracker = createImageSelectionTracker()
    const files = [makeFile('a.avif')]

    tracker.setOriginal(files)
    tracker.clear()

    expect(tracker.hasOriginal).toBe(false)
    expect(tracker.hasChanged(files)).toBe(true)
  })
})
