import test from 'node:test';
import assert from 'node:assert/strict';

globalThis.window = globalThis.window ?? {};
const { invoke } = await import('../js/mock.js');

const RACINES = ['ec:71:db:3f:40:51', '00:80:77:12:34:56'];

test('create_group puis delete_group sur des racines', async () => {
  const avant = (await invoke('known_groups')).length;
  const ch = await invoke('create_group', { name: 'Test', icon: null, color: null, keys: RACINES });
  assert.equal(ch.groups.length, avant + 1);
  assert.deepEqual(ch.devices.map((d) => d.key).sort(), [...RACINES].sort());
  const id = ch.devices[0].groupId;
  assert.ok(ch.devices.every((d) => d.groupId === id));

  const del = await invoke('delete_group', { id });
  assert.equal(del.groups.length, avant);
  assert.deepEqual(del.devices.map((d) => d.groupId), [null, null]);
});

test('une machine hébergée est ignorée', async () => {
  const vm = 'bc:24:11:a1:b2:c3';
  const ch = await invoke('create_group', { name: 'Mixte', keys: [RACINES[0], vm] });
  assert.deepEqual(ch.ignored, [vm]);
  await invoke('delete_group', { id: ch.devices[0].groupId });
});

test('le groupe de démo existe avec 3 appareils', async () => {
  const groups = await invoke('known_groups');
  const esp = groups.find((g) => g.name === 'ESP Wi-Fi');
  assert.ok(esp);
  const membres = (await invoke('known_devices')).filter((d) => d.groupId === esp.id);
  assert.equal(membres.length, 3);
});

test('ungroup_devices retire le groupId sans détacher', async () => {
  const ch = await invoke('create_group', { name: 'U', keys: [RACINES[0]] });
  const out = await invoke('ungroup_devices', { keys: [RACINES[0]] });
  assert.equal(out.length, 1);
  assert.equal(out[0].groupId, null);
  assert.equal(out[0].detached, false);
  assert.ok(!(await invoke('known_groups')).some((g) => g.id === ch.devices[0].groupId));
});

test('clear_devices keepCustom garde un membre de groupe, sinon vide les groupes', async () => {
  await invoke('create_group', { name: 'K', keys: [RACINES[0]] });
  const restants = await invoke('clear_devices', { keepCustom: true });
  assert.ok(restants.some((d) => d.key === RACINES[0] && d.groupId));
  assert.ok((await invoke('known_groups')).some((g) => g.name === 'K'));
  await invoke('clear_devices', { keepCustom: false });
  assert.equal((await invoke('known_groups')).length, 0);
});
