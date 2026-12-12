// Inspecteur : détail de l'appareil sélectionné, machines hébergées, rattachement, nom et description.

import { api } from '../api.js';
import { state, on, emit } from '../store.js';
import { h, fill, svgIcon, button, pill, kindGlyph, copyText, openSheet, statusDot, toast, spinner as spinnerEl } from '../ui.js';
import { formatLatency, relativeDate, fullDate } from '../format.js';
import { childrenOf, ipSpan } from '../table-model.js';
import { updateDevice, forgetDevice, setParent, inspectDevice, updateGroup, deleteGroup } from '../actions.js';
import { openIconPicker, openAppearance } from './icon-picker.js';
import { iconSet } from '../icons.js';
import { colorFor } from '../appearance.js';

function infoRow(key, value, { copy, mono, extra } = {}) {
  const empty = value == null || value === '';
  return h('li', { class: 'info-row' },
    h('span', { class: 'info-key' }, key),
    h('span', { class: `info-val${empty ? ' is-empty' : ''}` }, h('span', { class: mono ? 'mono' : null }, empty ? '—' : value), extra),
    copy && !empty
      ? h('button', { type: 'button', class: 'icon-btn info-act', title: `Copier`, 'aria-label': `Copier ${key.toLowerCase()}`, onClick: () => copyText(String(value), `${key} copiée`) }, svgIcon('copy', 13))
      : h('span'));
}

function group(title, body, count) {
  return h('section', { class: 'grp' },
    h('div', { class: 'grp-head grp-head--static' }, h('h2', { class: 'grp-title' }, title), count != null && h('span', { class: 'grp-count' }, count)),
    body);
}

function autoName(d) {
  return d.mdnsName?.replace(/\.local\.?$/, '') || d.netbiosName || d.mdnsInstance || d.dnsName || d.vendor || d.ip || 'Appareil';
}

/** Feuille de modification du nom et de la description. */
export function editDevice(d) {
  return openSheet((close) => {
    const name = h('input', { class: 'field-input', id: 'f-name', value: d.customName || '', placeholder: d.name, autofocus: true });
    const note = h('textarea', { class: 'field-area', id: 'f-note', placeholder: 'Ex. TV du salon, NAS de sauvegarde…' }, d.note || '');
    const save = async () => {
      try { await updateDevice(d.key, name.value, note.value); close(true); }
      catch (err) { toast(`Enregistrement impossible : ${err}`, 'red'); }
    };
    note.addEventListener('keydown', (e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) save(); });
    return h('form', { class: 'sheet-body', onSubmit: (e) => { e.preventDefault(); save(); } },
      h('h2', { class: 'sheet-title' }, 'Renommer l\'appareil'),
      h('p', { class: 'sheet-lead' }, 'Le nom et la description sont gardés sur ce Mac, liés à l\'adresse MAC.'),
      h('div', { class: 'field' }, h('label', { class: 'field-label', for: 'f-name' }, 'Nom'), name,
        h('span', { class: 'field-help' }, `Laisse vide pour garder « ${autoName(d)} ».`)),
      h('div', { class: 'field' }, h('label', { class: 'field-label', for: 'f-note' }, 'Description'), note),
      h('div', { class: 'sheet-actions' }, button('Annuler', { onClick: () => close(null) }), h('button', { type: 'submit', class: 'btn btn--primary' }, 'Enregistrer')));
  }, { label: 'Renommer l\'appareil' });
}

/** Menu « Rattachement » : automatique, aucun, ou un hôte au choix. */
function parentPicker(d, all) {
  const current = d.detached ? 'none' : d.manualParent ? `host:${d.manualParent}` : 'auto';
  const hosts = all
    .filter((x) => x.key !== d.key && !x.parentKey && x.parentKey !== d.key)
    .sort((a, b) => (b.hostOf ? 1 : 0) - (a.hostOf ? 1 : 0) || a.name.localeCompare(b.name, 'fr'));
  const autoLabel = d.parentKey && !d.manualParent && !d.detached
    ? `Automatique (${all.find((x) => x.key === d.parentKey)?.name || '?'})` : 'Automatique';
  const sel = h('select', { class: 'select', 'aria-label': 'Machine hôte' },
    h('option', { value: 'auto' }, autoLabel),
    h('option', { value: 'none' }, 'Aucun (jamais regrouper)'),
    h('optgroup', { label: 'Rattacher à…' }, hosts.map((x) => h('option', { value: `host:${x.key}` }, `${x.name}${x.ip ? ' — ' + x.ip : ''}${x.hostOf ? ' (hôte ' + x.hostOf + ')' : ''}`))));
  sel.value = current;
  sel.addEventListener('change', async () => {
    const v = sel.value;
    if (v.startsWith('host:')) await setParent(d.key, 'host', v.slice(5));
    else await setParent(d.key, v);
    // L'appareil a pu passer sous un hôte replié : on le garde visible et sélectionné.
    emit('select', d.key);
  });
  return h('span', { class: 'select-wrap' }, sel);
}

const GROUP_ICON = 'boxes';

/** Pastille de l'icône d'un groupe libre (icône et couleur personnalisées, sinon boîtes grises). */
function groupGlyph(g, size) {
  const c = colorFor({ customColor: g.color });
  return h('span', { class: 'kind-glyph', style: `--s:${size}px;--g-light:${c.light};--g-dark:${c.dark}`, 'aria-hidden': 'true',
    html: iconSet().svg(g.icon || GROUP_ICON, Math.round(size * 0.6), 1.75) });
}

/** Fenêtre Apparence d'un groupe : chaque choix est enregistré tout de suite ("" = retour au défaut). */
function openGroupAppearance(g) {
  const live = () => state.groups.get(g.id) || g;
  return openAppearance({
    title: `Apparence de « ${g.name} »`,
    label: 'Apparence du groupe',
    icon: g.icon || null,
    color: g.color || null,
    defaultIcon: GROUP_ICON,
    autoColorLabel: colorFor({}).label,
    read: () => ({ icon: live().icon || null, color: live().color || null }),
    onIcon: async (name) => !!(await updateGroup(g.id, { icon: name || '' })),
    onColor: async (name) => !!(await updateGroup(g.id, { color: name || '' })),
    preview: () => groupGlyph(live(), 52),
  });
}

export function mountInspector(el) {
  /** Panneau d'un groupe libre : nom éditable, apparence, membres, suppression. */
  function renderGroup(g) {
    const members = [...state.devices.values()].filter((d) => d.groupId === g.id && !d.parentKey).sort((a, b) => a.name.localeCompare(b.name, 'fr'));
    const online = members.filter((d) => d.online).length;
    const tone = members.length && online === members.length ? 'green' : online > 0 ? 'orange' : 'neutral';

    const nameInput = h('input', { class: 'field-input insp-name-input', type: 'text', value: g.name, 'aria-label': 'Nom du groupe', autocomplete: 'off', spellcheck: false });
    const commit = async () => {
      const name = nameInput.value.trim();
      // Rien à enregistrer : on rattrape les rafraîchissements ignorés pendant la saisie.
      if (!name || name === g.name) { nameInput.value = g.name; render(); return; }
      if (!(await updateGroup(g.id, { name }))) { nameInput.value = g.name; render(); return; }
      nameInput.value = state.groups.get(g.id)?.name ?? g.name;
    };
    nameInput.addEventListener('blur', commit);
    nameInput.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') { e.preventDefault(); nameInput.blur(); }
      if (e.key === 'Escape') { e.preventDefault(); nameInput.value = g.name; nameInput.blur(); }
    });

    const head = h('header', { class: 'insp-head' },
      h('button', { type: 'button', class: 'glyph-btn', title: 'Changer l\'icône et la couleur', 'aria-label': 'Changer l\'icône et la couleur', onClick: () => openGroupAppearance(g) }, groupGlyph(g, 44)),
      h('div', { style: 'min-width:0' }, nameInput,
        h('div', { class: 'insp-sub' }, h('span', null, 'Groupe sans hôte'), pill(`${online}/${members.length} en ligne`, tone))),
      h('div', { class: 'insp-actions' },
        h('button', { type: 'button', class: 'icon-btn', title: 'Fermer (⌘D)', 'aria-label': 'Fermer le détail', onClick: () => emit('toggle-inspector') }, svgIcon('close'))));

    const list = group('Appareils du groupe', members.length
      ? h('div', null, members.map((k) => h('div', { class: 'child-row', role: 'button', tabIndex: 0, title: 'Voir le détail', onClick: () => emit('select', k.key), onKeydown: (e) => { if (e.key === 'Enter') emit('select', k.key); } },
        statusDot(k.online), h('span', { class: 'child-name' }, k.name), h('span', { class: 'child-ip num' }, k.ip || '—'))))
      : h('div', { class: 'site-row muted' }, 'Aucun appareil.'), members.length);

    const foot = h('footer', { class: 'insp-foot' },
      button('Apparence…', { iconName: 'edit', size: 'sm', onClick: () => openGroupAppearance(g) }),
      button('Supprimer le groupe', { iconName: 'trash', size: 'sm', attrs: { class: 'btn btn--secondary btn--sm is-end' }, onClick: async () => {
        // Aucun appareil n'est supprimé : pas de confirmation.
        const n = members.length;
        if (await deleteGroup(g.id)) toast(`Groupe supprimé, ${n} appareil${n > 1 ? 's' : ''} remis à la racine`, 'green');
      } }));

    fill(el, head, h('div', { class: 'insp-body' }, list), foot);
  }

  function render() {
    const g = state.selectedGroup && state.groups.get(state.selectedGroup);
    if (g) { renderGroup(g); return; }
    const key = state.selected;
    const d = key && state.devices.get(key);
    if (!d) {
      fill(el, h('div', { class: 'insp-empty' }, h('div', { class: 'brand-mark', 'aria-hidden': 'true' }),
        h('p', null, 'Sélectionne un appareil pour voir son détail.'),
        h('p', null, '↑ ↓ pour naviguer, → ← pour déplier un hôte.')));
      return;
    }
    const all = [...state.devices.values()];
    const kids = childrenOf(all, d.key);
    const parent = d.parentKey && state.devices.get(d.parentKey);

    const head = h('header', { class: 'insp-head' },
      h('button', { type: 'button', class: 'glyph-btn', title: 'Changer l\'icône et la couleur', 'aria-label': 'Changer l\'icône et la couleur', onClick: () => openIconPicker(d) }, kindGlyph(d, 44)),
      h('div', { style: 'min-width:0' },
        h('h1', { class: 'insp-name' }, d.name),
        h('div', { class: 'insp-sub' },
          h('span', null, d.hostOf ? `Hôte ${d.hostOf}` : d.hypervisor && d.kind === 'virtualMachine' ? `Hébergée · ${d.hypervisor}` : d.kindLabel),
          d.vendor && h('span', null, d.vendor), d.model && h('span', null, d.model))),
      h('div', { class: 'insp-actions' },
        h('button', { type: 'button', class: 'icon-btn', title: 'Renommer (⌘E)', 'aria-label': 'Renommer', onClick: () => editDevice(d) }, svgIcon('edit')),
        h('button', { type: 'button', class: 'icon-btn', title: 'Fermer (⌘D)', 'aria-label': 'Fermer le détail', onClick: () => emit('toggle-inspector') }, svgIcon('close'))));

    const stateLine = h('div', { class: 'insp-state' },
      d.online ? pill('En ligne', 'green') : pill('Hors ligne'),
      h('span', { class: 'num' }, d.online ? (d.isSelf ? 'ce Mac' : d.latencyMs != null ? `ping ${formatLatency(d.latencyMs)}` : 'répond sans ping') : d.lastSeen ? `vu ${relativeDate(d.lastSeen)}` : ''),
      d.isGateway && pill('Box / passerelle', 'teal'));

    const hosted = kids.length ? group(d.hostOf ? `Machines sur cet hôte` : 'Autres adresses IP', h('div', null,
      h('div', { class: 'child-row', style: 'cursor:default;background:none' }, h('span'), h('span', { class: 'child-ip num' }, ipSpan([d.ip, ...kids.map((k) => k.ip)])), h('span', { class: 'child-ip' }, `${kids.filter((k) => k.online).length}/${kids.length} en ligne`)),
      kids.map((k) => h('div', { class: 'child-row', role: 'button', tabIndex: 0, title: 'Voir le détail', onClick: () => emit('select', k.key), onKeydown: (e) => { if (e.key === 'Enter') emit('select', k.key); } },
        statusDot(k.online), h('span', { class: 'child-name' }, k.name), h('span', { class: 'child-ip num' }, k.ip || '—')))), kids.length) : null;

    const network = group('Réseau', h('ul', { class: 'info' },
      infoRow('Adresse IP', d.ip, { copy: true, mono: true }),
      infoRow('Adresse MAC', d.mac, { copy: true, mono: true, extra: d.randomMac && pill('privée', 'orange') }),
      infoRow('Fabricant', d.vendor || (d.randomMac ? 'Inconnu (MAC privée)' : null)),
      d.hypervisor && infoRow('Hébergement', `${d.hypervisor} (VM, LXC ou conteneur)`),
      h('li', { class: 'info-row' }, h('span', { class: 'info-key' }, 'Hébergé sur'),
        h('span', { class: 'info-val' }, parent ? h('button', { type: 'button', class: 'host-link', onClick: () => emit('select', parent.key) }, `${parent.name} — ${parent.ip}`) : h('span', { class: 'muted' }, kids.length ? 'c\'est un hôte' : '—')),
        h('span')),
      !kids.length && h('li', { class: 'info-row' }, h('span', { class: 'info-key' }, 'Rattachement'), h('span', { class: 'info-val' }, parentPicker(d, all)), h('span'))));

    const names = group('Noms sur le réseau', h('ul', { class: 'info' },
      infoRow('Bonjour', d.mdnsName?.replace(/\.$/, ''), { copy: true }),
      d.mdnsInstance && infoRow('Nom annoncé', d.mdnsInstance),
      infoRow('Windows', d.netbiosName && (d.netbiosGroup ? `${d.netbiosName} · ${d.netbiosGroup}` : d.netbiosName)),
      infoRow('DNS', d.dnsName, { copy: true }),
      infoRow('Modèle', d.model)));

    const services = d.services?.length ? group('Services', h('div', null, d.services.map((s) => h('div', { class: 'svc-row' },
      h('span', { class: 'row-text' }, h('span', null, s.label), h('span', { class: 'svc-type' }, s.kind)),
      s.port ? h('span', { class: 'svc-port num' }, `port ${s.port}`) : h('span')))), d.services.length) : null;

    const busy = state.inspecting.has(d.key);
    const refresh = d.online ? h('button', { type: 'button', class: 'icon-btn grp-act', title: 'Relire les sites web', 'aria-label': 'Relire les sites web', disabled: busy, onClick: () => inspectDevice(d.key, { force: true }) }, svgIcon('refresh', 13)) : null;
    const open = (url) => api.openUrl(url).catch((err) => toast(String(err), 'red'));
    const linkEl = (url, label, cls = '') => h('a', { class: `site-url web-link ${cls}`, href: url, title: `Ouvrir ${url}`, onClick: (e) => { e.preventDefault(); open(url); } }, label);
    const ws = d.websites || [];
    // Rôle calculé par le moteur ; anciens enregistrements sans rôle : le site de webUrl est le principal.
    const main = ws.find((w) => w.role === 'primary') || ws.find((w) => (w.link || w.url) === d.webUrl) || ws[0];
    const others = ws.filter((w) => w !== main && (w.role ? w.role === 'other' : true));
    const siteRows = [];
    if (main) {
      const link = main.link || main.url;
      siteRows.push(h('div', { class: 'site-row site-row--main' },
        h('span', { class: 'row-text', style: 'min-width:0' },
          h('span', { class: 'site-title' }, main.title || `Service web (port ${main.port})`),
          h('span', { class: 'site-links' }, linkEl(link, link), link !== main.url ? linkEl(main.url, 'par IP', 'site-ip') : null),
          main.server ? h('span', { class: 'site-meta' }, main.server) : null),
        h('button', { type: 'button', class: 'btn btn--primary btn--sm', title: `Ouvrir ${link}`, onClick: () => open(link) }, svgIcon('open', 13), h('span', null, 'Ouvrir'))));
      if (others.length) {
        siteRows.push(h('details', { class: 'site-more' },
          h('summary', null, `Autres ports (${others.length})`),
          others.map((w) => h('div', { class: 'site-row' },
            h('span', { class: 'row-text', style: 'min-width:0' },
              h('span', { class: 'site-title' }, w.title || `Port ${w.port}`),
              h('span', { class: 'site-links' }, linkEl(w.link || w.url, w.link || w.url))),
            h('button', { type: 'button', class: 'icon-btn', title: `Ouvrir ${w.link || w.url}`, 'aria-label': `Ouvrir ${w.link || w.url}`, onClick: () => open(w.link || w.url) }, svgIcon('open', 14))))));
      }
    }
    const sites = (d.online || siteRows.length) ? h('section', { class: 'grp' },
      h('div', { class: 'grp-head grp-head--static' }, h('h2', { class: 'grp-title' }, 'Sites web'),
        h('span', { style: 'margin-left:auto' }), refresh),
      busy ? h('div', { class: 'site-row muted' }, h('span', { class: 'site-pending' }, spinnerEl(), 'Recherche des sites web…'))
        : siteRows.length ? h('div', null, siteRows)
        : h('div', { class: 'site-row muted' }, state.inspected.has(d.key) ? 'Aucun site web sur les ports courants.' : 'Pas encore inspecté.')) : null;

    const history = group('Historique', h('ul', { class: 'info' },
      infoRow('Première fois', fullDate(d.firstSeen)),
      infoRow('Dernière fois', d.online ? 'maintenant' : fullDate(d.lastSeen))));

    const foot = h('footer', { class: 'insp-foot' },
      d.webUrl && button('Ouvrir', { iconName: 'open', size: 'sm', attrs: { title: d.webUrl }, onClick: () => api.openUrl(d.webUrl).catch((e) => toast(String(e), 'red')) }),
      d.ip && button('Copier l\'IP', { iconName: 'copy', size: 'sm', onClick: () => copyText(d.ip, 'Adresse IP copiée') }),
      !d.online && button('Oublier', { iconName: 'trash', size: 'sm', attrs: { class: 'btn btn--secondary btn--sm is-end' }, onClick: async () => {
        const ok = await openSheet((close) => h('div', { class: 'sheet-body' },
          h('h2', { class: 'sheet-title' }, `Oublier « ${d.name} » ?`),
          h('p', { class: 'sheet-lead' }, 'Son nom personnalisé et sa description seront effacés. Il réapparaîtra au prochain scan s\'il revient.'),
          h('div', { class: 'sheet-actions' }, button('Annuler', { onClick: () => close(false) }), button('Oublier', { variant: 'danger', onClick: () => close(true) }))));
        if (ok) await forgetDevice(d.key);
      } }));

    fill(el, head, h('div', { class: 'insp-body' },
      stateLine, d.note && h('p', { class: 'insp-note' }, d.note),
      hosted, network, sites, names, services, history), foot);
  }

  on('selection-changed', () => {
    render();
    // Détails lus à la demande, seulement pour un appareil seul sélectionné.
    if (state.selection.keys.size <= 1 && state.selected) inspectDevice(state.selected);
  });
  on('inspect-changed', (key) => { if (key === state.selected) render(); });
  on('devices-changed', (d) => {
    // Panneau groupe : se rafraîchit à tout changement, sauf pendant la saisie du nom.
    if (state.selectedGroup) { if (!document.activeElement?.classList.contains('insp-name-input')) render(); return; }
    if (!d || d.key === state.selected || d.parentKey === state.selected || state.devices.get(state.selected)?.parentKey === d.key) render();
  });
  document.addEventListener('keydown', (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'e' && !document.querySelector('dialog[open]')) {
      const d = state.devices.get(state.selected);
      if (d) { e.preventDefault(); editDevice(d); }
    }
  });
  render();
  return { render };
}
