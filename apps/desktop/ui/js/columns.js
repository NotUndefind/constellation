// Colonnes du tableau et largeurs réglables (testé par ui/tests/columns.test.js).

/** `w` = largeur par défaut, `min` = largeur minimale, `fixed` = ni masquable ni redimensionnable. */
export const COLUMNS = [
  { key: 'status', label: '', w: 46, min: 46, fixed: true, sort: 'online' },
  { key: 'name', label: 'Nom', w: 250, min: 120, sort: 'name', required: true },
  { key: 'ip', label: 'Adresse IP', w: 190, min: 90, sort: 'ip' },
  { key: 'mac', label: 'Adresse MAC', w: 156, min: 80, sort: 'mac' },
  { key: 'vendor', label: 'Fabricant', w: 150, min: 70, sort: 'vendor' },
  { key: 'kind', label: 'Type', w: 140, min: 70, sort: 'kind' },
  { key: 'latency', label: 'Ping', w: 88, min: 60, sort: 'latency', num: true },
  { key: 'web', label: 'Site web', w: 200, min: 80, sort: 'web' },
  { key: 'services', label: 'Services', w: 200, min: 80, sort: 'services' },
  { key: 'note', label: 'Description', w: 200, min: 80, sort: 'note' },
  { key: 'lastSeen', label: 'Vu', w: 110, min: 60, sort: 'lastSeen' },
];

export const MAX_WIDTH = 900;
export const INSPECTOR = { min: 300, max: 680, default: 380 };

const byKey = new Map(COLUMNS.map((c) => [c.key, c]));
const clamp = (c, w) => Math.min(MAX_WIDTH, Math.max(c.min, Math.round(w)));

export function columnWidth(widths, col) {
  const w = widths?.[col.key];
  return Number.isFinite(w) ? clamp(col, w) : col.w;
}

/** Renvoie un nouvel objet de largeurs. */
export function resizeColumn(widths, key, width) {
  const c = byKey.get(key);
  const next = { ...widths };
  if (!c || c.fixed || !Number.isFinite(width)) return next;
  next[key] = clamp(c, width);
  return next;
}

export function resetColumn(widths, key) {
  const next = { ...widths };
  delete next[key];
  return next;
}

/** Nettoie des largeurs relues depuis le stockage. */
export function parseWidths(raw) {
  if (!raw || typeof raw !== 'object') return {};
  const out = {};
  for (const [k, v] of Object.entries(raw)) {
    const c = byKey.get(k);
    if (c && !c.fixed && typeof v === 'number' && Number.isFinite(v)) out[k] = clamp(c, v);
  }
  return out;
}

export function clampInspector(w) {
  if (!Number.isFinite(w)) return INSPECTOR.default;
  return Math.min(INSPECTOR.max, Math.max(INSPECTOR.min, Math.round(w)));
}
