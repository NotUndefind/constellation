// Tests : sélection multiple dans le tableau et hôte proposé pour ⌘G.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { nextSelection, suggestHost } from '../js/selection.js';

const order = ['a', 'b', 'c', 'd', 'e'];
const sel = (keys, anchor = keys[0] ?? null) => ({ keys: new Set(keys), anchor });

test('clic simple : sélection unique', () => {
  const s = nextSelection(sel(['a', 'b']), 'c', {}, order);
  assert.deepEqual([...s.keys], ['c']);
  assert.equal(s.anchor, 'c');
});

test('⌘+clic : ajoute ou retire', () => {
  let s = nextSelection(sel(['a']), 'c', { meta: true }, order);
  assert.deepEqual([...s.keys].sort(), ['a', 'c']);
  s = nextSelection(s, 'a', { meta: true }, order);
  assert.deepEqual([...s.keys], ['c']);
});

test('⇧+clic : plage depuis l’ancre, dans les deux sens', () => {
  assert.deepEqual([...nextSelection(sel(['b']), 'd', { shift: true }, order).keys], ['b', 'c', 'd']);
  assert.deepEqual([...nextSelection(sel(['d']), 'b', { shift: true }, order).keys], ['b', 'c', 'd']);
  // L'ancre reste la même pour enchaîner.
  assert.equal(nextSelection(sel(['b']), 'd', { shift: true }, order).anchor, 'b');
});

test('⇧+clic sans ancre visible : sélection unique', () => {
  assert.deepEqual([...nextSelection(sel([], 'zz'), 'c', { shift: true }, order).keys], ['c']);
});

const dev = (key, extra = {}) => ({ key, ip: extra.ip || '10.0.0.' + key.length, ...extra });

test('hôte proposé : hôte d’hyperviseur d’abord', () => {
  const devices = [dev('vm', { ip: '10.0.0.2', hypervisor: 'Proxmox' }), dev('pve', { ip: '10.0.0.9', hostOf: 'Proxmox' })];
  assert.equal(suggestHost(['vm', 'pve'], devices), 'pve');
});

test('hôte proposé : puis une machine qui a déjà des enfants', () => {
  const devices = [dev('a', { ip: '10.0.0.2' }), dev('b', { ip: '10.0.0.3' }), dev('x', { ip: '10.0.0.4', parentKey: 'b' })];
  assert.equal(suggestHost(['a', 'b'], devices), 'b');
});

test('hôte proposé : puis une machine physique, puis la plus petite IP', () => {
  const devices = [dev('c1', { ip: '10.0.0.2', hypervisor: 'Docker' }), dev('nas', { ip: '10.0.0.30' }), dev('c2', { ip: '10.0.0.3', hypervisor: 'Docker' })];
  assert.equal(suggestHost(['c1', 'nas', 'c2'], devices), 'nas');
  assert.equal(suggestHost(['b', 'a'], [dev('a', { ip: '10.0.0.20' }), dev('b', { ip: '10.0.0.9' })]), 'b');
});

test('hôte proposé : un enfant sélectionné pointe vers son hôte actuel', () => {
  const devices = [dev('h', { ip: '10.0.0.1' }), dev('k', { ip: '10.0.0.5', parentKey: 'h' }), dev('z', { ip: '10.0.0.6' })];
  assert.equal(suggestHost(['k', 'z'], devices), 'h');
  assert.equal(suggestHost([], devices), null);
});

import { planDrop, dragKeys, defaultGroupMode } from '../js/selection.js';

const net = () => [
  { key: 'host', ip: '10.0.0.1' },
  { key: 'vm', ip: '10.0.0.2', parentKey: 'host' },
  { key: 'a', ip: '10.0.0.3' },
  { key: 'b', ip: '10.0.0.4' },
];

test('glisser : la ligne tirée, ou toute la sélection si elle en fait partie', () => {
  assert.deepEqual(dragKeys('a', new Set(['a', 'b'])), ['a', 'b']);
  assert.deepEqual(dragKeys('a', new Set(['b'])), ['a']);
  assert.deepEqual(dragKeys('a', new Set()), ['a']);
});

test('déposer sur une machine : grouper dessous', () => {
  assert.deepEqual(planDrop(['a', 'b'], 'host', net()), { action: 'group', host: 'host', keys: ['a', 'b'] });
});

test('déposer sur une machine hébergée : grouper sous son hôte', () => {
  assert.deepEqual(planDrop(['a'], 'vm', net()), { action: 'group', host: 'host', keys: ['a'] });
});

test('déposer sur soi-même ou dans son propre groupe : rien', () => {
  assert.equal(planDrop(['a'], 'a', net()), null);
  assert.equal(planDrop(['vm'], 'host', net()), null, 'déjà rangé dessous');
  assert.equal(planDrop(['host', 'a'], 'vm', net()), null, 'un hôte ne peut pas aller sous sa propre machine');
  assert.equal(planDrop([], 'host', net()), null);
  assert.equal(planDrop(['a'], 'inconnu', net()), null);
});

test('la cible fait partie du lot : elle devient l’hôte des autres', () => {
  assert.deepEqual(planDrop(['a', 'b'], 'b', net()), { action: 'group', host: 'b', keys: ['a'] });
});

test('zone « sortir du groupe » : seulement ceux qui sont rangés', () => {
  assert.deepEqual(planDrop(['vm', 'a'], null, net()), { action: 'ungroup', keys: ['vm'] });
  assert.equal(planDrop(['a'], null, net()), null);
});

const libre = () => [
  { key: 'esp1', ip: '10.0.0.10' },
  { key: 'esp2', ip: '10.0.0.11' },
  { key: 'esp3', ip: '10.0.0.12' },
  { key: 'host', ip: '10.0.0.1', hostOf: 'Proxmox' },
  { key: 'vm', ip: '10.0.0.2', parentKey: 'host' },
  { key: 'rangé', ip: '10.0.0.20', groupId: 'g1' },
];

test('planDrop sur en-tête de groupe', () => {
  assert.deepEqual(planDrop(['esp1', 'esp2'], { group: 'g2' }, libre()), { action: 'add-group', id: 'g2', keys: ['esp1', 'esp2'] });
  assert.equal(planDrop(['rangé'], { group: 'g1' }, libre()), null, 'déjà dans ce groupe');
});

test('planDrop ignore les VM', () => {
  assert.deepEqual(planDrop(['esp1', 'vm', 'rangé'], { group: 'g2' }, libre()), { action: 'add-group', id: 'g2', keys: ['esp1', 'rangé'] });
  assert.equal(planDrop(['vm'], { group: 'g2' }, libre()), null, 'une VM seule : rien à ajouter');
});

test('planDrop null sort d’un groupe libre', () => {
  assert.deepEqual(planDrop(['rangé', 'esp1'], null, libre()), { action: 'ungroup', keys: ['rangé'] });
  assert.deepEqual(planDrop(['vm'], null, libre()), { action: 'ungroup', keys: ['vm'] });
});

test('defaultGroupMode free pour 3 ESP', () => {
  assert.equal(defaultGroupMode(['esp1', 'esp2', 'esp3'], libre()), 'free');
});

test('defaultGroupMode host avec un hyperviseur', () => {
  assert.equal(defaultGroupMode(['esp1', 'host'], libre()), 'host');
  assert.equal(defaultGroupMode(['esp1', 'vm'], libre()), 'free', 'une VM seule ne fait pas un hôte');
});
