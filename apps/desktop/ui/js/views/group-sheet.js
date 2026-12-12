// ⌘G : ranger les appareils sélectionnés sous une machine hôte. ⇧⌘G : les sortir de leur groupe.

import { state, emit } from '../store.js';
import { h, button, openSheet, kindGlyph, toast } from '../ui.js';
import { suggestHost } from '../selection.js';
import { ipToInt } from '../table-model.js';
import { groupDevices, ungroupDevices } from '../actions.js';

export function openGroupSheet(keys) {
  const devices = [...state.devices.values()];
  const chosen = keys.map((k) => state.devices.get(k)).filter(Boolean);
  if (!chosen.length) { toast('Sélectionne d\'abord un ou plusieurs appareils (⌘+clic, ⇧+clic).', 'orange'); return; }
  const suggested = suggestHost(keys, devices);
  // Hôtes possibles : la sélection d'abord, puis toutes les autres machines à la racine.
  const others = devices.filter((d) => !d.parentKey && !keys.includes(d.key)).sort((a, b) => ipToInt(a.ip) - ipToInt(b.ip));
  const label = (d) => `${d.name}${d.ip ? ' — ' + d.ip : ''}${d.hostOf ? ' (hôte ' + d.hostOf + ')' : ''}`;

  return openSheet((close) => {
    const sel = h('select', { class: 'select', id: 'g-host', 'aria-label': 'Machine hôte' },
      h('optgroup', { label: 'Dans la sélection' }, chosen.map((d) => h('option', { value: d.key }, label(d)))),
      others.length ? h('optgroup', { label: 'Autres machines' }, others.map((d) => h('option', { value: d.key }, label(d)))) : null);
    sel.value = suggested || chosen[0].key;
    const list = h('ul', { class: 'group-list' });
    const renderList = () => list.replaceChildren(...chosen.filter((d) => d.key !== sel.value).map((d) =>
      h('li', null, kindGlyph(d, 20), h('span', { class: 'group-name' }, d.name), h('span', { class: 'group-ip num' }, d.ip || '—'))));
    sel.addEventListener('change', renderList);
    renderList();
    const submit = async () => {
      const host = sel.value;
      const members = keys.filter((k) => k !== host);
      if (!members.length) { toast('Choisis un hôte différent des appareils à ranger.', 'orange'); return; }
      if (await groupDevices(host, members)) {
        emit('expand', host);
        toast(`${members.length} appareil${members.length > 1 ? 's' : ''} rangé${members.length > 1 ? 's' : ''} sous ${state.devices.get(host)?.name}`, 'green');
        close(true);
      }
    };
    return h('form', { class: 'sheet-body', onSubmit: (e) => { e.preventDefault(); submit(); } },
      h('h2', { class: 'sheet-title' }, 'Grouper sous une machine'),
      h('p', { class: 'sheet-lead' }, 'Range des machines hébergées (VM, conteneurs, LXC) ou des adresses secondaires sous la machine physique qui les fait tourner.'),
      h('div', { class: 'field' }, h('label', { class: 'field-label', for: 'g-host' }, 'Machine hôte'), h('span', { class: 'select-wrap', style: 'width:100%' }, sel)),
      h('p', { class: 'field-label' }, 'Seront rangés dessous'), list,
      h('div', { class: 'sheet-actions' }, button('Annuler', { onClick: () => close(null) }), h('button', { type: 'submit', class: 'btn btn--primary', autofocus: true }, 'Grouper')));
  }, { label: 'Grouper sous une machine' });
}

export async function ungroupSelection(keys) {
  const grouped = keys.filter((k) => state.devices.get(k)?.parentKey || state.devices.get(k)?.groupId);
  if (!grouped.length) { toast('Aucun appareil sélectionné n\'est dans un groupe.', 'orange'); return; }
  const n = await ungroupDevices(grouped);
  if (n) toast(`${n} appareil${n > 1 ? 's' : ''} sorti${n > 1 ? 's' : ''} de son groupe`, 'green');
}
