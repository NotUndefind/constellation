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

/** Lignes déplacées par un glisser : toute la sélection si la ligne tirée en fait partie, sinon elle seule. */
export function dragKeys(key, selected) {
  return selected?.has(key) ? [...selected] : [key];
}

/**
 * Mode par défaut d'un nouveau groupe : 'host' si la sélection contient un hyperviseur
 * (hostOf) ou un appareil qui a déjà des machines rangées dessous, sinon 'free'.
 */
export function defaultGroupMode(keys, devices) {
  const byKey = new Map(devices.map((d) => [d.key, d]));
  const parents = new Set(devices.filter((d) => d.parentKey).map((d) => d.parentKey));
  const isHost = keys.some((k) => byKey.get(k)?.hostOf || parents.has(k));
  return isHost ? 'host' : 'free';
}

/**
 * Que faire d'un dépôt ?
 * - targetKey = { group: id } (en-tête d'un groupe libre) : ranger les racines dedans ;
 * - sur une ligne : grouper sous elle (ou sous son hôte si c'est une machine hébergée) ;
 * - targetKey = null (zone « sortir du groupe ») : dégrouper ceux qui sont rangés (hôte ou groupe libre).
 * Renvoie { action: 'add-group', id, keys } | { action: 'group', host, keys } | { action: 'ungroup', keys } | null.
 */
export function planDrop(keys, targetKey, devices) {
  if (!keys.length) return null;
  const byKey = new Map(devices.map((d) => [d.key, d]));
  if (targetKey == null) {
    const grouped = keys.filter((k) => byKey.get(k)?.parentKey || byKey.get(k)?.groupId);
    return grouped.length ? { action: 'ungroup', keys: grouped } : null;
  }
  if (typeof targetKey === 'object') {
    // Une VM n'entre pas seule dans un groupe libre : seules les racines comptent.
    const roots = keys.filter((k) => {
      const d = byKey.get(k);
      return d && !d.parentKey && d.groupId !== targetKey.group;
    });
    return roots.length ? { action: 'add-group', id: targetKey.group, keys: roots } : null;
  }
  const target = byKey.get(targetKey);
  if (!target) return null;
  const host = target.parentKey && byKey.has(target.parentKey) ? target.parentKey : target.key;
  // Un hôte tiré sur une de ses propres machines : pas de sens.
  if (host !== targetKey && keys.includes(host)) return null;
  const members = keys.filter((k) => k !== host && byKey.has(k) && byKey.get(k).parentKey !== host);
  return members.length ? { action: 'group', host, keys: members } : null;
}
