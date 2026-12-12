// Pont vers Rust. Si window.__TAURI__ est absent (navigateur), on bascule sur un mock.

const tauri = window.__TAURI__;
export const isMock = !tauri?.core?.invoke;

let mockModule = null;
async function mock() {
  if (!mockModule) mockModule = await import('./mock.js');
  return mockModule;
}

export async function invoke(cmd, args = {}) {
  if (!isMock) return tauri.core.invoke(cmd, args);
  return (await mock()).invoke(cmd, args);
}

/** Retourne une fonction de désabonnement. */
export async function listen(event, handler) {
  if (!isMock) return tauri.event.listen(event, handler);
  return (await mock()).listen(event, handler);
}

// Raccourcis typés (cf. docs/contract.md)
export const api = {
  getSettings: () => invoke('get_settings'),
  setSettings: (settings) => invoke('set_settings', { settings }),
  networkInfo: () => invoke('network_info'),
  checkRange: (text) => invoke('check_range', { text }),
  knownDevices: () => invoke('known_devices'),
  updateDevice: (key, customName, note) => invoke('update_device', { key, customName, note }),
  forgetDevice: (key) => invoke('forget_device', { key }),
  clearDevices: (keepCustom) => invoke('clear_devices', { keepCustom }),
  inspectDevice: (key) => invoke('inspect_device', { key }),
  setIcon: (key, icon) => invoke('set_icon', { key, icon: icon || null }),
  setColor: (key, color) => invoke('set_color', { key, color: color || null }),
  groupDevices: (host, keys) => invoke('group_devices', { host, keys }),
  ungroupDevices: (keys) => invoke('ungroup_devices', { keys }),
  setParent: (key, mode, host) => invoke('set_parent', { key, mode, host: host || null }),
  knownGroups: () => invoke('known_groups'),
  createGroup: (name, icon, color, keys) => invoke('create_group', { name, icon: icon || null, color: color || null, keys }),
  addToGroup: (id, keys) => invoke('add_to_group', { id, keys }),
  updateGroup: (id, patch) => invoke('update_group', { id, ...patch }),
  deleteGroup: (id) => invoke('delete_group', { id }),
  openUrl: (url) => invoke('open_url', { url }),
  openLocalNetworkSettings: () => invoke('open_local_network_settings'),
  startScan: (range, live) => invoke('start_scan', { range: range || null, live }),
  stopScan: () => invoke('stop_scan'),
};
