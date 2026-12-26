import { Resvg } from '@resvg/resvg-js'
import { readFileSync, writeFileSync } from 'node:fs'
const dir = 'src-tauri/icons/'
const svg = readFileSync(dir+'mark.svg')
const sizes = [16,24,32,48,64,128,256]
const header = Buffer.alloc(6 + sizes.length * 16)
header.writeUInt16LE(1,2)
header.writeUInt16LE(sizes.length,4)
let offset = header.length
const images = sizes.map((size,i) => {
  const png = new Resvg(svg,{fitTo:{mode:'width',value:size}}).render().asPng()
  const row = 6 + 16*i
  header[row] = header[row+1] = size % 256
  header.writeUInt16LE(1,row+4)
  header.writeUInt16LE(32,row+6)
  header.writeUInt32LE(png.length,row+8)
  header.writeUInt32LE(offset,row+12)
  offset+=png.length
  return png
})
writeFileSync(dir+'icon.ico',Buffer.concat([header,...images]))
writeFileSync(dir+'icon.png',images.at(-1))
