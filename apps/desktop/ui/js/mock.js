// Faux moteur pour prévisualiser l'interface dans un navigateur (sans Tauri).

const handlers = new Map();
let settings = { theme: 'system', customRange: null, liveInterval: 30, showOffline: true };
const now = () => Math.floor(Date.now() / 1000);

const SAMPLE = [
  ['8c:97:ea:11:22:33', '192.168.1.254', 'Freebox', 'router', 'Box / routeur', { isGateway: true, dnsName: 'freebox-server.home', latencyMs: 2.1, webUrl: 'http://192.168.1.254' }],
  ['aa:8a:fe:10:20:30', '192.168.1.84', 'Ce Mac', 'thisMac', 'Ce Mac', { isSelf: true, randomMac: true, vendor: null, mdnsName: 'MacBook-Air.local.', latencyMs: 0 }],
  ['3c:07:54:12:34:56', '192.168.1.21', 'Apple', 'phone', 'Téléphone', { mdnsName: 'iPhone.local.', model: 'iPhone15,2', latencyMs: 38, services: [['_companion-link._tcp', 'Appareil Apple', 49153]] }],
  ['6c:2b:59:0a:1b:2c', '192.168.1.175', 'Dell', 'server', 'Serveur', { hostOf: 'Proxmox', dnsName: 'pve.home', latencyMs: 1.2, webUrl: 'https://pve.home:8006', websites: [{ url: 'https://192.168.1.175:8006', link: 'https://pve.home:8006', port: 8006, https: true, title: 'pve - Proxmox Virtual Environment', server: 'pve-api-daemon/3.0', status: 200 }] }],
  ['bc:24:11:a1:b2:c3', '192.168.1.177', 'Proxmox', 'virtualMachine', 'Machine hébergée', { hypervisor: 'Proxmox', parentKey: '6c:2b:59:0a:1b:2c', dnsName: 'pi.hole', latencyMs: 4.6, websites: [{ url: 'http://192.168.1.177', link: 'http://pi.hole', port: 80, https: false, title: 'Pi-hole - pi.hole', server: 'lighttpd/1.4.69', status: 200 }], services: [['_http._tcp', 'Page web', 80], ['_ssh._tcp', 'SSH', 22]], webUrl: 'http://192.168.1.177' }],
  ['bc:24:11:d4:e5:f6', '192.168.1.150', 'Proxmox', 'virtualMachine', 'Machine hébergée', { hypervisor: 'Proxmox', parentKey: '6c:2b:59:0a:1b:2c', dnsName: 'nextcloud.home', latencyMs: 3.1 }],
  ['bc:24:11:17:28:39', '192.168.1.161', 'Proxmox', 'virtualMachine', 'Machine hébergée', { hypervisor: 'Proxmox', parentKey: '6c:2b:59:0a:1b:2c', dnsName: 'cloudflared.home', latencyMs: 2.9 }],
  ['bc:24:11:4a:5b:6c', '192.168.1.180', 'Proxmox', 'virtualMachine', 'Machine hébergée', { hypervisor: 'Proxmox', parentKey: '6c:2b:59:0a:1b:2c', dnsName: 'proxmox.home', latencyMs: 2.2 }],
  ['bc:24:11:7d:8e:9f', '192.168.1.176', 'Proxmox', 'virtualMachine', 'Machine hébergée', { hypervisor: 'Proxmox', parentKey: '6c:2b:59:0a:1b:2c', online: false, lastSeen: now() - 5400 }],
  ['a8:29:48:0c:1d:2e', '192.168.1.181', 'TP-Link', 'virtualMachine', 'Machine hébergée', { manualParent: '6c:2b:59:0a:1b:2c', parentKey: '6c:2b:59:0a:1b:2c', dnsName: 'homeassistant.home', latencyMs: 5.5 }],
  ['00:11:32:aa:bb:cc', '192.168.1.30', 'Synology', 'nas', 'Stockage réseau', { netbiosName: 'NAS-SALON', netbiosGroup: 'WORKGROUP', latencyMs: 1.4, customName: 'NAS du salon', note: 'Sauvegardes Time Machine et photos.', webUrl: 'https://192.168.1.30:5001', websites: [{ url: 'http://192.168.1.30:5000', port: 5000, https: false, title: 'Synology DiskStation - NAS-SALON', server: 'nginx', status: 200, role: 'hidden' }, { url: 'https://192.168.1.30:5001', port: 5001, https: true, title: 'Synology DiskStation - NAS-SALON', server: 'nginx', status: 200, role: 'primary' }, { url: 'http://192.168.1.30:8096', port: 8096, https: false, title: 'Jellyfin', server: 'Kestrel', status: 200, role: 'other' }], services: [['_smb._tcp', 'Partage de fichiers (SMB)', 445], ['_adisk._tcp', 'Time Machine', 9], ['_http._tcp', 'Page web', 5000]] }],
  ['ec:71:db:3f:40:51', '192.168.1.101', 'Reolink', 'camera', 'Caméra', { latencyMs: 12 }],
  ['1c:c3:ab:62:73:84', '192.168.1.69', 'Espressif', 'smartHome', 'Maison connectée', { groupId: 'g-demo-esp', mdnsName: 'prise-bureau.local.', latencyMs: 21, services: [['_esphomelib._tcp', 'ESPHome', 6053]] }],
  ['1c:c3:ab:62:73:85', '192.168.1.70', 'Espressif', 'smartHome', 'Maison connectée', { groupId: 'g-demo-esp', mdnsName: 'prise-salon.local.', latencyMs: 18, services: [['_esphomelib._tcp', 'ESPHome', 6053]] }],
  ['1c:c3:ab:62:73:86', '192.168.1.71', 'Espressif', 'smartHome', 'Maison connectée', { groupId: 'g-demo-esp', mdnsName: 'capteur-garage.local.', online: false, lastSeen: now() - 7200 }],
  ['f4:f5:d8:00:11:22', '192.168.1.45', 'Google', 'tv', 'TV / streaming', { mdnsName: 'Chromecast-Salon.local.', model: 'Chromecast Ultra', latencyMs: 9.8, services: [['_googlecast._tcp', 'Chromecast', 8009]] }],
  ['00:0e:58:aa:bb:01', '192.168.1.52', 'Sonos', 'speaker', 'Enceinte', { mdnsName: 'Sonos-Cuisine.local.', latencyMs: 6.2, services: [['_sonos._tcp', 'Sonos', 1443], ['_spotify-connect._tcp', 'Spotify Connect', 1400]] }],
  ['00:80:77:12:34:56', '192.168.1.60', 'Brother', 'printer', 'Imprimante', { mdnsName: 'Brother-HL-L2350.local.', latencyMs: 3.3, services: [['_ipp._tcp', 'Imprimante (IPP)', 631]] }],
  ['74:56:3c:95:a6:b7', '192.168.1.117', 'GIGA-BYTE', 'computer', 'Ordinateur', { netbiosName: 'DESKTOP-4F2K', netbiosGroup: 'WORKGROUP', online: false, lastSeen: now() - 7200 }],
  ['da:a1:19:42:00:07', '192.168.1.88', null, 'unknown', 'Appareil', { randomMac: true, online: false, lastSeen: now() - 86400 * 3 }],
];

function device([mac, ip, vendor, kind, kindLabel, extra]) {
  const services = (extra.services || []).map(([k, label, port]) => ({ kind: k, label, port }));
  const d = {
    key: mac, ip, mac, vendor, kind, kindLabel, online: true, latencyMs: null, randomMac: false,
    isGateway: false, isSelf: false, dnsName: null, mdnsName: null, netbiosName: null, netbiosGroup: null,
    model: null, customName: null, note: null, websites: [], hypervisor: null, hostOf: null, parentKey: null, manualParent: null, detached: false, groupId: null, customIcon: null, customColor: null, firstSeen: now() - 86400 * 12, lastSeen: now(), webUrl: null,
    ...extra, services,
  };
  d.name = d.customName || d.mdnsName?.replace(/\.local\.?$/, '') || d.netbiosName || d.dnsName?.replace(/\.home$/, '') || (vendor ? `${kindLabel === 'Appareil' ? 'Appareil' : kindLabel} ${vendor}` : ip);
  if (d.isSelf) d.name = 'Ce Mac';
  return d;
}

const store = new Map(SAMPLE.map((s) => { const d = device(s); return [d.key, d]; }));

// Groupes libres (mêmes règles que le moteur : racines seulement, groupes vides supprimés).
const groups = new Map([['g-demo-esp', { id: 'g-demo-esp', name: 'ESP Wi-Fi', icon: null, color: null }]]);
const listGroups = () => [...groups.values()].sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()) || a.id.localeCompare(b.id));
let groupSeq = 0;

/** Efface les groupId orphelins et supprime les groupes vides ; renvoie les clés modifiées. */
function pruneGroups() {
  const touched = [];
  for (const d of store.values()) {
    if (d.groupId && !groups.has(d.groupId)) { d.groupId = null; touched.push(d.key); }
  }
  const used = new Set([...store.values()].map((d) => d.groupId).filter(Boolean));
  for (const id of [...groups.keys()]) if (!used.has(id)) groups.delete(id);
  return touched;
}

/** Résultat d'une opération sur les groupes, et événements `device` / `groups` associés. */
function groupChange(keys, ignored = []) {
  const devices = [...new Set(keys)].map((k) => store.get(k)).filter(Boolean).map((d) => ({ ...d }));
  devices.forEach((d) => fire('device', d));
  fire('groups', listGroups());
  return { groups: listGroups(), devices, ignored };
}

function assignGroup(id, keys) {
  const ok = keys.filter((k) => store.get(k) && !store.get(k).parentKey);
  const ignored = keys.filter((k) => !ok.includes(k));
  if (!ok.length) throw 'aucun appareil à la racine : les machines hébergées suivent leur hôte';
  const touched = [];
  for (const k of ok) {
    const d = store.get(k);
    if (d.groupId !== id) { d.groupId = id; touched.push(k); }
  }
  touched.push(...pruneGroups());
  return groupChange(touched, ignored);
}

function fire(event, payload) { handlers.get(event)?.forEach((fn) => fn({ payload })); }

let timer = null;
function fakeScan(range, live) {
  clearTimeout(timer);
  fire('scan-state', { running: true, live, range });
  fire('scan', { type: 'started', range, total: 254 });
  const steps = [
    [150, () => fire('scan', { type: 'phase', label: 'Ping de la plage', progress: 0.1 })],
    ...[...store.values()].filter((d) => d.online).map((d, i) => [250 + i * 90, () => fire('device', { ...d, lastSeen: now() })]),
    [1400, () => fire('scan', { type: 'phase', label: 'Identification des noms', progress: 0.65 })],
    [2200, () => fire('scan', { type: 'phase', label: 'Écoute Bonjour', progress: 0.85 })],
    [2900, () => { fire('scan', { type: 'finished', online: 10, durationMs: 2870, cancelled: false }); fire('scan-state', { running: false, live: false }); }],
  ];
  for (const [t, fn] of steps) setTimeout(fn, t);
}

export async function invoke(cmd, args) {
  switch (cmd) {
    case 'get_settings': return settings;
    case 'set_settings': settings = { ...args.settings }; return settings;
    case 'network_info': return { interfaces: [{ name: 'en0', ip: '192.168.1.84', mask: '255.255.255.0', prefix: 24, range: '192.168.1.1 - 192.168.1.254', hosts: 254 }], defaultInterface: 'en0', gateway: '192.168.1.254', defaultRange: '192.168.1.1 - 192.168.1.254', defaultHosts: 254 };
    case 'check_range': {
      const t = String(args.text).trim();
      if (!/^\d+\.\d+\.\d+\.\d+(\s*[-–]\s*[\d.]+|\/\d+)?$/.test(t)) throw 'adresse IP invalide : ' + t;
      return { range: t.replace(/\s*[-–]\s*/, ' - '), hosts: 99 };
    }
    case 'known_devices': return [...store.values()].map((d) => ({ ...d, online: false, latencyMs: null }));
    case 'update_device': {
      const d = store.get(args.key);
      Object.assign(d, { customName: args.customName, note: args.note });
      d.name = d.customName || device(SAMPLE.find((s) => s[0] === d.key)).name;
      return { ...d };
    }
    case 'forget_device': { store.delete(args.key); const t = pruneGroups(); groupChange(t); return null; }
    case 'clear_devices': {
      if (!args.keepCustom) groups.clear();
      for (const [k, d] of store) if (!args.keepCustom || !(d.customName || d.note || d.customIcon || d.customColor || d.manualParent || d.detached || d.groupId)) store.delete(k);
      pruneGroups();
      fire('groups', listGroups());
      return [...store.values()].map((d) => ({ ...d, online: false }));
    }
    case 'inspect_device': { await new Promise((r) => setTimeout(r, 700)); return { ...store.get(args.key) }; }
    case 'set_icon': { const d = store.get(args.key); d.customIcon = args.icon; return { ...d }; }
    case 'set_color': { const d = store.get(args.key); d.customColor = args.color; return { ...d }; }
    case 'group_devices': { const out = []; for (const k of args.keys) { const d = store.get(k); if (d) { d.manualParent = args.host; d.parentKey = args.host; d.detached = false; d.groupId = null; out.push({ ...d }); } } pruneGroups(); fire('groups', listGroups()); return out; }
    case 'ungroup_devices': {
      const touched = [];
      for (const k of args.keys) {
        const d = store.get(k);
        if (!d) continue;
        if (d.parentKey) { d.manualParent = null; d.parentKey = null; d.detached = true; touched.push(k); }
        else if (d.groupId) { d.groupId = null; touched.push(k); }
      }
      touched.push(...pruneGroups());
      return groupChange(touched).devices;
    }
    case 'known_groups': return listGroups();
    case 'create_group': {
      const name = String(args.name ?? '').trim();
      if (!name) throw 'nom de groupe vide';
      if ([...name].length > 64) throw 'nom de groupe trop long';
      const id = `g-mock-${Date.now()}-${groupSeq++}`;
      groups.set(id, { id, name, icon: args.icon || null, color: args.color || null });
      try { return assignGroup(id, args.keys); } catch (e) { groups.delete(id); throw e; }
    }
    case 'add_to_group': {
      if (!groups.has(args.id)) throw 'groupe inconnu';
      return assignGroup(args.id, args.keys);
    }
    case 'update_group': {
      const g = groups.get(args.id);
      if (!g) throw 'groupe inconnu';
      if ('name' in args && args.name != null) {
        const n = String(args.name).trim();
        if (!n) throw 'nom de groupe vide';
        if ([...n].length > 64) throw 'nom de groupe trop long';
        g.name = n;
      }
      if ('icon' in args && args.icon != null) g.icon = args.icon || null;
      if ('color' in args && args.color != null) g.color = args.color || null;
      fire('groups', listGroups());
      return { groups: listGroups(), devices: [], ignored: [] };
    }
    case 'delete_group': {
      if (!groups.delete(args.id)) throw 'groupe inconnu';
      return groupChange(pruneGroups());
    }
    case 'set_parent': {
      const d = store.get(args.key);
      d.detached = args.mode === 'none';
      d.manualParent = args.mode === 'host' ? args.host : null;
      d.parentKey = args.mode === 'host' ? args.host : args.mode === 'none' ? null : (d.hypervisor ? '6c:2b:59:0a:1b:2c' : null);
      if (args.mode === 'host') d.groupId = null;
      const out = [args.key, ...pruneGroups()];
      fire('groups', listGroups());
      return [...new Set(out)].map((k) => ({ ...store.get(k) }));
    }
    case 'open_url': window.open(args.url, '_blank'); return null;
    case 'open_local_network_settings': return null;
    case 'start_scan': { const r = args.range || '192.168.1.1 - 192.168.1.254'; fakeScan(r, args.live); return r; }
    case 'stop_scan': fire('scan-state', { running: false, live: false }); return null;
    default: throw `commande inconnue : ${cmd}`;
  }
}

export async function listen(event, fn) {
  if (!handlers.has(event)) handlers.set(event, new Set());
  handlers.get(event).add(fn);
  return () => handlers.get(event).delete(fn);
}
