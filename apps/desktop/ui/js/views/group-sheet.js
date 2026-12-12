// ⌘G : regrouper la sélection, sans hôte (groupe libre) ou sous une machine hôte. ⇧⌘G : les sortir de leur groupe.

import { state, emit } from '../store.js';
import { h, button, openSheet, kindGlyph, toast } from '../ui.js';
import { suggestHost, defaultGroupMode } from '../selection.js';
import { ipToInt } from '../table-model.js';
import { groupDevices, ungroupDevices, createGroup, addToGroup } from '../actions.js';
import { openAppearance } from './icon-picker.js';
import { colorFor } from '../appearance.js';
import { iconSet } from '../icons.js';

export function openGroupSheet(keys) {
  const devices = [...state.devices.values()];
  const chosen = keys.map((k) => state.devices.get(k)).filter(Boolean);
  if (!chosen.length) { toast('Sélectionne d\'abord un ou plusieurs appareils (⌘+clic, ⇧+clic).', 'orange'); return; }
  const suggested = suggestHost(keys, devices);
  // Hôtes possibles : la sélection d'abord, puis toutes les autres machines à la racine.
  const others = devices.filter((d) => !d.parentKey && !keys.includes(d.key)).sort((a, b) => ipToInt(a.ip) - ipToInt(b.ip));
  const label = (d) => `${d.name}${d.ip ? ' — ' + d.ip : ''}${d.hostOf ? ' (hôte ' + d.hostOf + ')' : ''}`;
  const plural = (n, mot) => `${n} ${mot}${n > 1 ? 's' : ''}`;

  return openSheet((close) => {
    let mode = defaultGroupMode(keys, devices);

    // --- Avec hôte : formulaire d'origine ---
    const sel = h('select', { class: 'select', id: 'g-host', 'aria-label': 'Machine hôte' },
      h('optgroup', { label: 'Dans la sélection' }, chosen.map((d) => h('option', { value: d.key }, label(d)))),
      others.length ? h('optgroup', { label: 'Autres machines' }, others.map((d) => h('option', { value: d.key }, label(d)))) : null);
    sel.value = suggested || chosen[0].key;
    const list = h('ul', { class: 'group-list' });
    const renderList = () => list.replaceChildren(...chosen.filter((d) => d.key !== sel.value).map((d) =>
      h('li', null, kindGlyph(d, 20), h('span', { class: 'group-name' }, d.name), h('span', { class: 'group-ip num' }, d.ip || '—'))));
    sel.addEventListener('change', renderList);
    renderList();
    const hostPane = h('div', null,
      h('p', { class: 'sheet-lead' }, 'Range des machines hébergées (VM, conteneurs, LXC) ou des adresses secondaires sous la machine physique qui les fait tourner.'),
      h('div', { class: 'field' }, h('label', { class: 'field-label', for: 'g-host' }, 'Machine hôte'), h('span', { class: 'select-wrap', style: 'width:100%' }, sel)),
      h('p', { class: 'field-label' }, 'Seront rangés dessous'), list);

    // --- Sans hôte : groupe libre ---
    const groups = [...state.groups.values()].sort((a, b) => a.name.localeCompare(b.name, 'fr'));
    const target = h('select', { class: 'select', id: 'g-target', 'aria-label': 'Ajouter à' },
      h('option', { value: '' }, '— Nouveau groupe —'), groups.map((g) => h('option', { value: g.id }, g.name)));
    const nameInput = h('input', { class: 'field-input', id: 'g-name', type: 'text', placeholder: 'Nom du groupe', 'aria-label': 'Nom du groupe', autocomplete: 'off', spellcheck: false });
    const nameField = h('div', { class: 'field' }, h('label', { class: 'field-label', for: 'g-name' }, 'Nom du groupe'), nameInput);
    const freeList = h('ul', { class: 'group-list' }, chosen.map((d) =>
      h('li', { style: d.parentKey ? 'opacity:.55' : null }, kindGlyph(d, 20), h('span', { class: 'group-name' }, d.name),
        d.parentKey ? h('span', { class: 'group-ip' }, 'suit son hôte') : h('span', { class: 'group-ip num' }, d.ip || '—'))));
    // Apparence du futur groupe : un brouillon local, appliqué à la création (aucun appel au moteur avant).
    const draft = { icon: null, color: null };
    const draftGlyph = (size) => {
      const c = colorFor({ customColor: draft.color });
      return h('span', { class: 'kind-glyph', style: `--s:${size}px;--g-light:${c.light};--g-dark:${c.dark}`, 'aria-hidden': 'true',
        html: iconSet().svg(draft.icon || 'boxes', Math.round(size * 0.6), 1.75) });
    };
    const appearanceBtn = button('Icône et couleur…', { iconName: 'edit', size: 'sm', onClick: () => openAppearance({
      title: 'Apparence du groupe', label: 'Apparence du groupe', icon: draft.icon, color: draft.color, defaultIcon: 'boxes', autoColorLabel: colorFor({}).label,
      onIcon: (name) => { draft.icon = name || null; syncDraft(); return true; },
      onColor: (name) => { draft.color = name || null; syncDraft(); return true; },
      preview: () => draftGlyph(52),
    }) });
    const draftPreview = h('span', { class: 'appearance-preview' });
    const syncDraft = () => draftPreview.replaceChildren(draftGlyph(20));
    syncDraft();
    const appearanceRow = h('div', { class: 'field' }, h('label', { class: 'field-label' }, 'Apparence'),
      h('div', { class: 'appearance-row' }, draftPreview, appearanceBtn));
    const syncTarget = () => { nameField.hidden = appearanceRow.hidden = target.value !== ''; if (!nameField.hidden) nameInput.focus(); };
    target.addEventListener('change', syncTarget);
    const freePane = h('div', null,
      h('p', { class: 'sheet-lead' }, 'Réunit des appareils dans un groupe nommé, sans machine hôte.'),
      h('div', { class: 'field' }, h('label', { class: 'field-label', for: 'g-target' }, 'Ajouter à'), h('span', { class: 'select-wrap', style: 'width:100%' }, target)),
      nameField, appearanceRow, h('p', { class: 'field-label' }, 'Seront regroupés'), freeList);

    // --- Bascule Sans hôte / Avec hôte ---
    const seg = h('div', { class: 'segmented', role: 'radiogroup', 'aria-label': 'Type de groupe', style: 'margin-bottom:14px' });
    const show = () => {
      hostPane.hidden = mode !== 'host'; freePane.hidden = mode !== 'free';
      [...seg.children].forEach((b) => b.setAttribute('aria-checked', String(b.dataset.mode === mode)));
      if (mode === 'free') syncTarget();
    };
    for (const [value, text] of [['free', 'Sans hôte'], ['host', 'Avec hôte']]) {
      const b = h('button', { type: 'button', class: 'seg-btn', role: 'radio', 'data-mode': value, 'aria-checked': 'false' }, text);
      b.addEventListener('click', () => { mode = value; show(); });
      seg.append(b);
    }
    show();

    const submitHost = async () => {
      const host = sel.value;
      const members = keys.filter((k) => k !== host);
      if (!members.length) { toast('Choisis un hôte différent des appareils à ranger.', 'orange'); return; }
      if (await groupDevices(host, members)) {
        emit('expand', host);
        toast(`${members.length} appareil${members.length > 1 ? 's' : ''} rangé${members.length > 1 ? 's' : ''} sous ${state.devices.get(host)?.name}`, 'green');
        close(true);
      }
    };
    const submitFree = async () => {
      const creating = target.value === '';
      const name = nameInput.value.trim();
      if (creating && !name) { toast('Donne un nom au groupe.', 'orange'); nameInput.focus(); return; }
      const change = creating ? await createGroup(name, draft.icon, draft.color, keys) : await addToGroup(target.value, keys);
      if (!change) return;
      // Le groupe créé : celui que portent désormais les appareils renvoyés par le moteur.
      const id = creating ? change.devices.find((d) => keys.includes(d.key) && d.groupId)?.groupId : target.value;
      const nom = state.groups.get(id)?.name ?? name;
      const n = keys.length - (change.ignored?.length ?? 0);
      if (id) emit('expand', 'group:' + id);
      if (n > 0) toast(`${plural(n, 'appareil')} ajouté${n > 1 ? 's' : ''} à « ${nom} »`, 'green');
      close(true);
    };
    return h('form', { class: 'sheet-body', onSubmit: (e) => { e.preventDefault(); (mode === 'host' ? submitHost : submitFree)(); } },
      h('h2', { class: 'sheet-title' }, 'Grouper'), seg, freePane, hostPane,
      h('div', { class: 'sheet-actions' }, button('Annuler', { onClick: () => close(null) }), h('button', { type: 'submit', class: 'btn btn--primary', autofocus: true }, 'Grouper')));
  }, { label: 'Grouper' });
}

export async function ungroupSelection(keys) {
  const grouped = keys.filter((k) => state.devices.get(k)?.parentKey || state.devices.get(k)?.groupId);
  if (!grouped.length) { toast('Aucun appareil sélectionné n\'est dans un groupe.', 'orange'); return; }
  const n = await ungroupDevices(grouped);
  if (n) toast(`${n} appareil${n > 1 ? 's' : ''} sorti${n > 1 ? 's' : ''} de son groupe`, 'green');
}
