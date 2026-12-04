// Tests du jeu d'icônes Lucide (données réelles vendorisées dans ui/vendor/lucide).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createIconSet, KIND_ICONS, SUGGESTED, FALLBACK_ICON, CHROME_ICONS } from '../js/icon-set.js';

const data = JSON.parse(readFileSync(new URL('../vendor/lucide/lucide.json', import.meta.url), 'utf8'));
const set = createIconSet(data);

test('le jeu contient les icônes Lucide', () => {
  assert.ok(set.size > 1500);
  assert.ok(set.has('router'));
  assert.ok(!set.has('nexiste-pas'));
});

test('chaque type d’appareil a une icône Lucide existante', () => {
  for (const kind of ['router', 'computer', 'phone', 'tablet', 'tv', 'speaker', 'printer', 'nas', 'camera', 'console', 'smartHome', 'server', 'virtualMachine', 'thisMac', 'unknown']) {
    assert.ok(KIND_ICONS[kind], `pas d'icône pour ${kind}`);
    assert.ok(set.has(KIND_ICONS[kind]), `${KIND_ICONS[kind]} absente de Lucide`);
  }
  assert.ok(set.has(FALLBACK_ICON));
});

test('les suggestions existent toutes et ont un libellé français', () => {
  assert.ok(SUGGESTED.length >= 30);
  for (const s of SUGGESTED) {
    assert.ok(set.has(s.name), `${s.name} absente`);
    assert.ok(s.label && s.label.length > 1);
  }
});

test('iconFor : icône perso, sinon celle du type, sinon le repli', () => {
  assert.equal(set.iconFor({ kind: 'tv', customIcon: 'gamepad-2' }), 'gamepad-2');
  assert.equal(set.iconFor({ kind: 'tv' }), KIND_ICONS.tv);
  assert.equal(set.iconFor({ kind: 'tv', customIcon: 'supprimee-depuis' }), KIND_ICONS.tv, 'icône perso disparue → type');
  assert.equal(set.iconFor({ kind: 'inconnu' }), FALLBACK_ICON);
  assert.equal(set.iconFor({}), FALLBACK_ICON);
});

test('svg produit un SVG au trait, taille demandée', () => {
  const s = set.svg('router', 20);
  assert.match(s, /^<svg /);
  assert.match(s, /width="20" height="20"/);
  assert.match(s, /viewBox="0 0 24 24"/);
  assert.match(s, /stroke="currentColor"/);
  assert.match(s, /<rect|<path/);
  assert.equal(set.svg('nexiste-pas', 16), set.svg(FALLBACK_ICON, 16));
});

test('svg échappe les attributs', () => {
  const evil = createIconSet({ icons: { x: [['path', { d: '"><script>alert(1)</script>' }]] }, tags: {} });
  assert.ok(!evil.svg('x', 16).includes('<script>'));
});

test('recherche par nom, mot-clé anglais ou mot français', () => {
  assert.ok(set.search('router').includes('router'));
  assert.ok(set.search('imprimante').includes('printer'));
  assert.ok(set.search('serveur').includes('server'));
  assert.ok(set.search('console').includes('gamepad-2'));
  assert.ok(set.search('télé').includes('tv'));
  // Le nom exact passe en premier.
  assert.equal(set.search('tv')[0], 'tv');
  // Limite respectée, recherche vide = suggestions.
  assert.equal(set.search('a', 10).length, 10);
  assert.deepEqual(set.search('').slice(0, 3), SUGGESTED.slice(0, 3).map((s) => s.name));
  assert.deepEqual(set.search('zzzzzzzz'), []);
});

test('les icônes de l’interface existent toutes dans Lucide', () => {
  for (const [ui, name] of Object.entries(CHROME_ICONS)) assert.ok(set.has(name), `${ui} → ${name} absente`);
  for (const ui of ['scan', 'stop', 'search', 'settings', 'edit', 'copy', 'open', 'trash', 'close', 'chevron', 'lock', 'sidebar']) {
    assert.ok(CHROME_ICONS[ui], `pas d'icône pour ${ui}`);
  }
});
