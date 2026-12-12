// Tests du modèle du tableau : node --test apps/desktop/ui/tests/
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ipToInt, ipSpan, buildRows, compare, matches } from '../js/table-model.js';

const dev = (key, ip, extra = {}) => ({ key, ip, name: extra.name ?? key, online: true, latencyMs: 1, ...extra });

// Un labo maison : un hôte Proxmox et ses VMs.
function lab() {
  return [
    dev('host', '192.168.1.175', { name: 'Dell', hostOf: 'Proxmox' }),
    dev('vm1', '192.168.1.150', { name: 'nextcloud', parentKey: 'host' }),
    dev('vm2', '192.168.1.181', { name: 'homeassistant', parentKey: 'host' }),
    dev('vm3', '192.168.1.161', { name: 'cloudflared', parentKey: 'host', online: false }),
    dev('box', '192.168.1.254', { name: 'Freebox' }),
    dev('tv', '192.168.1.45', { name: 'Chromecast', online: false }),
  ];
}

test('ipToInt trie numériquement', () => {
  assert.ok(ipToInt('192.168.1.9') < ipToInt('192.168.1.10'));
  assert.equal(ipToInt(null), Number.MAX_SAFE_INTEGER);
});

test('ipSpan résume une plage', () => {
  assert.equal(ipSpan(['192.168.1.181', '192.168.1.150', '192.168.1.175']), '192.168.1.150 – .181');
  assert.equal(ipSpan(['192.168.1.4']), '192.168.1.4');
  assert.equal(ipSpan(['10.0.0.1', '10.0.1.2']), '10.0.0.1 – 10.0.1.2');
  assert.equal(ipSpan([]), '');
  assert.equal(ipSpan([null, '10.0.0.3']), '10.0.0.3');
});

test('les VMs sont repliées sous leur hôte', () => {
  const rows = buildRows(lab(), { expanded: new Set() });
  assert.deepEqual(new Set(rows.map((r) => r.device.key)), new Set(['host', 'box', 'tv']));
  const host = rows.find((r) => r.device.key === 'host');
  assert.equal(host.childCount, 3);
  assert.equal(host.onlineChildren, 2);
  assert.equal(host.span, '192.168.1.150 – .181');
  assert.ok(!rows.some((r) => r.device.key === 'vm1'), 'VMs cachées quand replié');
});

test('déplier montre les VMs juste sous l’hôte, triées par IP', () => {
  const rows = buildRows(lab(), { expanded: new Set(['host']), sort: { col: 'ip', dir: 1 } });
  const keys = rows.map((r) => r.device.key);
  const i = keys.indexOf('host');
  assert.deepEqual(keys.slice(i + 1, i + 4), ['vm1', 'vm3', 'vm2']);
  assert.equal(rows[i + 1].depth, 1);
  assert.equal(rows[i].depth, 0);
});

test('tri par IP par défaut, en ligne d’abord', () => {
  const keys = buildRows(lab(), { expanded: new Set() }).map((r) => r.device.key);
  assert.deepEqual(keys, ['host', 'box', 'tv']);
});

test('tri par nom décroissant', () => {
  const keys = buildRows(lab(), { sort: { col: 'name', dir: -1 }, onlineFirst: false }).map((r) => r.device.key);
  assert.deepEqual(keys, ['box', 'host', 'tv']);
});

test('filtre « en ligne » : un hôte reste si une de ses VMs est en ligne', () => {
  const devices = lab();
  devices[0].online = false; // hôte éteint, VMs encore vues
  const rows = buildRows(devices, { filter: 'online', expanded: new Set(['host']) });
  const keys = rows.map((r) => r.device.key);
  assert.ok(keys.includes('host'));
  assert.ok(keys.includes('vm1'));
  assert.ok(!keys.includes('vm3'), 'VM hors ligne masquée');
  assert.ok(!keys.includes('tv'));
});

test('filtre « hors ligne »', () => {
  const keys = buildRows(lab(), { filter: 'offline', expanded: new Set(['host']) }).map((r) => r.device.key);
  assert.deepEqual(keys, ['host', 'vm3', 'tv']);
});

test('la recherche trouve une VM et déplie son hôte', () => {
  const rows = buildRows(lab(), { query: 'homeassistant', expanded: new Set() });
  assert.deepEqual(rows.map((r) => r.device.key), ['host', 'vm2']);
  assert.equal(rows[0].forcedOpen, true);
});

test('masquer les hors ligne', () => {
  const keys = buildRows(lab(), { showOffline: false, expanded: new Set(['host']) }).map((r) => r.device.key);
  assert.ok(!keys.includes('tv'));
  assert.ok(!keys.includes('vm3'));
});

test('un enfant dont le parent a disparu revient à la racine', () => {
  const rows = buildRows([dev('orphan', '10.0.0.2', { parentKey: 'ghost' })], {});
  assert.equal(rows.length, 1);
  assert.equal(rows[0].depth, 0);
});

test('compare : latence vide à la fin, quel que soit le sens', () => {
  const a = { online: true, latencyMs: null }, b = { online: true, latencyMs: 5 }, c = { online: true, latencyMs: 2 };
  assert.deepEqual([a, b, c].sort((x, y) => compare(x, y, 'latency', 1)), [c, b, a]);
  assert.deepEqual([a, b, c].sort((x, y) => compare(x, y, 'latency', -1)), [b, c, a]);
});

test('matches cherche dans tous les champs, mots multiples', () => {
  const d = { name: 'NAS', ip: '192.168.1.30', vendor: 'Synology', note: 'sauvegardes', services: [{ label: 'Time Machine' }] };
  assert.ok(matches(d, 'syno 1.30'));
  assert.ok(matches(d, 'time machine'));
  assert.ok(!matches(d, 'apple'));
  assert.ok(matches(d, ''));
});

test('dans un groupe déplié, le dernier enfant est marqué (pour le trait d’arbre)', () => {
  const rows = buildRows(lab(), { expanded: new Set(['host']) });
  const kids = rows.filter((r) => r.depth === 1);
  assert.deepEqual(kids.map((r) => r.last), [false, false, true]);
  assert.equal(rows.find((r) => r.device.key === 'host').last, undefined);
});

test('recherche et tri par site web', () => {
  const a = { key: 'a', ip: '10.0.0.1', name: 'A', online: true, webUrl: 'http://10.0.0.1', websites: [{ url: 'http://10.0.0.1', title: 'Pi-hole' }] };
  const b = { key: 'b', ip: '10.0.0.2', name: 'B', online: true, webUrl: 'https://10.0.0.2:8006', websites: [{ url: 'https://10.0.0.2:8006', title: 'Proxmox' }] };
  const c = { key: 'c', ip: '10.0.0.3', name: 'C', online: true };
  assert.ok(matches(a, 'pi-hole'));
  assert.ok(!matches(c, 'pi-hole'));
  const keys = buildRows([c, b, a], { sort: { col: 'web', dir: 1 } }).map((r) => r.device.key);
  assert.deepEqual(keys, ['a', 'b', 'c'], 'sans site à la fin');
});

// --- Groupes libres ---
const G1 = { id: 'g1', name: 'ESP', icon: null, color: null };
function esps(extra = {}) {
  return [
    dev('e1', '192.168.1.150', { name: 'capteur-1', groupId: 'g1' }),
    dev('e2', '192.168.1.151', { name: 'capteur-2', groupId: 'g1', ...extra }),
    dev('e3', '192.168.1.152', { name: 'capteur-3', groupId: 'g1', online: false }),
    dev('box', '192.168.1.254', { name: 'Freebox' }),
  ];
}
const grp = (devices, o = {}) => buildRows(devices, { groups: [G1], ...o });

test('groupe libre : en-tête + membres', () => {
  const rows = grp(esps(), { expanded: new Set(['group:g1']) });
  assert.equal(rows[0].group.id, 'g1');
  assert.equal(rows[0].device, null);
  assert.equal(rows[0].childCount, 3);
  assert.equal(rows[0].onlineChildren, 2);
  assert.equal(rows[0].span, '192.168.1.150 – .152');
  assert.deepEqual(rows.slice(1, 4).map((r) => r.depth), [1, 1, 1]);
  assert.equal(rows[3].last, true);
});

test('groupe replié', () => {
  const rows = grp(esps());
  assert.equal(rows.filter((r) => r.group).length, 1);
  assert.equal(rows.length, 2);
});

test('hôte membre → VM en profondeur 2', () => {
  const devices = [
    dev('h', '192.168.1.10', { name: 'hote', groupId: 'g1' }),
    dev('v', '192.168.1.11', { name: 'vm', parentKey: 'h' }),
  ];
  const rows = grp(devices, { expanded: new Set(['group:g1', 'h']) });
  assert.equal(rows[0].childCount, 1);
  assert.deepEqual(rows.map((r) => r.depth), [0, 1, 2]);
});

test('membre devenu VM ignoré', () => {
  const devices = [
    dev('h', '192.168.1.10', { name: 'hote' }),
    dev('v', '192.168.1.11', { name: 'vm', parentKey: 'h', groupId: 'g1' }),
  ];
  const rows = grp(devices, { expanded: new Set(['h']) });
  assert.equal(rows.some((r) => r.group), false);
  assert.equal(rows.find((r) => r.device?.key === 'v').depth, 1);
});

test('recherche par nom de groupe', () => {
  const rows = grp(esps(), { query: 'esp' });
  assert.equal(rows[0].group.id, 'g1');
  assert.equal(rows[0].forcedOpen, true);
  assert.equal(rows.filter((r) => r.depth === 1).length, 3);
});

test('recherche par nom de groupe : les VM d’un hôte membre restent dépliables', () => {
  const devices = [
    dev('h', '192.168.1.10', { name: 'hote', groupId: 'g1' }),
    dev('v', '192.168.1.11', { name: 'vm', parentKey: 'h' }),
  ];
  const rows = grp(devices, { query: 'esp', expanded: new Set(['group:g1', 'h']) });
  assert.ok(rows.some((r) => r.device?.key === 'v'));
});

test('recherche sur un seul membre', () => {
  const rows = grp(esps(), { query: 'capteur-2' });
  assert.equal(rows.length, 2);
  assert.equal(rows[1].device.key, 'e2');
  assert.equal(rows[0].forcedOpen, true);
});

test('filtre en ligne : groupe hors ligne masqué', () => {
  const devices = esps().map((d) => (d.groupId ? { ...d, online: false } : d));
  const rows = grp(devices, { filter: 'online', expanded: new Set(['group:g1']) });
  assert.equal(rows.some((r) => r.group), false);
  assert.equal(rows.length, 1);
});

test('groupId inconnu : racine normale', () => {
  const rows = grp([dev('x', '192.168.1.5', { groupId: 'zz' })]);
  assert.equal(rows.length, 1);
  assert.equal(rows[0].depth, 0);
  assert.equal(rows[0].group, undefined);
});

test('matches : nom de groupe', () => {
  assert.equal(matches({ name: 'a' }, 'esp', 'ESP'), true);
  assert.equal(matches({ name: 'a' }, 'esp'), false);
});
