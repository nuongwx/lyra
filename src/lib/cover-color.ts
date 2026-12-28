const SAMPLE_PX = 32;
const HUES = 24;

const LIGHTNESS = { dark: [70, 85], light: [28, 40] } as const;

export async function coverColor(address: string, onLight: boolean): Promise<string | null> {
  const image = new Image();
  image.src = address;
  await image.decode();
  const canvas = new OffscreenCanvas(SAMPLE_PX, SAMPLE_PX);
  const context = canvas.getContext('2d');
  if (!context) return null;
  context.drawImage(image, 0, 0, SAMPLE_PX, SAMPLE_PX);
  return strongest(context.getImageData(0, 0, SAMPLE_PX, SAMPLE_PX).data, onLight);
}

export function strongest(pixels: Uint8ClampedArray, onLight: boolean): string | null {
  const groups = Array.from({ length: HUES }, () => ({ weight: 0, x: 0, y: 0, s: 0, l: 0 }));
  for (let i = 0; i < pixels.length; i += 4) {
    const [r = 0, g = 0, b = 0] = pixels.subarray(i, i + 3);
    const { h, s, l } = toHsl(r / 255, g / 255, b / 255);
    const weight = s * (1 - Math.abs(2 * l - 1));
    const group = groups[Math.floor((h / 360) * HUES) % HUES];
    if (!group || weight < 0.08) continue;
    group.weight += weight;
    group.x += Math.cos((h * Math.PI) / 180) * weight;
    group.y += Math.sin((h * Math.PI) / 180) * weight;
    group.s += s * weight;
    group.l += l * weight;
  }
  const best = groups.reduce((a, b) => (b.weight > a.weight ? b : a));
  if (best.weight < pixels.length / 4 / 200) return null;
  const hue = Math.round((Math.atan2(best.y, best.x) * 180) / Math.PI + 360) % 360;
  const [low, high] = LIGHTNESS[onLight ? 'light' : 'dark'];
  const lightness = Math.min(Math.max((best.l / best.weight) * 100, low), high);
  const saturation = Math.max((best.s / best.weight) * 100, 45);
  return `hsl(${hue} ${Math.round(saturation)}% ${Math.round(lightness)}%)`;
}

function toHsl(r: number, g: number, b: number) {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const range = max - min;
  if (range === 0) return { h: 0, s: 0, l };
  const s = range / (1 - Math.abs(2 * l - 1));
  const h =
    max === r ? ((g - b) / range + 6) % 6 : max === g ? (b - r) / range + 2 : (r - g) / range + 4;
  return { h: h * 60, s, l };
}
