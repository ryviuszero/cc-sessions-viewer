import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'

it('packages a high-resolution default icon and native Windows DPI sizes', () => {
  const ico = readFileSync('src-tauri/icons/icon.ico')
  expect(ico.readUInt16LE(2)).toBe(1)
  const sizes = Array.from({ length: ico.readUInt16LE(4) }, (_, i) => {
    const entry = 6 + 16 * i
    const width = ico[entry] || 256
    expect(ico[entry + 1] || 256).toBe(width)
    return width
  })
  // Tauri 2 decodes the first ICO entry for the running window and tray.
  expect(sizes[0]).toBe(256)
  expect(sizes).toEqual(expect.arrayContaining([16, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256]))
})
