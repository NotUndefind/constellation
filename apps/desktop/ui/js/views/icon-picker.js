// Fenêtre Apparence (couleur + icône Lucide) : générique, pour un appareil, un groupe ou un brouillon.

import { h, fill, button, openSheet, kindGlyph } from '../ui.js';
import { iconSet, icon } from '../icons.js';
import { SUGGESTED } from '../icon-set.js';
import { setIcon, setColor } from '../actions.js';
import { PALETTE, colorFor } from '../appearance.js';
import { state, on } from '../store.js';

const LABELS = new Map(SUGGESTED.map((s) => [s.name, s.label]));

/** Apparence d'un appareil : le choix s'applique tout de suite via setIcon / setColor. */
export function openIconPicker(device) {
  const set = iconSet();
  const live = () => state.devices.get(device.key) || device;
  const target = {
    title: `Apparence de « ${device.name} »`,
    label: 'Apparence de l\'appareil',
    icon: device.customIcon || null,
    color: device.customColor || null,
    defaultIcon: set.iconFor({ kind: device.kind }),
    autoColorLabel: colorFor({ kind: device.kind }).label,
    read: () => ({ icon: live().customIcon || null, color: live().customColor || null }),
    onIcon: (name) => setIcon(device.key, name),
    onColor: (name) => setColor(device.key, name),
    preview: () => kindGlyph(live(), 52),
  };
  return openAppearance(target);
}

/**
 * target = { title, label?, icon, color, defaultIcon, autoColorLabel?, onIcon(name|null), onColor(name|null), preview() → Node }
 * onIcon / onColor renvoient true si le choix est enregistré (la sélection affichée ne bouge qu'alors).
 * read() (optionnel) relit icône et couleur actuelles quand l'état change ailleurs.
 * icon / color : valeurs personnalisées actuelles (null = automatique). La feuille reste ouverte après chaque choix.
 */
export function openAppearance(target) {
  const set = iconSet();
  const cur = { icon: target.icon || null, color: target.color || null };
  const shown = () => cur.icon || target.defaultIcon;
  let off = () => {};

  return openSheet((close) => {
    const search = h('input', { type: 'search', class: 'search-input', placeholder: 'Rechercher (ex. console, imprimante, lamp…)', 'aria-label': 'Rechercher une icône', autofocus: true });
    const grid = h('div', { class: 'icon-grid', role: 'listbox', 'aria-label': 'Icônes' });
    const count = h('span', { class: 'icon-count' });
    const preview = h('span', { class: 'appearance-preview' });
    const swatches = h('div', { class: 'swatches', role: 'radiogroup', 'aria-label': 'Couleur' });

    const refreshPreview = () => preview.replaceChildren(target.preview());
    const syncIcons = () => {
      for (const b of grid.querySelectorAll('.icon-cell')) {
        const on = b.title === shown();
        b.classList.toggle('is-current', on);
        b.setAttribute('aria-selected', String(on));
      }
      autoBtn.hidden = !cur.icon;
      refreshPreview();
    };
    const chooseIcon = async (name) => {
      if (!(await target.onIcon(name))) return;
      cur.icon = name;
      syncIcons();
    };
    const chooseColor = async (name) => {
      if (!(await target.onColor(name))) return;
      cur.color = name;
      renderColors();
    };

    function renderColors() {
      refreshPreview();
      const current = cur.color;
      swatches.replaceChildren(
        h('button', { type: 'button', class: `swatch swatch--auto${current ? '' : ' is-current'}`, role: 'radio', 'aria-checked': String(!current), title: `Automatique (${target.autoColorLabel || 'par défaut'})`, 'aria-label': 'Couleur automatique', onClick: () => chooseColor(null) }, 'A'),
        ...PALETTE.map((c) => h('button', { type: 'button', class: `swatch${current === c.name ? ' is-current' : ''}`, role: 'radio', 'aria-checked': String(current === c.name), title: c.label, 'aria-label': c.label,
          style: `--g-light:${c.light};--g-dark:${c.dark}`, onClick: () => chooseColor(c.name) })));
    }
    renderColors();
    if (target.read) off = on('devices-changed', () => { Object.assign(cur, target.read()); renderColors(); syncIcons(); });

    function render() {
      const q = search.value.trim();
      const names = set.search(q, 300);
      count.textContent = q ? `${names.length}${names.length === 300 ? '+' : ''} résultat${names.length > 1 ? 's' : ''}` : 'Suggestions';
      if (!names.length) { fill(grid, h('p', { class: 'icon-empty' }, `Aucune icône pour « ${q} ». Essaie un mot anglais (ex. « lamp »).`)); return; }
      fill(grid, names.map((name) => h('button', {
        type: 'button', class: `icon-cell${name === shown() ? ' is-current' : ''}`, role: 'option',
        'aria-selected': String(name === shown()), title: name, 'aria-label': LABELS.get(name) || name,
        onClick: () => chooseIcon(name),
      }, h('span', { class: 'icon-cell-glyph', html: set.svg(name, 22, 1.75) }), h('span', { class: 'icon-cell-label' }, LABELS.get(name) || name))));
    }
    let t;
    search.addEventListener('input', () => { clearTimeout(t); t = setTimeout(render, 80); });
    search.addEventListener('keydown', (e) => { if (e.key === 'Enter') grid.querySelector('.icon-cell')?.click(); });
    render();

    const autoBtn = button('Icône automatique', { iconName: 'reset', onClick: () => chooseIcon(null), attrs: { style: 'margin-right:auto' } });
    autoBtn.hidden = !cur.icon;
    return h('div', { class: 'sheet-body' },
      h('div', { class: 'appearance-head' }, preview, h('div', null,
        h('h2', { class: 'sheet-title' }, target.title),
        h('p', { class: 'sheet-lead', style: 'margin:0' }, `Couleur et icône (bibliothèque Lucide, ${set.size} icônes). Échap ou clic à côté pour fermer.`))),
      h('p', { class: 'field-label' }, 'Couleur'), swatches,
      h('p', { class: 'field-label', style: 'margin-top:14px' }, 'Icône'),
      h('label', { class: 'search', style: 'margin-bottom:10px' }, h('span', { class: 'i', html: icon('search') }), search, count),
      grid,
      h('div', { class: 'sheet-actions', style: 'margin-top:14px' },
        autoBtn,
        button('Fermer', { variant: 'primary', onClick: () => close(null) })));
  }, { label: target.label || 'Apparence', wide: true, closeOnBackdrop: true }).finally(() => off());
}
