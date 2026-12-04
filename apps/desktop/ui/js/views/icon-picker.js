// Sélecteur d'icône (bibliothèque Lucide) pour un appareil.

import { h, fill, button, openSheet } from '../ui.js';
import { iconSet, icon } from '../icons.js';
import { SUGGESTED } from '../icon-set.js';
import { setIcon, setColor } from '../actions.js';
import { PALETTE, colorFor } from '../appearance.js';
import { state, on } from '../store.js';
import { kindGlyph } from '../ui.js';

const LABELS = new Map(SUGGESTED.map((s) => [s.name, s.label]));

export function openIconPicker(device) {
  const set = iconSet();
  let current = set.iconFor(device);
  let off = () => {};

  return openSheet((close) => {
    const search = h('input', { type: 'search', class: 'search-input', placeholder: 'Rechercher (ex. console, imprimante, lamp…)', 'aria-label': 'Rechercher une icône', autofocus: true });
    const grid = h('div', { class: 'icon-grid', role: 'listbox', 'aria-label': 'Icônes' });
    const count = h('span', { class: 'icon-count' });

    // Le choix s'applique tout de suite ; la fenêtre reste ouverte (Échap ou clic à côté pour fermer).
    const choose = async (name) => {
      await setIcon(device.key, name);
      current = set.iconFor(live());
      for (const b of grid.querySelectorAll('.icon-cell')) {
        const on = b.title === current;
        b.classList.toggle('is-current', on);
        b.setAttribute('aria-selected', String(on));
      }
      autoBtn.hidden = !live().customIcon;
    };
    const live = () => state.devices.get(device.key) || device;

    // Couleur : appliquée tout de suite, la feuille reste ouverte pour choisir l'icône.
    const preview = h('span', { class: 'appearance-preview' });
    const swatches = h('div', { class: 'swatches', role: 'radiogroup', 'aria-label': 'Couleur' });
    function renderColors() {
      const d = live();
      preview.replaceChildren(kindGlyph(d, 52));
      const current = d.customColor || null;
      swatches.replaceChildren(
        h('button', { type: 'button', class: `swatch swatch--auto${current ? '' : ' is-current'}`, role: 'radio', 'aria-checked': String(!current), title: `Automatique (${colorFor({ kind: d.kind }).label})`, 'aria-label': 'Couleur automatique', onClick: () => setColor(d.key, null) }, 'A'),
        ...PALETTE.map((c) => h('button', { type: 'button', class: `swatch${current === c.name ? ' is-current' : ''}`, role: 'radio', 'aria-checked': String(current === c.name), title: c.label, 'aria-label': c.label,
          style: `--g-light:${c.light};--g-dark:${c.dark}`, onClick: () => setColor(d.key, c.name) })));
    }
    renderColors();
    off = on('devices-changed', (d) => { if (d?.key === device.key) renderColors(); });

    function render() {
      const q = search.value.trim();
      const names = set.search(q, 300);
      count.textContent = q ? `${names.length}${names.length === 300 ? '+' : ''} résultat${names.length > 1 ? 's' : ''}` : 'Suggestions';
      if (!names.length) { fill(grid, h('p', { class: 'icon-empty' }, `Aucune icône pour « ${q} ». Essaie un mot anglais (ex. « lamp »).`)); return; }
      fill(grid, names.map((name) => h('button', {
        type: 'button', class: `icon-cell${name === current ? ' is-current' : ''}`, role: 'option',
        'aria-selected': String(name === current), title: name, 'aria-label': LABELS.get(name) || name,
        onClick: () => choose(name),
      }, h('span', { class: 'icon-cell-glyph', html: set.svg(name, 22, 1.75) }), h('span', { class: 'icon-cell-label' }, LABELS.get(name) || name))));
    }
    let t;
    search.addEventListener('input', () => { clearTimeout(t); t = setTimeout(render, 80); });
    search.addEventListener('keydown', (e) => { if (e.key === 'Enter') grid.querySelector('.icon-cell')?.click(); });
    render();

    const autoBtn = button('Icône automatique', { iconName: 'reset', onClick: () => choose(null), attrs: { style: 'margin-right:auto' } });
    autoBtn.hidden = !device.customIcon;
    const body = h('div', { class: 'sheet-body' },
      h('div', { class: 'appearance-head' }, preview, h('div', null,
        h('h2', { class: 'sheet-title' }, `Apparence de « ${device.name} »`),
        h('p', { class: 'sheet-lead', style: 'margin:0' }, `Couleur et icône (bibliothèque Lucide, ${set.size} icônes). Échap ou clic à côté pour fermer.`))),
      h('p', { class: 'field-label' }, 'Couleur'), swatches,
      h('p', { class: 'field-label', style: 'margin-top:14px' }, 'Icône'),
      h('label', { class: 'search', style: 'margin-bottom:10px' }, h('span', { class: 'i', html: icon('search') }), search, count),
      grid,
      h('div', { class: 'sheet-actions', style: 'margin-top:14px' },
        autoBtn,
        button('Fermer', { variant: 'primary', onClick: () => close(null) })));
    return body;
  }, { label: 'Apparence de l\'appareil', wide: true, closeOnBackdrop: true }).finally(() => off());
}
