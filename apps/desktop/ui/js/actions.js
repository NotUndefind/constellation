// Actions partagées entre les vues : scan, réglages, appareils.

import { api } from './api.js';
import { state, emit, currentRange } from './store.js';
import { toast } from './ui.js';

export async function startScan({ live = state.scan.live } = {}) {
  try {
    state.localNetworkDenied = false;
    emit('local-network');
    const range = await api.startScan(state.settings?.customRange || null, live);
    state.scan = { ...state.scan, running: true, live, range, phase: 'Démarrage', progress: 0 };
    emit('scan-changed');
  } catch (err) {
    toast(`Scan impossible : ${err}`, 'red');
  }
}

export async function stopScan() {
  await api.stopScan().catch(() => {});
  state.scan = { ...state.scan, live: false };
  emit('scan-changed');
}

export async function saveSettings(patch) {
  const prev = state.settings;
  state.settings = { ...prev, ...patch };
  try {
    state.settings = await api.setSettings(state.settings);
    emit('settings-changed', patch);
    return true;
  } catch (err) {
    state.settings = prev;
    emit('settings-changed', {});
    toast(`Réglage non enregistré : ${err}`, 'red');
    return false;
  }
}

export async function updateDevice(key, customName, note) {
  const d = await api.updateDevice(key, customName || null, note || null);
  state.devices.set(d.key, { ...state.devices.get(d.key), ...d });
  emit('devices-changed', d);
  return d;
}

/** mode : 'auto' | 'none' | 'host' (avec host = clé de l'hôte). */
export async function setParent(key, mode, host = null) {
  try {
    const changed = await api.setParent(key, mode, host);
    for (const d of changed) state.devices.set(d.key, d);
    emit('devices-changed', changed[0]);
  } catch (err) {
    toast(`Rattachement impossible : ${err}`, 'red');
  }
}

export async function forgetDevice(key) {
  await api.forgetDevice(key);
  state.devices.delete(key);
  if (state.selected === key) state.selected = null;
  emit('devices-changed', { key });
  emit('selection-changed');
}

export { currentRange };
