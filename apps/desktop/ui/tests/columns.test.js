// Tests des colonnes redimensionnables du tableau et de la largeur de l'inspecteur.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { COLUMNS, columnWidth, resizeColumn, resetColumn, parseWidths, clampInspector, INSPECTOR } from '../js/columns.js';

const col = (k) => COLUMNS.find((c) => c.key === k);

test('largeur par défaut sans réglage', () => {
  assert.equal(columnWidth({}, col('name')), col('name').w);
});

test('redimensionner une colonne', () => {
  const w = resizeColumn({}, 'name', 340);
  assert.equal(columnWidth(w, col('name')), 340);
  assert.equal(columnWidth(w, col('ip')), col('ip').w, 'les autres ne bougent pas');
});

test('largeur bornée (min propre à la colonne, max 900)', () => {
  assert.equal(columnWidth(resizeColumn({}, 'name', 10), col('name')), col('name').min);
  assert.equal(columnWidth(resizeColumn({}, 'ip', 10), col('ip')), col('ip').min);
  assert.equal(columnWidth(resizeColumn({}, 'note', 5000), col('note')), 900);
  assert.ok(col('name').min >= 120);
});

test('une colonne fixe (statut) ne se redimensionne pas', () => {
  assert.deepEqual(resizeColumn({}, 'status', 300), {});
});

test('colonne inconnue ignorée, objet d’origine intact', () => {
  const before = { name: 300 };
  const after = resizeColumn(before, 'nope', 200);
  assert.deepEqual(after, { name: 300 });
  assert.notEqual(after, before);
});

test('réinitialiser une colonne', () => {
  const w = resetColumn({ name: 300, ip: 220 }, 'name');
  assert.deepEqual(w, { ip: 220 });
});

test('lecture des réglages sauvegardés : on ignore le bruit', () => {
  assert.deepEqual(parseWidths({ name: 300, ip: 'abc', nope: 200, mac: -4, vendor: 180.6 }), { name: 300, mac: col('mac').min, vendor: 181 });
  assert.deepEqual(parseWidths(null), {});
  assert.deepEqual(parseWidths('x'), {});
});

test('inspecteur borné', () => {
  assert.equal(clampInspector(100), INSPECTOR.min);
  assert.equal(clampInspector(5000), INSPECTOR.max);
  assert.equal(clampInspector(420), 420);
  assert.equal(clampInspector(NaN), INSPECTOR.default);
});
