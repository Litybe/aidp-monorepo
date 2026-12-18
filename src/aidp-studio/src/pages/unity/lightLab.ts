export interface LightParams {
  /** Light 1 in image pixels. */
  x: number
  y: number
  second: boolean
  color: string
  intensity: number
  /** Light height over the sprite, as a fraction of the image width. */
  z: number
  normalStrength: number
  ambient: number
  specular: number
  flipY: boolean
}

export type LightMode = 'lit' | 'split' | 'normal' | 'albedo'

/** `#rrggbb` -> `[r, g, b]` in 0..1. */
export function hexToRgb(hex: string): [number, number, number] {
  const value = Number.parseInt(hex.slice(1), 16)
  return [((value >> 16) & 255) / 255, ((value >> 8) & 255) / 255, (value & 255) / 255]
}

/** A normal map from the luminance of the albedo, by a Sobel filter. */
export function sobelNormalMap(albedo: ImageData, strength = 2): ImageData {
  const { width, height, data } = albedo
  const out = new ImageData(width, height)
  const h = (x: number, y: number) => {
    const i = (Math.min(height - 1, Math.max(0, y)) * width + Math.min(width - 1, Math.max(0, x))) * 4
    return ((0.299 * (data[i] ?? 0) + 0.587 * (data[i + 1] ?? 0) + 0.114 * (data[i + 2] ?? 0)) / 255) * ((data[i + 3] ?? 0) / 255)
  }
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const dx = h(x + 1, y - 1) + 2 * h(x + 1, y) + h(x + 1, y + 1) - h(x - 1, y - 1) - 2 * h(x - 1, y) - h(x - 1, y + 1)
      const dy = h(x - 1, y + 1) + 2 * h(x, y + 1) + h(x + 1, y + 1) - h(x - 1, y - 1) - 2 * h(x, y - 1) - h(x + 1, y - 1)
      const nx = -dx * strength
      const ny = -dy * strength
      const length = Math.hypot(nx, ny, 1)
      const i = (y * width + x) * 4
      out.data[i] = ((nx / length) * 0.5 + 0.5) * 255
      out.data[i + 1] = ((-ny / length) * 0.5 + 0.5) * 255
      out.data[i + 2] = ((1 / length) * 0.5 + 0.5) * 255
      out.data[i + 3] = 255
    }
  }
  return out
}

/** Lights the albedo with the normal map (same size) into `out`: Lambert diffuse plus Blinn-Phong specular. */
export function renderLit(albedo: ImageData, normal: ImageData, params: LightParams, out: ImageData): void {
  const { width, height } = albedo
  const lights = [{ x: params.x, y: params.y, rgb: hexToRgb(params.color) }]
  if (params.second) lights.push({ x: width * 0.85, y: height * 0.15, rgb: [0.35, 0.55, 1] })
  const z = Math.max(0.01, params.z) * width
  for (let py = 0; py < height; py++) {
    for (let px = 0; px < width; px++) {
      const i = (py * width + px) * 4
      let nx = ((normal.data[i] ?? 128) / 255) * 2 - 1
      let ny = ((normal.data[i + 1] ?? 128) / 255) * 2 - 1
      if (params.flipY) ny = -ny
      let nz = ((normal.data[i + 2] ?? 255) / 255) * 2 - 1
      nx *= params.normalStrength
      ny *= params.normalStrength
      const nl = Math.hypot(nx, ny, nz) || 1
      nx /= nl
      ny /= nl
      nz /= nl
      let r = params.ambient
      let g = params.ambient
      let b = params.ambient
      let spec = 0
      for (const light of lights) {
        const lx = light.x - px
        const ly = light.y - py
        const ll = Math.hypot(lx, ly, z)
        const diffuse = Math.max(0, (nx * lx + ny * ly + nz * z) / ll)
        const falloff = 1 / (1 + (ll / width) ** 2)
        const gain = diffuse * falloff * params.intensity
        r += gain * light.rgb[0]
        g += gain * light.rgb[1]
        b += gain * light.rgb[2]
        const hx = lx / ll
        const hy = ly / ll
        const hz = z / ll + 1
        const hl = Math.hypot(hx, hy, hz)
        spec += Math.max(0, (nx * hx + ny * hy + nz * hz) / hl) ** 32 * falloff * params.specular
      }
      out.data[i] = Math.min(255, (albedo.data[i] ?? 0) * r + spec * 255)
      out.data[i + 1] = Math.min(255, (albedo.data[i + 1] ?? 0) * g + spec * 255)
      out.data[i + 2] = Math.min(255, (albedo.data[i + 2] ?? 0) * b + spec * 255)
      out.data[i + 3] = albedo.data[i + 3] ?? 255
    }
  }
}
