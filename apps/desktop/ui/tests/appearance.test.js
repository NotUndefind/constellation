// Tests : palette de couleurs des appareils, teinte du ping.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PALETTE, KIND_COLORS, colorFor, latencyTone } from '../js/appearance.js';

const hex = /^#[0-9a-f]{6}$/i;

test('palette de 16 couleurs, noms valides pour le moteur Rust, uniques', () => {
  assert.equal(PALETTE.length, 16);
  const names = new Set();
  for (const c of PALETTE) {
    assert.match(c.name, /^[a-z-]{1,24}$/);
    assert.ok(c.label, `libellé manquant pour ${c.name}`);
    for (const t of ['light', 'dark']) assert.match(c[t], hex, `${c.name}.${t}`);
    names.add(c.name);
  }
  assert.equal(names.size, PALETTE.length);
});

test('chaque type a une couleur de la palette', () => {
  const names = new Set(PALETTE.map((c) => c.name));
  for (const [kind, color] of Object.entries(KIND_COLORS)) assert.ok(names.has(color), `${kind} → ${color}`);
  for (const kind of ['router', 'computer', 'phone', 'tv', 'server', 'virtualMachine', 'unknown']) assert.ok(KIND_COLORS[kind]);
});

test('colorFor : couleur perso, sinon celle du type, sinon gris', () => {
  assert.equal(colorFor({ kind: 'tv', customColor: 'pink' }).name, 'pink');
  assert.equal(colorFor({ kind: 'tv' }).name, KIND_COLORS.tv);
  assert.equal(colorFor({ kind: 'tv', customColor: 'nexiste-pas' }).name, KIND_COLORS.tv);
  assert.equal(colorFor({}).name, 'gray');
});

test('teinte du ping', () => {
  assert.equal(latencyTone(null), null);
  assert.equal(latencyTone(3), 'good');
  assert.equal(latencyTone(19.9), 'good');
  assert.equal(latencyTone(20), 'ok');
  assert.equal(latencyTone(79), 'ok');
  assert.equal(latencyTone(80), 'slow');
});
