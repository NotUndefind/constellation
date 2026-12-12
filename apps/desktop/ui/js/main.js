// Point d'entrée : réglages, thème, événements Tauri, raccourcis.

import { api, listen, isMock } from './api.js';
import { state, on, emit, persistUi } from './store.js';
import { toast } from './ui.js';
import { startScan, stopScan } from './actions.js';
import { mountTable } from './views/table.js';
import { openSettings } from './views/settings.js';
import { loadIcons } from './icons.js';
import { openGroupSheet, ungroupSelection } from './views/group-sheet.js';
import { parseWidths, clampInspector } from './columns.js';

const root = document.documentElement;
let view;

function applyTheme() {
  const t = state.settings?.theme;
  if (t === 'light' || t === 'dark') root.dataset.theme = t;
  else delete root.dataset.theme;
}

// ---------- Raccourcis ----------
document.addEventListener('keydown', (e) => {
  const mod = e.metaKey || e.ctrlKey;
  if (!mod || document.querySelector('dialog[open]')) return;
  const k = e.key.toLowerCase();
  if (k === 'f') { e.preventDefault(); view.focusSearch(); }
  if (k === 'r') { e.preventDefault(); state.scan.running ? stopScan() : startScan(); }
  if (k === 'd') { e.preventDefault(); view.toggleInspector(); }
  if (k === ',') { e.preventDefault(); openSettings(); }
  if (k === 'g') {
    e.preventDefault();
    const keys = [...state.selection.keys];
    if (e.shiftKey) ungroupSelection(keys); else openGroupSheet(keys);
  }
});

// ---------- Événements du moteur ----------
function onDevice(d) {
  state.devices.set(d.key, d);
  // Appareil d'abord connu par son IP, puis par sa MAC : on retire l'ancienne entrée.
  if (d.ip) {
    const ipKey = `ip:${d.ip}`;
    if (d.key !== ipKey && state.devices.delete(ipKey) && state.selected === ipKey) {
      state.selected = d.key;
      emit('selection-changed');
    }
  }
  emit('devices-changed', d);
}

function onScanEvent(ev) {
  const s = state.scan;
  switch (ev.type) {
    case 'started': state.scan = { ...s, running: true, range: ev.range, phase: 'Démarrage', progress: 0.02 }; break;
    case 'phase': state.scan = { ...s, phase: ev.label, progress: ev.progress }; break;
    case 'finished': state.scan = { ...s, phase: '', progress: 1, lastDuration: ev.durationMs, lastAt: Date.now() }; break;
    case 'localNetworkDenied': state.localNetworkDenied = true; emit('local-network'); return;
  }
  emit('scan-changed');
}

async function init() {
  if (isMock) root.classList.add('is-browser');
  state.colWidths = parseWidths(state.colWidths);
  state.inspectorWidth = clampInspector(state.inspectorWidth);
  await loadIcons();
  state.settings = await api.getSettings().catch(() => ({ theme: 'system', customRange: null, liveInterval: 30, showOffline: true }));
  applyTheme();
  on('settings-changed', applyTheme);

  for (const d of await api.knownDevices().catch(() => [])) state.devices.set(d.key, d);
  for (const g of await api.knownGroups().catch(() => [])) state.groups.set(g.id, g);

  view = mountTable(document.getElementById('app'));
  on('toggle-inspector', () => view.toggleInspector());

  listen('device', (e) => onDevice(e.payload));
  listen('groups', (e) => {
    state.groups = new Map((e.payload || []).map((g) => [g.id, g]));
    const gone = state.selectedGroup && !state.groups.has(state.selectedGroup);
    if (gone) state.selectedGroup = null;
    emit('devices-changed', null);
    if (gone) emit('selection-changed');
  });
  listen('scan', (e) => onScanEvent(e.payload));
  listen('scan-state', (e) => {
    const p = e.payload || {};
    state.scan = { ...state.scan, running: !!p.running, live: !!p.live, range: p.range ?? state.scan.range };
    emit('scan-changed');
  });

  state.network = await api.networkInfo().catch(() => null);
  emit('network-changed');
  if (!state.network?.defaultRange && !state.settings.customRange) {
    toast('Aucun réseau détecté : vérifie ta connexion Wi-Fi ou Ethernet.', 'orange');
    return;
  }
  if (!new URLSearchParams(location.search).has('noscan')) startScan();
  persistUi();
}

init();
