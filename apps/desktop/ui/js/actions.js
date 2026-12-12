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

/** Détails lus au clic (sites web, nom DNS vérifié) : ne ralentit pas le scan. */
export async function inspectDevice(key, { force = false } = {}) {
  const d = state.devices.get(key);
  if (!d?.online || !d.ip || state.inspecting.has(key) || (!force && state.inspected.has(key))) return;
  state.inspecting.add(key);
  emit('inspect-changed', key);
  try {
    const fresh = await api.inspectDevice(key);
    state.devices.set(fresh.key, fresh);
    state.inspected.add(key);
    emit('devices-changed', fresh);
  } catch (err) {
    toast(`Inspection impossible : ${err}`, 'red');
  } finally {
    state.inspecting.delete(key);
    emit('inspect-changed', key);
  }
}

/** icon : nom Lucide, ou null pour l'icône automatique. */
export async function setIcon(key, icon) {
  try {
    const d = await api.setIcon(key, icon);
    state.devices.set(d.key, { ...state.devices.get(d.key), ...d });
    emit('devices-changed', d);
    return true;
  } catch (err) {
    toast(`Icône non enregistrée : ${err}`, 'red');
    return false;
  }
}

export async function setColor(key, color) {
  try {
    const d = await api.setColor(key, color);
    state.devices.set(d.key, { ...state.devices.get(d.key), ...d });
    emit('devices-changed', d);
    return true;
  } catch (err) {
    toast(`Couleur non enregistrée : ${err}`, 'red');
    return false;
  }
}

const applyChanged = (changed) => { for (const d of changed) { state.devices.set(d.key, d); emit('devices-changed', d); } };

export async function groupDevices(host, keys) {
  try { applyChanged(await api.groupDevices(host, keys)); return true; }
  catch (err) { toast(`Regroupement impossible : ${err}`, 'red'); return false; }
}

export async function ungroupDevices(keys) {
  try { const changed = await api.ungroupDevices(keys); applyChanged(changed); return changed.length; }
  catch (err) { toast(`Dégroupement impossible : ${err}`, 'red'); return 0; }
}

/** mode : 'auto' | 'none' | 'host' (avec host = clé de l'hôte). */
export async function setParent(key, mode, host = null) {
  try {
    applyChanged(await api.setParent(key, mode, host));
  } catch (err) {
    toast(`Rattachement impossible : ${err}`, 'red');
  }
}

// ---------- Groupes libres ----------

/** Applique le résultat d'une commande de groupe ({ groups, devices, ignored }) à l'état. */
function applyGroupChange(change) {
  state.groups = new Map(change.groups.map((g) => [g.id, g]));
  for (const d of change.devices) state.devices.set(d.key, d);
  const gone = state.selectedGroup && !state.groups.has(state.selectedGroup);
  if (gone) state.selectedGroup = null;
  emit('devices-changed', null);
  if (gone) emit('selection-changed');
  if (change.ignored?.length) {
    const n = change.ignored.length;
    toast(`${n} machine${n > 1 ? 's' : ''} hébergée${n > 1 ? 's' : ''} ignorée${n > 1 ? 's' : ''} : elles suivent leur hôte`, 'orange');
  }
  return change;
}

async function groupCall(call) {
  try { return applyGroupChange(await call()); }
  catch (err) { toast(`Groupe : ${err}`, 'red'); return null; }
}

export const createGroup = (name, icon, color, keys) => groupCall(() => api.createGroup(name, icon, color, keys));
export const addToGroup = (id, keys) => groupCall(() => api.addToGroup(id, keys));
export const updateGroup = (id, patch) => groupCall(() => api.updateGroup(id, patch));
export const deleteGroup = (id) => groupCall(() => api.deleteGroup(id));

/** Vide le tableau ; keepCustom garde les appareils personnalisés. */
export async function clearDevices(keepCustom) {
  try {
    const left = await api.clearDevices(keepCustom);
    const removed = state.devices.size - left.length;
    state.devices = new Map(left.map((d) => [d.key, d]));
    state.selection = { keys: new Set(), anchor: null };
    state.selected = null;
    // Les groupes vides disparaissent avec leurs appareils : le groupe sélectionné ne doit plus pointer dans le vide.
    const groupGone = state.selectedGroup && !left.some((d) => d.groupId === state.selectedGroup);
    if (groupGone) { state.groups.delete(state.selectedGroup); state.selectedGroup = null; }
    state.inspected.clear();
    emit('devices-changed', null);
    emit('selection-changed');
    toast(`${removed} appareil${removed > 1 ? 's' : ''} retiré${removed > 1 ? 's' : ''} du tableau`, 'green');
  } catch (err) {
    toast(`Impossible de vider le tableau : ${err}`, 'red');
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
