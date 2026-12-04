// Sélection multiple dans le tableau et choix de l'hôte pour ⌘G (testé par ui/tests/selection.test.js).

import { ipToInt } from './table-model.js';

/**
 * Nouvelle sélection après un clic.
 * sel = { keys: Set, anchor }, mods = { meta, shift }, order = clés des lignes visibles dans l'ordre.
 */
export function nextSelection(sel, key, mods = {}, order = []) {
  if (mods.shift && sel.anchor && order.includes(sel.anchor) && order.includes(key)) {
    const a = order.indexOf(sel.anchor), b = order.indexOf(key);
    const [from, to] = a < b ? [a, b] : [b, a];
    return { keys: new Set(order.slice(from, to + 1)), anchor: sel.anchor };
  }
  if (mods.meta) {
    const keys = new Set(sel.keys);
    if (keys.has(key)) keys.delete(key); else keys.add(key);
    return { keys, anchor: key };
  }
  return { keys: new Set([key]), anchor: key };
}

/** Hôte le plus probable parmi la sélection : hôte d'hyperviseur, machine avec enfants, machine physique, plus petite IP. */
export function suggestHost(keys, devices) {
  if (!keys.length) return null;
  const byKey = new Map(devices.map((d) => [d.key, d]));
  // Si un élément sélectionné est déjà rangé quelque part, son hôte est le candidat naturel.
  for (const k of keys) {
    const p = byKey.get(k)?.parentKey;
    if (p && byKey.has(p)) return p;
  }
  const hasKids = new Set(devices.filter((d) => d.parentKey).map((d) => d.parentKey));
  const score = (d) => (d.hostOf ? 0 : hasKids.has(d.key) ? 1 : !d.hypervisor ? 2 : 3);
  const candidates = keys.map((k) => byKey.get(k)).filter(Boolean);
  candidates.sort((a, b) => score(a) - score(b) || ipToInt(a.ip) - ipToInt(b.ip));
  return candidates[0]?.key ?? null;
}
