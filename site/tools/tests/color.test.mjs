import test from 'node:test'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { hexToOklch, oklchToHex, contrast } from '../../scripts/theme/color.js'

const channels = hex => [16, 8, 0].map(shift => (parseInt(hex.slice(1), 16) >> shift) & 255)

test('a near-white colour with more chroma than sRGB holds comes out near white, not black', () => {
  const hex = oklchToHex(0.99, 0.2, 270)
  assert.ok(contrast(hex, '#ffffff') < 1.1, `${hex} is not near white`)
})

test('oklchToHex never falls back to black for light colours across a hue and chroma grid', () => {
  for (let l = 50; l <= 100; l++) {
    for (let c = 0; c <= 37; c++) {
      for (let h = 0; h < 360; h += 15) {
        const hex = oklchToHex(l / 100, c / 100, h)
        assert.notEqual(hex, '#000000', `oklchToHex(${l / 100}, ${c / 100}, ${h})`)
      }
    }
  }
})

test('every accent token survives a hexToOklch -> oklchToHex round trip within one step per channel', async () => {
  const css = await readFile(new URL('../../styles/tokens.css', import.meta.url), 'utf8')
  const accents = [...css.matchAll(/--acc-[\w-]+:\s*(#[0-9a-f]{6})/gi)].map(match => match[1].toLowerCase())
  assert.equal(accents.length, 7)
  for (const hex of accents) {
    const { L, C, H } = hexToOklch(hex)
    const back = channels(oklchToHex(L, C, H))
    channels(hex).forEach((channel, index) => assert.ok(Math.abs(channel - back[index]) <= 1, `${hex} -> ${back}`))
  }
})

test('contrast spans 1:1 to 21:1', () => {
  assert.equal(contrast('#000000', '#ffffff'), 21)
  assert.equal(contrast('#f4f6fb', '#f4f6fb'), 1)
})
