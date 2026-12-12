// Vue principale : barre d'outils, tableau des appareils, inspecteur, barre d'état.

import { api } from '../api.js';
import { state, on, emit, currentRange, onlineCount, persistUi } from '../store.js';
import { h, fill, svgIcon, button, spinner, statusDot, kindGlyph, pill, toast, openSheet } from '../ui.js';
import { icon, iconSet } from '../icons.js';
import { formatCount, formatLatency, relativeDate, formatDuration } from '../format.js';
import { buildRows } from '../table-model.js';
import { startScan, stopScan, saveSettings, clearDevices, groupDevices, ungroupDevices, addToGroup } from '../actions.js';
import { mountInspector } from './inspector.js';
import { COLUMNS, columnWidth, resizeColumn, resetColumn, clampInspector, INSPECTOR } from '../columns.js';
import { openIconPicker } from './icon-picker.js';
import { openSettings } from './settings.js';
import { latencyTone, colorFor } from '../appearance.js';
import { nextSelection, dragKeys, planDrop } from '../selection.js';
import { openGroupSheet, ungroupSelection } from './group-sheet.js';

export { COLUMNS };

export function mountTable(root) {
  // ---------- Barre d'outils ----------
  const input = h('input', { class: 'range-input num', type: 'text', spellcheck: false, autocomplete: 'off', 'aria-label': 'Plage d\'adresses IP à scanner' });
  const resetBtn = h('button', { type: 'button', class: 'range-reset', title: 'Revenir à la plage du réseau' }, 'Défaut');
  const field = h('label', { class: 'range-field', title: 'Exemples : 192.168.1.0/24 · 192.168.1.10-50 · 10.0.0.1-10.0.0.40' },
    h('span', { class: 'range-label' }, 'Plage'), input, resetBtn);
  const liveSwitch = h('input', { type: 'checkbox', role: 'switch', class: 'switch', 'aria-label': 'Scan en continu' });
  const scanBtn = h('button', { type: 'button', class: 'btn btn--primary' });
  const search = h('input', { type: 'search', class: 'search-input', placeholder: 'Rechercher', 'aria-label': 'Rechercher un appareil' });
  const seg = h('div', { class: 'segmented', role: 'radiogroup', 'aria-label': 'Filtrer' });
  for (const [value, label] of [['all', 'Tous'], ['online', 'En ligne'], ['offline', 'Hors ligne']]) {
    const b = h('button', { type: 'button', class: 'seg-btn', role: 'radio', 'aria-checked': String(state.filter === value) }, label);
    b.addEventListener('click', () => { state.filter = value; for (const x of seg.children) x.setAttribute('aria-checked', String(x === b)); renderRows(); });
    seg.append(b);
  }
  const clearBtn = h('button', { type: 'button', class: 'btn btn--secondary btn--clear', title: 'Vider le tableau' }, svgIcon('trash'), h('span', null, 'Vider'));
  const inspBtn = h('button', { type: 'button', class: 'icon-btn', title: 'Afficher le détail (⌘D)', 'aria-label': 'Afficher le détail', html: icon('sidebar') });
  const settingsBtn = h('button', { type: 'button', class: 'icon-btn', title: 'Réglages (⌘,)', 'aria-label': 'Réglages', html: icon('settings') });
  const topbar = h('header', { class: 'topbar', 'data-tauri-drag-region': true },
    h('div', { class: 'topbar-brand', 'data-tauri-drag-region': true }, h('span', { class: 'brand-mark', 'aria-hidden': 'true' }), h('span', { class: 'brand-name' }, 'Constellation')),
    field,
    h('label', { class: 'live-toggle', title: 'Rescanne automatiquement' }, liveSwitch, 'En continu'),
    h('div', { class: 'scan-actions' }, scanBtn, clearBtn),
    h('div', { class: 'topbar-spacer', 'data-tauri-drag-region': true }),
    h('label', { class: 'search' }, svgIcon('search'), search),
    seg, h('span', { class: 'topbar-sep' }), inspBtn, settingsBtn);

  // ---------- Progression, alerte ----------
  const strip = h('div', { class: 'progress-strip', 'aria-hidden': 'true' }, h('span'));
  const alertBox = h('div', { class: 'alert-slot' });

  // ---------- Tableau ----------
  const thead = h('thead');
  const tbody = h('tbody');
  const table = h('table', { class: 'dtable', role: 'grid', 'aria-label': 'Appareils du réseau' }, thead, tbody);
  const empty = h('div');
  const ungroupZone = h('div', { class: 'ungroup-zone', hidden: true }, h('span', { class: 'i', html: icon('chevron', 14) }), 'Déposer ici pour sortir du groupe');
  const wrap = h('div', { class: 'table-wrap', tabIndex: -1 }, ungroupZone, table, empty);
  const inspectorEl = h('aside', { class: 'inspector', 'aria-label': 'Détail de l\'appareil' });
  const inspGrip = h('div', { class: 'insp-resizer', role: 'separator', 'aria-orientation': 'vertical', 'aria-label': 'Largeur du détail', title: 'Glisser pour redimensionner · double-clic pour réinitialiser' });
  const workspace = h('div', { class: 'workspace' }, wrap, inspGrip, inspectorEl);
  const applyInspectorWidth = () => workspace.style.setProperty('--insp-w', `${clampInspector(state.inspectorWidth)}px`);
  inspGrip.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    inspGrip.setPointerCapture(e.pointerId);
    const x0 = e.clientX, w0 = clampInspector(state.inspectorWidth);
    document.body.classList.add('is-resizing');
    const move = (ev) => { state.inspectorWidth = clampInspector(w0 - (ev.clientX - x0)); applyInspectorWidth(); };
    inspGrip.addEventListener('pointermove', move);
    inspGrip.addEventListener('pointerup', () => { inspGrip.removeEventListener('pointermove', move); document.body.classList.remove('is-resizing'); persistUi(); }, { once: true });
  });
  inspGrip.addEventListener('dblclick', () => { state.inspectorWidth = INSPECTOR.default; applyInspectorWidth(); persistUi(); });
  applyInspectorWidth();

  // ---------- Barre d'état ----------
  const statusbar = h('footer', { class: 'statusbar' });

  root.replaceChildren(topbar, strip, alertBox, workspace, statusbar);
  const inspector = mountInspector(inspectorEl);

  // ---------- Rendu ----------
  const visibleCols = () => COLUMNS.filter((c) => c.fixed || c.required || !state.hiddenCols.has(c.key));

  function applyTableWidth() {
    const total = visibleCols().reduce((sum, c) => sum + columnWidth(state.colWidths, c), 0);
    table.style.width = `max(100%, ${total}px)`;
  }

  function renderHead() {
    applyTableWidth();
    fill(thead, h('tr', null, visibleCols().map((c) => {
      const active = state.sort.col === c.sort;
      const th = h('th', {
        class: `col-${c.key}${c.num ? ' num' : ''}${c.sort ? ' is-sortable' : ''}`, style: `width:${columnWidth(state.colWidths, c)}px`, scope: 'col',
        dataset: { col: c.key },
        'aria-sort': active ? (state.sort.dir > 0 ? 'ascending' : 'descending') : null,
        title: c.sort ? `Trier par ${c.label || 'statut'}` : null,
      }, c.label, active && h('span', { class: 'sort-arrow' }, state.sort.dir > 0 ? '▲' : '▼'));
      if (c.sort) th.addEventListener('click', (e) => {
        if (e.target.closest('.col-resizer')) return;
        state.sort = { col: c.sort, dir: active ? -state.sort.dir : 1 };
        persistUi(); renderHead(); renderRows();
      });
      if (!c.fixed) th.append(resizer(c, th));
      return th;
    }), h('th', { class: 'col-filler', 'aria-hidden': 'true' })));
  }

  /** Poignée de redimensionnement : glisser pour changer la largeur, double-clic pour la remettre. */
  function resizer(c, th) {
    const grip = h('span', { class: 'col-resizer', role: 'separator', 'aria-orientation': 'vertical', 'aria-label': `Largeur de la colonne ${c.label}`, title: 'Glisser pour redimensionner · double-clic pour réinitialiser' });
    grip.addEventListener('pointerdown', (e) => {
      e.preventDefault(); e.stopPropagation();
      grip.setPointerCapture(e.pointerId);
      const x0 = e.clientX, w0 = th.getBoundingClientRect().width;
      document.body.classList.add('is-resizing');
      const move = (ev) => {
        state.colWidths = resizeColumn(state.colWidths, c.key, w0 + ev.clientX - x0);
        th.style.width = `${columnWidth(state.colWidths, c)}px`;
        applyTableWidth();
      };
      const up = () => {
        grip.removeEventListener('pointermove', move);
        document.body.classList.remove('is-resizing');
        persistUi();
      };
      grip.addEventListener('pointermove', move);
      grip.addEventListener('pointerup', up, { once: true });
      grip.addEventListener('pointercancel', up, { once: true });
    });
    grip.addEventListener('click', (e) => e.stopPropagation());
    grip.addEventListener('dblclick', (e) => {
      e.stopPropagation();
      state.colWidths = resetColumn(state.colWidths, c.key);
      persistUi(); renderHead();
    });
    return grip;
  }

  const seen = new Set(state.devices.keys());
  const density = () => state.density === 'compact' ? 'compact' : 'comfortable';
  const glyphSize = () => (density() === 'compact' ? 18 : 26);
  /** Petite ligne sous le nom : nom réseau ou modèle, si différent du nom affiché. */
  const subtitle = (d) => {
    const alt = d.model || d.mdnsName?.replace(/\.local\.?$/, '') || d.dnsName || d.netbiosName;
    return alt && alt !== d.name ? alt : null;
  };
  const groupLabel = (row) => {
    const n = row.childCount;
    const prefix = `${row.device.key}@`;
    const onlyIps = [...state.devices.values()].filter((x) => x.parentKey === row.device.key).every((x) => x.key.startsWith(prefix));
    return onlyIps ? `${n} IP` : `${n} machine${n > 1 ? 's' : ''}`;
  };
  /** Identifiant d'une ligne : `group:<id>` pour un en-tête de groupe libre, sinon la clé de l'appareil. */
  const rowId = (row) => (row.group ? `group:${row.group.id}` : row.device.key);
  /** Ligne du <tr> (data-key ou data-group) → même identifiant que rowId. */
  const trId = (tr) => (tr.dataset.group ? `group:${tr.dataset.group}` : tr.dataset.key);
  const isTrSelected = (tr) => (tr.dataset.group ? state.selectedGroup === tr.dataset.group : state.selection.keys.has(tr.dataset.key));
  const groupGlyph = (g, size) => {
    const c = colorFor({ customColor: g.color });
    return h('span', { class: 'kind-glyph', style: `--s:${size}px;--g-light:${c.light};--g-dark:${c.dark}`, 'aria-hidden': 'true',
      html: iconSet().svg(g.icon || 'boxes', Math.round(size * 0.6), 1.75) });
  };
  /** Cellule d'un en-tête de groupe libre : seules l'état, le nom et l'étendue d'IP sont remplis. */
  function groupCell(c, row) {
    const g = row.group;
    switch (c.key) {
      case 'status': return h('td', { class: 'c-status' }, h('span', { class: 'cell-status' },
        h('button', { type: 'button', class: 'twisty', 'aria-expanded': String(row.expanded), 'aria-label': row.expanded ? 'Replier' : 'Déplier', html: icon('chevron', 12), dataset: { toggle: `group:${g.id}` } })));
      case 'name': {
        const n = row.onlineChildren, m = row.childCount;
        const tone = n === m ? 'green' : n > 0 ? 'orange' : 'neutral';
        return h('td', { class: 'c-name', title: g.name }, h('span', { class: 'cell-name' },
          groupGlyph(g, glyphSize()), h('span', { class: 'name-stack' }, h('span', { class: 'name' }, g.name)),
          pill(`${n}/${m} en ligne`, tone)));
      }
      case 'ip': return h('td', { class: 'col-ip tnum', title: row.span }, row.span || '—');
      default: return h('td', { class: `col-${c.key}` });
    }
  }
  const kindText = (d) => d.hostOf ? `Hôte ${d.hostOf}` : d.hypervisor && d.kind === 'virtualMachine' ? `Hébergée · ${d.hypervisor}` : d.kindLabel;
  function cell(c, row) {
    if (row.group) return groupCell(c, row);
    const d = row.device;
    switch (c.key) {
      case 'status': {
        const tw = row.childCount
          ? h('button', { type: 'button', class: 'twisty', 'aria-expanded': String(row.expanded), 'aria-label': row.expanded ? 'Replier' : 'Déplier', html: icon('chevron', 12), dataset: { toggle: d.key } })
          : h('span', { class: 'twisty-ph' });
        return h('td', { class: 'c-status' }, h('span', { class: 'cell-status' }, tw, statusDot(d.online)));
      }
      case 'name': return h('td', { class: 'c-name', title: d.note ? `${d.name} — ${d.note}` : d.name },
        h('span', { class: 'cell-name' },
          row.depth ? h('span', { class: `tree${row.last ? ' is-last' : ''}`, 'aria-hidden': 'true' }) : null,
          kindGlyph(d, glyphSize()), h('span', { class: 'name-stack' }, h('span', { class: 'name' }, d.name),
            density() === 'comfortable' && subtitle(d) ? h('span', { class: 'name-sub' }, subtitle(d)) : null),
          row.childCount ? pill(groupLabel(row), 'teal') : null,
          d.hypervisor && row.depth === 0 ? pill('hébergée') : null));
      case 'ip': return h('td', { class: 'col-ip tnum', title: row.childCount ? `Hôte : ${d.ip} · ${row.childCount + 1} adresses de ${row.span}` : d.ip },
        row.childCount ? row.span : (d.ip || '—'));
      case 'mac': return h('td', { class: 'col-mac mono' }, d.mac || '—', d.randomMac ? h('span', { class: 'muted' }, ' ·  privée') : null);
      case 'vendor': return h('td', { class: 'col-vendor' }, d.vendor || h('span', { class: 'muted' }, '—'));
      case 'kind': return h('td', { class: 'col-kind' }, kindText(d));
      case 'latency': {
        const tone = d.online && !d.isSelf ? latencyTone(d.latencyMs) : null;
        return h('td', { class: 'col-latency num' }, d.online
          ? (d.isSelf ? h('span', { class: 'muted' }, '—') : tone ? h('span', { class: `lat lat--${tone}` }, formatLatency(d.latencyMs)) : h('span', { class: 'muted', title: 'Répond sans ping' }, '—'))
          : '');
      }
      case 'services': {
        const svc = d.services || [];
        return h('td', { class: 'col-services', title: svc.map((s) => s.label).join(', ') },
          h('span', { class: 'chips-inline' }, svc.slice(0, 2).map((s) => h('span', { class: 'chip-mini' }, s.label)),
            svc.length > 2 ? h('span', { class: 'chip-mini chip-more' }, `+${svc.length - 2}`) : null));
      }
      case 'note': return h('td', { class: 'col-note' }, d.note || '');
      case 'web': {
        if (!d.webUrl) return h('td', { class: 'col-web' });
        const site = (d.websites || []).find((w) => (w.link || w.url) === d.webUrl);
        const text = site?.title && !/^(error|40\d|50\d)/i.test(site.title) ? site.title : d.webUrl.replace(/^https?:\/\//, '');
        return h('td', { class: 'col-web', title: `${text} — ${d.webUrl}${d.websites?.length > 1 ? ` (+${d.websites.length - 1} autre${d.websites.length > 2 ? 's' : ''})` : ''}` },
          h('a', { class: 'web-link', href: d.webUrl, dataset: { open: d.webUrl } }, h('span', { class: 'i', html: icon('open', 12) }), text));
      }
      case 'lastSeen': return h('td', { class: 'col-lastSeen muted' }, d.online ? 'maintenant' : relativeDate(d.lastSeen) || '');
      default: return h('td');
    }
  }

  let rowsCache = [];
  function renderRows() {
    const devices = [...state.devices.values()];
    rowsCache = buildRows(devices, {
      filter: state.filter, query: state.query, sort: state.sort, expanded: state.expanded,
      showOffline: state.settings?.showOffline !== false, groups: [...state.groups.values()],
    });
    const cols = visibleCols();
    table.className = `dtable dtable--${density()}`;
    fill(tbody, rowsCache.map((row) => {
      if (row.group) {
        const g = row.group;
        const gsel = state.selectedGroup === g.id;
        return h('tr', {
          class: ['is-group-head', 'is-free-group', gsel ? 'is-selected' : ''].filter(Boolean).join(' '),
          dataset: { group: g.id }, 'aria-selected': String(gsel), 'aria-level': 1, 'aria-expanded': String(row.expanded),
        }, cols.map((c) => cell(c, row)), h('td', { class: 'col-filler' }));
      }
      const d = row.device;
      const isNew = !seen.has(d.key);
      seen.add(d.key);
      const selected = state.selection.keys.has(d.key);
      return h('tr', {
        class: [d.online ? '' : 'is-offline', row.depth ? 'is-child' : '', row.depth > 1 ? 'is-depth-2' : '', row.last ? 'is-last-child' : '',
          row.childCount && row.expanded ? 'is-group-head' : '', selected ? 'is-selected' : '', isNew ? 'is-new' : ''].filter(Boolean).join(' '),
        dataset: { key: d.key }, 'aria-selected': String(selected), 'aria-level': row.depth + 1, draggable: 'true',
      }, cols.map((c) => cell(c, row)), h('td', { class: 'col-filler' }));
    }));

    if (!state.devices.size) {
      const scanning = state.scan.running;
      fill(empty, h('div', { class: `welcome${scanning ? ' is-scanning' : ''}` },
        h('div', { class: 'brand-mark', 'aria-hidden': 'true' }),
        h('p', { class: 'welcome-title' }, scanning ? 'Recherche des appareils…' : 'Ton réseau, appareil par appareil'),
        h('p', { class: 'welcome-sub' }, scanning ? 'Les appareils apparaissent dès qu\'ils répondent.' : 'Lance un scan pour voir qui est connecté.'),
        !scanning && button('Scanner le réseau', { variant: 'primary', iconName: 'scan', onClick: () => startScan() })));
    } else if (!rowsCache.length) {
      fill(empty, h('div', { class: 'empty empty--inline' }, h('p', { class: 'empty-title' }, 'Aucun résultat'),
        h('p', { class: 'empty-sub' }, state.query ? `Rien ne correspond à « ${state.query} ».` : 'Aucun appareil dans ce filtre.')));
    } else {
      empty.replaceChildren();
    }
    renderStatus();
  }

  function renderToolbar() {
    if (document.activeElement !== input) input.value = currentRange();
    resetBtn.hidden = !state.settings?.customRange;
    const running = state.scan.running;
    fill(scanBtn, svgIcon(running ? 'stop' : 'scan'), h('span', null, running ? 'Arrêter' : 'Scanner'));
    scanBtn.className = `btn ${running ? 'btn--secondary' : 'btn--primary'}`;
    scanBtn.title = running ? 'Arrêter le scan (⌘R)' : 'Scanner la plage (⌘R)';
    liveSwitch.checked = !!state.scan.live;
    const s = state.scan;
    strip.classList.toggle('is-indeterminate', s.running && !s.progress);
    strip.firstChild.style.width = s.running ? `${Math.max(4, Math.round((s.progress || 0) * 100))}%` : '0';
    workspace.classList.toggle('has-inspector', state.inspector);
    inspBtn.setAttribute('aria-pressed', String(state.inspector));
  }

  function renderStatus() {
    const n = state.devices.size, online = onlineCount();
    const net = state.network;
    const iface = net?.interfaces?.find((i) => i.name === net.defaultInterface);
    const s = state.scan;
    const nsel = state.selection.keys.size;
    fill(statusbar,
      h('span', null, h('strong', { class: 'num' }, online), ` en ligne sur ${formatCount(n, 'appareil')}`),
      nsel > 1 ? h('span', { class: 'sel-info' }, h('strong', null, `${nsel} sélectionnés`), ' · ',
        h('button', { type: 'button', class: 'linkish', onClick: () => openGroupSheet([...state.selection.keys]) }, 'Grouper (⌘G)'), ' · ',
        h('button', { type: 'button', class: 'linkish', onClick: () => ungroupSelection([...state.selection.keys]) }, 'Dégrouper (⇧⌘G)')) : null,
      s.running ? h('span', null, spinner('Scan en cours'), ' ', s.phase || 'Scan…') : s.lastDuration != null ? h('span', null, `Dernier scan : ${formatDuration(s.lastDuration)}`) : null,
      h('span', { class: 'spacer' }),
      iface ? h('span', { class: 'num' }, `${iface.name} · ${iface.ip}/${iface.prefix}`) : null,
      net?.gateway ? h('span', { class: 'num' }, `box ${net.gateway}`) : null,
      h('span', { class: 'num' }, currentRange()));
  }

  function renderAlert() {
    if (!state.localNetworkDenied) { alertBox.replaceChildren(); return; }
    fill(alertBox, h('div', { class: 'card-fda', role: 'alert' },
      h('div', { class: 'card-fda-icon' }, svgIcon('lock')),
      h('div', { class: 'card-fda-body' },
        h('p', { class: 'card-fda-title' }, 'Accès au réseau local refusé'),
        h('p', null, 'macOS empêche Constellation de contacter les appareils. Les résultats sont incomplets.'),
        h('p', { class: 'card-fda-steps' }, 'Réglages Système › Confidentialité et sécurité › Réseau local › activer Constellation'),
        h('div', { class: 'card-fda-actions' },
          button('Ouvrir les réglages', { variant: 'primary', size: 'sm', onClick: () => api.openLocalNetworkSettings() }),
          button('Rescanner', { size: 'sm', onClick: () => startScan() })))));
  }

  // ---------- Sélection ----------
  function select(key, { scroll = false, mods = {} } = {}) {
    // L'ordre des clés (⇧+clic) ne contient que des appareils : les en-têtes de groupe n'en font pas partie.
    state.selection = nextSelection(state.selection, key, mods, rowsCache.filter((r) => r.device).map((r) => r.device.key));
    state.selected = state.selection.keys.has(key) ? key : [...state.selection.keys].pop() ?? null;
    state.selectedGroup = null;
    markSelection(scroll);
    renderStatus();
    emit('selection-changed');
  }

  /** Sélectionne un groupe libre (clic sur son en-tête) : plus aucun appareil sélectionné. */
  function selectGroup(id, { scroll = false } = {}) {
    state.selection = { keys: new Set(), anchor: null };
    state.selected = null;
    state.selectedGroup = id;
    markSelection(scroll);
    renderStatus();
    emit('selection-changed');
  }

  function markSelection(scroll) {
    for (const tr of tbody.rows) {
      const sel = isTrSelected(tr);
      tr.classList.toggle('is-selected', sel);
      tr.setAttribute('aria-selected', String(sel));
      if (sel && scroll) tr.scrollIntoView({ block: 'nearest' });
    }
  }

  function toggle(key, open = !state.expanded.has(key)) {
    if (open) state.expanded.add(key); else state.expanded.delete(key);
    persistUi(); renderRows();
  }

  tbody.addEventListener('click', (e) => {
    const link = e.target.closest('[data-open]');
    if (link) { e.preventDefault(); e.stopPropagation(); api.openUrl(link.dataset.open).catch((err) => toast(String(err), 'red')); return; }
    const t = e.target.closest('[data-toggle]');
    if (t) { e.stopPropagation(); toggle(t.dataset.toggle); return; }
    const tr = e.target.closest('tr');
    if (tr?.dataset.group) { selectGroup(tr.dataset.group); wrap.focus({ preventScroll: true }); return; }
    if (tr) { select(tr.dataset.key, { mods: { meta: e.metaKey || e.ctrlKey, shift: e.shiftKey } }); wrap.focus({ preventScroll: true }); }
  });
  tbody.addEventListener('dblclick', (e) => {
    const tr = e.target.closest('tr');
    if (tr && !tr.dataset.group && e.target.closest('.kind-glyph')) { const d = state.devices.get(tr.dataset.key); if (d) openIconPicker(d); return; }
    const row = tr && rowsCache.find((r) => rowId(r) === trId(tr));
    if (row?.childCount) toggle(rowId(row));
    else if (tr) { state.inspector = true; persistUi(); renderToolbar(); }
  });
  wrap.addEventListener('keydown', (e) => {
    if (!rowsCache.length) return;
    const curId = state.selectedGroup ? `group:${state.selectedGroup}` : state.selected;
    const i = rowsCache.findIndex((r) => rowId(r) === curId);
    const row = rowsCache[i];
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const next = rowsCache[Math.min(rowsCache.length - 1, Math.max(0, i + (e.key === 'ArrowDown' ? 1 : -1)))];
      if (next?.group) selectGroup(next.group.id, { scroll: true });
      else if (next) select(next.device.key, { scroll: true, mods: { shift: e.shiftKey } });
    } else if (e.key === 'ArrowRight' && row?.childCount) toggle(rowId(row), true);
    else if (e.key === 'ArrowLeft' && row) {
      if (row.childCount && row.expanded) toggle(rowId(row), false);
      else if (row.device?.parentKey) select(row.device.parentKey, { scroll: true });
      else if (row.device?.groupId && state.groups.has(row.device.groupId)) selectGroup(row.device.groupId, { scroll: true });
    } else if (e.key === 'Enter' && row?.childCount) toggle(rowId(row));
    else if (e.key === 'a' && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      state.selectedGroup = null;
      state.selection = { keys: new Set(rowsCache.filter((r) => r.device).map((r) => r.device.key)), anchor: state.selected };
      renderRows(); emit('selection-changed');
    } else if (e.key === 'Escape' && state.selection.keys.size > 1) {
      select(state.selected);
    }
  });

  // ---------- Glisser-déposer pour grouper ----------
  let dragging = [];
  const devicesList = () => [...state.devices.values()];
  const clearDropMarks = () => tbody.querySelectorAll('.is-drop-target').forEach((tr) => tr.classList.remove('is-drop-target'));
  /** Cible de dépôt pour planDrop : { group } sur un en-tête de groupe libre, sinon la clé de l'appareil. */
  const dropTarget = (tr) => (tr.dataset.group ? { group: tr.dataset.group } : tr.dataset.key);
  tbody.addEventListener('dragstart', (e) => {
    const tr = e.target.closest('tr');
    if (!tr || tr.dataset.group) return;
    dragging = dragKeys(tr.dataset.key, state.selection.keys);
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/plain', dragging.join(','));
    const n = dragging.length;
    const ghost = h('div', { class: 'drag-ghost' }, n > 1 ? `${n} appareils` : state.devices.get(dragging[0])?.name || '');
    document.body.append(ghost);
    e.dataTransfer.setDragImage(ghost, 12, 12);
    setTimeout(() => ghost.remove(), 0);
    for (const k of dragging) tbody.querySelector(`tr[data-key="${CSS.escape(k)}"]`)?.classList.add('is-dragging');
    ungroupZone.hidden = !planDrop(dragging, null, devicesList());
  });
  tbody.addEventListener('dragover', (e) => {
    const tr = e.target.closest('tr');
    if (!tr || !dragging.length) return;
    const plan = planDrop(dragging, dropTarget(tr), devicesList());
    clearDropMarks();
    if (!plan) { e.dataTransfer.dropEffect = 'none'; return; }
    e.preventDefault();
    e.dataTransfer.dropEffect = 'move';
    const sel = plan.action === 'add-group' ? `tr[data-group="${CSS.escape(plan.id)}"]` : `tr[data-key="${CSS.escape(plan.host)}"]`;
    tbody.querySelector(sel)?.classList.add('is-drop-target');
  });
  tbody.addEventListener('drop', async (e) => {
    const tr = e.target.closest('tr');
    const plan = tr && planDrop(dragging, dropTarget(tr), devicesList());
    endDrag();
    if (plan?.action === 'add-group') {
      e.preventDefault();
      if (await addToGroup(plan.id, plan.keys)) {
        emit('expand', `group:${plan.id}`);
        const n = plan.keys.length;
        toast(`${n} appareil${n > 1 ? 's' : ''} ajouté${n > 1 ? 's' : ''} à « ${state.groups.get(plan.id)?.name ?? 'groupe'} »`, 'green');
      }
      return;
    }
    if (plan?.action !== 'group') return;
    e.preventDefault();
    if (await groupDevices(plan.host, plan.keys)) {
      emit('expand', plan.host);
      toast(`${plan.keys.length} appareil${plan.keys.length > 1 ? 's' : ''} rangé${plan.keys.length > 1 ? 's' : ''} sous ${state.devices.get(plan.host)?.name}`, 'green');
    }
  });
  ungroupZone.addEventListener('dragover', (e) => { if (planDrop(dragging, null, devicesList())) { e.preventDefault(); ungroupZone.classList.add('is-over'); } });
  ungroupZone.addEventListener('dragleave', () => ungroupZone.classList.remove('is-over'));
  ungroupZone.addEventListener('drop', async (e) => {
    e.preventDefault();
    const plan = planDrop(dragging, null, devicesList());
    endDrag();
    if (plan) {
      const n = await ungroupDevices(plan.keys);
      if (n) toast(`${n} appareil${n > 1 ? 's' : ''} sorti${n > 1 ? 's' : ''} de son groupe`, 'green');
    }
  });
  function endDrag() {
    dragging = [];
    clearDropMarks();
    tbody.querySelectorAll('.is-dragging').forEach((tr) => tr.classList.remove('is-dragging'));
    ungroupZone.hidden = true;
    ungroupZone.classList.remove('is-over');
  }
  tbody.addEventListener('dragend', endDrag);

  // ---------- Vider le tableau ----------
  clearBtn.addEventListener('click', () => {
    const custom = [...state.devices.values()].filter((d) => d.customName || d.note || d.customIcon || d.customColor || d.manualParent || d.detached).length;
    openSheet((close) => h('div', { class: 'sheet-body' },
      h('h2', { class: 'sheet-title' }, 'Vider le tableau ?'),
      h('p', { class: 'sheet-lead' }, `${formatCount(state.devices.size, 'appareil')} dans la liste. Les appareils encore présents réapparaîtront au prochain scan.`),
      h('div', { class: 'sheet-actions sheet-actions--stack' },
        button(custom ? `Vider, mais garder les ${custom} personnalisés` : 'Vider', { variant: 'primary', attrs: { autofocus: true, title: 'Garde les appareils renommés, décrits, avec icône, couleur ou groupe choisis' }, onClick: () => { close(); clearDevices(true); } }),
        custom ? button('Tout effacer (noms, icônes, groupes compris)', { variant: 'danger', onClick: () => { close(); clearDevices(false); } }) : null,
        button('Annuler', { onClick: () => close() }))), { label: 'Vider le tableau', closeOnBackdrop: true });
  });

  // ---------- Événements ----------
  scanBtn.addEventListener('click', () => (state.scan.running ? stopScan() : startScan()));
  liveSwitch.addEventListener('change', () => (liveSwitch.checked ? startScan({ live: true }) : stopScan()));
  inspBtn.addEventListener('click', () => { state.inspector = !state.inspector; persistUi(); renderToolbar(); });
  settingsBtn.addEventListener('click', () => openSettings());
  search.addEventListener('input', () => { state.query = search.value; renderRows(); });

  async function applyRange() {
    const text = input.value.trim();
    field.classList.remove('is-invalid');
    field.title = '';
    if (!text || text === state.network?.defaultRange) {
      if (state.settings.customRange) await saveSettings({ customRange: null });
      renderToolbar(); return true;
    }
    try {
      const r = await api.checkRange(text);
      const custom = r.range === state.network?.defaultRange ? null : r.range;
      if (custom !== (state.settings.customRange || null)) await saveSettings({ customRange: custom });
      input.value = r.range;
      renderToolbar(); renderStatus();
      toast(`Plage : ${r.range} (${formatCount(r.hosts, 'adresse')})`);
      return true;
    } catch (err) {
      field.classList.add('is-invalid');
      field.title = String(err);
      toast(String(err), 'red');
      return false;
    }
  }
  input.addEventListener('keydown', async (e) => {
    if (e.key === 'Enter') { e.preventDefault(); if (await applyRange()) { input.blur(); startScan(); } }
    if (e.key === 'Escape') { input.value = currentRange(); field.classList.remove('is-invalid'); input.blur(); }
  });
  input.addEventListener('blur', () => { if (input.value.trim() !== currentRange()) applyRange(); });
  resetBtn.addEventListener('click', async (e) => {
    e.preventDefault();
    await saveSettings({ customRange: null });
    renderToolbar(); renderStatus();
    toast('Plage du réseau rétablie');
  });

  // Les mises à jour arrivent en rafale pendant un scan : un seul rendu par image.
  let queued = false;
  const schedule = () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => { queued = false; renderRows(); });
  };

  on('devices-changed', schedule);
  on('scan-changed', () => { renderToolbar(); renderStatus(); if (!state.devices.size) renderRows(); });
  on('network-changed', () => { renderToolbar(); renderStatus(); });
  on('settings-changed', () => { renderToolbar(); renderRows(); });
  on('columns-changed', () => { renderHead(); renderRows(); });
  on('local-network', renderAlert);
  on('expand', (key) => { if (key && !state.expanded.has(key)) { state.expanded.add(key); persistUi(); renderRows(); } });
  on('density-changed', () => { renderRows(); });
  on('select', (key) => {
    const d = state.devices.get(key);
    // Déplie les ancêtres : hôte, puis groupe libre de l'appareil ou de son hôte.
    const gid = d?.groupId || state.devices.get(d?.parentKey)?.groupId;
    const need = [d?.parentKey, gid && `group:${gid}`].filter((k) => k && !state.expanded.has(k));
    if (need.length) { need.forEach((k) => state.expanded.add(k)); persistUi(); renderRows(); }
    select(key, { scroll: true });
  });

  renderHead(); renderToolbar(); renderAlert(); renderRows();

  return {
    focusSearch() { search.focus(); search.select(); },
    toggleInspector() { state.inspector = !state.inspector; persistUi(); renderToolbar(); },
    inspector,
  };
}
