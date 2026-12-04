// Réglages dans une feuille modale : apparence, scan, colonnes du tableau.

import { state, emit, persistUi, currentRange } from '../store.js';
import { h, button, openSheet } from '../ui.js';
import { saveSettings } from '../actions.js';
import { COLUMNS } from './table.js';

let uid = 0;

function row(title, desc, control, id) {
  return h('div', { class: 'set-row' },
    h('div', { class: 'set-text' }, h('label', { class: 'set-title', for: id }, title), desc && h('p', { class: 'set-desc' }, desc)),
    h('div', { class: 'set-control' }, control));
}

export function openSettings() {
  const s = state.settings;
  const id = () => `set-${++uid}`;

  const theme = h('div', { class: 'segmented', role: 'radiogroup', 'aria-label': 'Thème' });
  for (const [value, label] of [['system', 'Système'], ['light', 'Clair'], ['dark', 'Sombre']]) {
    const b = h('button', { type: 'button', class: 'seg-btn', role: 'radio', 'aria-checked': String(s.theme === value) }, label);
    b.addEventListener('click', () => { for (const x of theme.children) x.setAttribute('aria-checked', String(x === b)); saveSettings({ theme: value }); });
    theme.append(b);
  }

  const intId = id();
  const interval = h('input', { type: 'number', class: 'num-input num', id: intId, min: 10, max: 3600, value: String(s.liveInterval) });
  interval.addEventListener('change', () => {
    const v = Math.min(3600, Math.max(10, Math.round(Number(interval.value)) || s.liveInterval));
    interval.value = String(v);
    saveSettings({ liveInterval: v });
  });

  const offId = id();
  const offline = h('input', { type: 'checkbox', role: 'switch', class: 'switch', id: offId, checked: s.showOffline });
  offline.addEventListener('change', () => saveSettings({ showOffline: offline.checked }));

  const cols = h('div', { class: 'col-grid' }, COLUMNS.filter((c) => !c.fixed).map((c) => {
    const cb = h('input', { type: 'checkbox', class: 'cb', checked: !state.hiddenCols.has(c.key) });
    cb.addEventListener('change', () => {
      if (cb.checked) state.hiddenCols.delete(c.key); else state.hiddenCols.add(c.key);
      persistUi(); emit('columns-changed');
    });
    return h('label', null, cb, c.label);
  }));

  return openSheet((close) => h('div', { class: 'sheet-body' },
    h('h2', { class: 'sheet-title' }, 'Réglages'),
    h('div', { class: 'set-group' }, h('h3', { class: 'set-group-title' }, 'Apparence'),
      h('div', { class: 'set-box' }, row('Thème', null, theme))),
    h('div', { class: 'set-group' }, h('h3', { class: 'set-group-title' }, 'Scan'),
      h('div', { class: 'set-box' },
        row('Intervalle du scan en continu', 'Temps entre deux passages quand « En continu » est activé.', h('span', { class: 'num-field' }, interval, h('span', { class: 'num-unit' }, 's')), intId),
        row('Afficher les appareils hors ligne', 'Garde les appareils déjà vus qui ne répondent plus.', offline, offId),
        row('Plage actuelle', s.customRange ? 'Plage personnalisée (modifiable dans la barre d\'outils).' : 'Plage du réseau actif.', h('span', { class: 'num' }, currentRange())))),
    h('div', { class: 'set-group' }, h('h3', { class: 'set-group-title' }, 'Colonnes du tableau'),
      h('div', { class: 'set-box' }, cols)),
    h('p', { class: 'set-desc', style: 'margin:4px 2px 16px' }, 'Les noms, descriptions et rattachements sont stockés dans ~/Library/Application Support/Constellation.'),
    h('div', { class: 'sheet-actions' }, button('Fermer', { variant: 'primary', onClick: () => close() }))),
  { label: 'Réglages', wide: true });
}
