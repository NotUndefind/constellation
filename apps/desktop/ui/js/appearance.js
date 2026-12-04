// Couleurs des appareils et teinte du ping (testé par ui/tests/appearance.test.js).

/** 16 couleurs, chacune réglée pour le thème clair et le thème sombre. */
export const PALETTE = [
  { name: 'blue', label: 'Bleu', light: '#1f5fbf', dark: '#78aef0' },
  { name: 'prussian', label: 'Bleu de Prusse', light: '#003153', dark: '#8fb7dc' },
  { name: 'sky', label: 'Ciel', light: '#0a7fae', dark: '#6cc6ea' },
  { name: 'teal', label: 'Sarcelle', light: '#136f7e', dark: '#67c1cf' },
  { name: 'green', label: 'Vert', light: '#2a7446', dark: '#6cc48c' },
  { name: 'lime', label: 'Anis', light: '#5b7a12', dark: '#b4d65e' },
  { name: 'ochre', label: 'Ocre', light: '#8a6a12', dark: '#d9b85a' },
  { name: 'orange', label: 'Orange', light: '#b4570a', dark: '#f0a657' },
  { name: 'red', label: 'Rouge', light: '#b9352b', dark: '#f07a6e' },
  { name: 'pink', label: 'Rose', light: '#b0306f', dark: '#f08cbf' },
  { name: 'violet', label: 'Violet', light: '#6a4c9c', dark: '#b9a0e6' },
  { name: 'indigo', label: 'Indigo', light: '#4146a8', dark: '#9aa2f2' },
  { name: 'brown', label: 'Brun', light: '#7a4e2d', dark: '#cf9e78' },
  { name: 'olive', label: 'Olive', light: '#5f6131', dark: '#bcbd7c' },
  { name: 'slate', label: 'Ardoise', light: '#4a5868', dark: '#a7b5c6' },
  { name: 'gray', label: 'Gris', light: '#6b655e', dark: '#a8a198' },
];

/** Couleur par défaut de chaque type d'appareil. */
export const KIND_COLORS = {
  router: 'prussian',
  thisMac: 'blue',
  computer: 'teal',
  server: 'indigo',
  nas: 'sky',
  virtualMachine: 'slate',
  phone: 'violet',
  tablet: 'violet',
  tv: 'orange',
  speaker: 'pink',
  console: 'red',
  printer: 'ochre',
  camera: 'brown',
  smartHome: 'green',
  unknown: 'gray',
};

const byName = new Map(PALETTE.map((c) => [c.name, c]));

/** Couleur d'un appareil : la sienne si choisie, sinon celle de son type, sinon gris. */
export function colorFor(device) {
  return byName.get(device?.customColor) || byName.get(KIND_COLORS[device?.kind]) || byName.get('gray');
}

/** Teinte du ping : rapide (< 20 ms), correct (< 80 ms), lent. */
export function latencyTone(ms) {
  if (ms == null || !Number.isFinite(ms)) return null;
  if (ms < 20) return 'good';
  if (ms < 80) return 'ok';
  return 'slow';
}
