// État central minimal + petit bus d'événements.

const saved = (() => { try { return JSON.parse(localStorage.getItem('constellation.ui') || '{}'); } catch { return {}; } })();

export const state = {
  settings: null,
  network: null,
  /** appareils par clé (MAC, mac@ip ou ip:x) */
  devices: new Map(),
  scan: { running: false, live: false, range: null, phase: '', progress: 0, lastDuration: null, lastAt: null },
  localNetworkDenied: false,
  query: '',
  filter: 'all', // 'all' | 'online' | 'offline'
  selected: null,
  /** groupe libre sélectionné (clic sur son en-tête), exclusif avec `selected` */
  selectedGroup: null,
  /** groupes libres par id */
  groups: new Map(),
  /** sélection multiple : { keys: Set, anchor } */
  selection: { keys: new Set(), anchor: null },
  density: saved.density || 'comfortable',
  /** inspections à la demande : clés en cours / déjà faites pendant cette session */
  inspecting: new Set(),
  inspected: new Set(),
  // Préférences d'affichage, gardées dans le navigateur intégré.
  sort: saved.sort || { col: 'ip', dir: 1 },
  expanded: new Set(saved.expanded || []),
  inspector: saved.inspector ?? true,
  hiddenCols: new Set(saved.hiddenCols || []),
  colWidths: saved.colWidths || {},
  inspectorWidth: saved.inspectorWidth,
};

export function persistUi() {
  localStorage.setItem('constellation.ui', JSON.stringify({
    sort: state.sort, expanded: [...state.expanded], inspector: state.inspector, hiddenCols: [...state.hiddenCols],
    colWidths: state.colWidths, inspectorWidth: state.inspectorWidth, density: state.density,
  }));
}

const listeners = new Map();

export function on(topic, fn) {
  if (!listeners.has(topic)) listeners.set(topic, new Set());
  listeners.get(topic).add(fn);
  return () => listeners.get(topic).delete(fn);
}

export function emit(topic, data) {
  listeners.get(topic)?.forEach((fn) => fn(data));
}

/** Plage effectivement scannée : celle choisie, sinon celle de l'interface. */
export function currentRange() {
  return state.settings?.customRange || state.network?.defaultRange || '';
}

export function onlineCount() {
  let n = 0;
  for (const d of state.devices.values()) if (d.online) n++;
  return n;
}
