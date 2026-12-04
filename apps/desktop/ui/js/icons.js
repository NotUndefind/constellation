// Icônes de l'app : tout passe par Lucide (vendor/lucide/lucide.json), chargé une fois au démarrage.

import { createIconSet, CHROME_ICONS } from './icon-set.js';

let set = createIconSet({ icons: {}, tags: {} });

export async function loadIcons() {
  try {
    const res = await fetch('vendor/lucide/lucide.json');
    set = createIconSet(await res.json());
  } catch (err) {
    console.error('Icônes Lucide indisponibles', err);
  }
  return set;
}

export const iconSet = () => set;

/** Icône d'interface (« scan », « edit »…) ou nom Lucide direct. */
export function icon(name, size = 16) {
  return set.svg(CHROME_ICONS[name] || name, size, 1.75);
}

/** Icône d'un appareil : la sienne si choisie, sinon celle de son type. */
export function deviceIcon(device, size = 16) {
  return set.svg(set.iconFor(device), size, 1.75);
}
