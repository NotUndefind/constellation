// Jeu d'icônes Lucide (https://lucide.dev, licence ISC) : rendu SVG, recherche, icône d'un appareil.
// Pur : les données sont passées en paramètre (testé par ui/tests/icon-set.test.js).

/** Icône par défaut de chaque type d'appareil. */
export const KIND_ICONS = {
  router: 'router',
  computer: 'monitor',
  phone: 'smartphone',
  tablet: 'tablet',
  tv: 'tv',
  speaker: 'speaker',
  printer: 'printer',
  nas: 'hard-drive',
  camera: 'cctv',
  console: 'gamepad-2',
  smartHome: 'house-wifi',
  server: 'server',
  virtualMachine: 'box',
  thisMac: 'laptop',
  unknown: 'circle-question-mark',
};

/** Icônes de l'interface (boutons, menus) → nom Lucide. */
export const CHROME_ICONS = {
  devices: 'network', settings: 'settings', search: 'search', scan: 'radar', stop: 'square', live: 'activity',
  refresh: 'refresh-cw', edit: 'pencil', copy: 'copy', open: 'external-link', trash: 'trash', warning: 'triangle-exclamation-point',
  lock: 'lock', check: 'check', close: 'x', chevron: 'chevron-right', reset: 'rotate-ccw', sparkle: 'sparkles',
  sidebar: 'panel-right', image: 'image',
};

export const FALLBACK_ICON = 'circle-question-mark';

/** Suggestions affichées en premier dans le sélecteur, avec un libellé français. */
export const SUGGESTED = [
  { name: 'router', label: 'Routeur' },
  { name: 'wifi', label: 'Wi-Fi' },
  { name: 'network', label: 'Réseau' },
  { name: 'server', label: 'Serveur' },
  { name: 'hard-drive', label: 'Disque / NAS' },
  { name: 'database', label: 'Base de données' },
  { name: 'box', label: 'Machine virtuelle' },
  { name: 'container', label: 'Conteneur' },
  { name: 'cpu', label: 'Processeur' },
  { name: 'monitor', label: 'Écran' },
  { name: 'laptop', label: 'Portable' },
  { name: 'pc-case', label: 'Tour PC' },
  { name: 'smartphone', label: 'Téléphone' },
  { name: 'tablet', label: 'Tablette' },
  { name: 'watch', label: 'Montre' },
  { name: 'tv', label: 'Télévision' },
  { name: 'cast', label: 'Diffusion' },
  { name: 'speaker', label: 'Enceinte' },
  { name: 'headphones', label: 'Casque' },
  { name: 'gamepad-2', label: 'Console' },
  { name: 'printer', label: 'Imprimante' },
  { name: 'scan', label: 'Scanner' },
  { name: 'cctv', label: 'Caméra de surveillance' },
  { name: 'camera', label: 'Appareil photo' },
  { name: 'webcam', label: 'Webcam' },
  { name: 'house-wifi', label: 'Maison connectée' },
  { name: 'lightbulb', label: 'Ampoule' },
  { name: 'plug', label: 'Prise' },
  { name: 'thermometer', label: 'Thermostat' },
  { name: 'fan', label: 'Ventilateur' },
  { name: 'lock', label: 'Serrure' },
  { name: 'bell', label: 'Sonnette' },
  { name: 'car', label: 'Voiture' },
  { name: 'shield', label: 'Pare-feu' },
  { name: 'cloud', label: 'Cloud' },
  { name: 'bot', label: 'Robot' },
  { name: 'refrigerator', label: 'Frigo' },
  { name: 'washing-machine', label: 'Lave-linge' },
  { name: 'circle-question-mark', label: 'Inconnu' },
];

/** Mots français → mots-clés anglais de Lucide. */
const FR = {
  routeur: 'router', box: 'router', serveur: 'server', disque: 'hard-drive', stockage: 'hard-drive',
  ordinateur: 'computer', ordi: 'computer', ecran: 'monitor', portable: 'laptop', telephone: 'phone',
  tablette: 'tablet', montre: 'watch', tele: 'tv', television: 'tv', enceinte: 'speaker', casque: 'headphones',
  console: 'gamepad', jeu: 'game', imprimante: 'printer', camera: 'camera', maison: 'house', lampe: 'lamp',
  ampoule: 'lightbulb', prise: 'plug', thermostat: 'thermometer', voiture: 'car', serrure: 'lock',
  sonnette: 'bell', reseau: 'network', nuage: 'cloud', frigo: 'refrigerator', robot: 'bot', conteneur: 'container',
  virtuel: 'box', 'pare-feu': 'shield', securite: 'shield', musique: 'music', video: 'video', photo: 'image',
};

const strip = (s) => s.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
const esc = (v) => String(v).replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

export function createIconSet(data) {
  const icons = data?.icons || {};
  const tags = data?.tags || {};
  const names = Object.keys(icons);
  const cache = new Map();

  const has = (name) => Object.prototype.hasOwnProperty.call(icons, name);

  function svg(name, size = 16, strokeWidth = 2) {
    const n = has(name) ? name : FALLBACK_ICON;
    const k = `${n}|${size}|${strokeWidth}`;
    if (!cache.has(k)) {
      const body = (icons[n] || []).map(([tag, attrs]) =>
        `<${tag.replace(/[^a-z]/g, '')} ${Object.entries(attrs).map(([a, v]) => `${a.replace(/[^a-zA-Z-]/g, '')}="${esc(v)}"`).join(' ')}/>`).join('');
      cache.set(k, `<svg class="icon" xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${strokeWidth}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">${body}</svg>`);
    }
    return cache.get(k);
  }

  function iconFor(device) {
    if (device?.customIcon && has(device.customIcon)) return device.customIcon;
    const k = KIND_ICONS[device?.kind];
    return k && has(k) ? k : FALLBACK_ICON;
  }

  /** Recherche : nom exact, puis début de nom, puis nom ou mot-clé contenant chaque mot. */
  function search(query, limit = 240) {
    const q = strip(query || '').trim();
    if (!q) return SUGGESTED.map((s) => s.name).filter(has).slice(0, limit);
    const words = q.split(/\s+/).map((w) => FR[w] || w);
    const scored = [];
    for (const name of names) {
      const hay = `${name} ${(tags[name] || []).join(' ')}`.toLowerCase();
      if (!words.every((w) => hay.includes(w))) continue;
      const score = name === words[0] ? 0 : name.startsWith(words[0]) ? 1 : name.includes(words[0]) ? 2 : 3;
      scored.push([score, name.length, name]);
    }
    scored.sort((a, b) => a[0] - b[0] || a[1] - b[1] || a[2].localeCompare(b[2]));
    return scored.slice(0, limit).map((s) => s[2]);
  }

  return { size: names.length, has, svg, iconFor, search, version: data?.version };
}
