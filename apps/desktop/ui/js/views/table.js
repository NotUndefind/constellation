// Vue principale : barre d'outils, tableau des appareils, inspecteur, barre d'état.

import { api } from '../api.js';
import { state, on, emit, currentRange, onlineCount, persistUi } from '../store.js';
import { h, fill, svgIcon, button, spinner, statusDot, kindGlyph, pill, toast } from '../ui.js';
import { icon } from '../icons.js';
import { formatCount, formatLatency, relativeDate, formatDuration } from '../format.js';
import { buildRows } from '../table-model.js';
import { startScan, stopScan, saveSettings } from '../actions.js';
import { mountInspector } from './inspector.js';
import { openSettings } from './settings.js';

/** Colonnes du tableau. `w` = largeur, `fixed` = non masquable. */
export const COLUMNS = [
  { key: 'status', label: '', w: 46, fixed: true, sort: 'online' },
  { key: 'name', label: 'Nom', w: 250, fixed: true, sort: 'name' },
  { key: 'ip', label: 'Adresse IP', w: 190, sort: 'ip' },
  { key: 'mac', label: 'Adresse MAC', w: 156, sort: 'mac' },
  { key: 'vendor', label: 'Fabricant', w: 150, sort: 'vendor' },
  { key: 'kind', label: 'Type', w: 140, sort: 'kind' },
  { key: 'latency', label: 'Ping', w: 70, sort: 'latency', num: true },
  { key: 'services', label: 'Services', w: 200, sort: 'services' },
  { key: 'note', label: 'Description', w: 200, sort: 'note' },
  { key: 'lastSeen', label: 'Vu', w: 110, sort: 'lastSeen' },
];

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
  const inspBtn = h('button', { type: 'button', class: 'icon-btn', title: 'Afficher le détail (⌘D)', 'aria-label': 'Afficher le détail', html: icon('sidebar') });
  const settingsBtn = h('button', { type: 'button', class: 'icon-btn', title: 'Réglages (⌘,)', 'aria-label': 'Réglages', html: icon('settings') });
  const topbar = h('header', { class: 'topbar', 'data-tauri-drag-region': true },
    h('div', { class: 'topbar-brand', 'data-tauri-drag-region': true }, h('span', { class: 'brand-mark', 'aria-hidden': 'true' }), h('span', { class: 'brand-name' }, 'Constellation')),
    field,
    h('label', { class: 'live-toggle', title: 'Rescanne automatiquement' }, liveSwitch, 'En continu'),
    scanBtn,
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
  const wrap = h('div', { class: 'table-wrap', tabIndex: -1 }, table, empty);
  const inspectorEl = h('aside', { class: 'inspector', 'aria-label': 'Détail de l\'appareil' });
  const workspace = h('div', { class: 'workspace' }, wrap, inspectorEl);

  // ---------- Barre d'état ----------
  const statusbar = h('footer', { class: 'statusbar' });

  root.replaceChildren(topbar, strip, alertBox, workspace, statusbar);
  const inspector = mountInspector(inspectorEl);

  // ---------- Rendu ----------
  const visibleCols = () => COLUMNS.filter((c) => c.fixed || !state.hiddenCols.has(c.key));

  function renderHead() {
    fill(thead, h('tr', null, visibleCols().map((c) => {
      const active = state.sort.col === c.sort;
      const th = h('th', {
        class: `col-${c.key}${c.num ? ' num' : ''}${c.sort ? ' is-sortable' : ''}`, style: `width:${c.w}px`, scope: 'col',
        'aria-sort': active ? (state.sort.dir > 0 ? 'ascending' : 'descending') : null,
        title: c.sort ? `Trier par ${c.label || 'statut'}` : null,
      }, c.label, active && h('span', { class: 'sort-arrow' }, state.sort.dir > 0 ? '▲' : '▼'));
      if (c.sort) th.addEventListener('click', () => {
        state.sort = { col: c.sort, dir: active ? -state.sort.dir : 1 };
        persistUi(); renderHead(); renderRows();
      });
      return th;
    })));
  }

  const seen = new Set(state.devices.keys());
  function cell(c, row) {
    const d = row.device;
    switch (c.key) {
      case 'status': {
        const tw = row.childCount
          ? h('button', { type: 'button', class: 'twisty', 'aria-expanded': String(row.expanded), 'aria-label': row.expanded ? 'Replier' : 'Déplier', html: icon('chevron', 12), dataset: { toggle: d.key } })
          : h('span', { class: 'twisty-ph' });
        return h('td', { class: 'c-status' }, h('span', { class: 'cell-status' }, tw, statusDot(d.online)));
      }
      case 'name': return h('td', { class: 'c-name', title: d.note ? `${d.name} — ${d.note}` : d.name },
        h('span', { class: 'cell-name' }, kindGlyph(d.kind, 20), h('span', { class: 'name' }, d.name),
          row.childCount ? pill(`${row.childCount} ${d.hostOf ? 'VM' : 'IP'}`, 'teal') : null,
          d.hypervisor && row.depth === 0 ? pill('VM') : null));
      case 'ip': return h('td', { class: 'col-ip tnum', title: row.childCount ? `Hôte : ${d.ip} · ${row.childCount + 1} adresses de ${row.span}` : d.ip },
        row.childCount ? row.span : (d.ip || '—'));
      case 'mac': return h('td', { class: 'col-mac mono' }, d.mac || '—', d.randomMac ? h('span', { class: 'muted' }, ' ·  privée') : null);
      case 'vendor': return h('td', { class: 'col-vendor' }, d.vendor || h('span', { class: 'muted' }, '—'));
      case 'kind': return h('td', { class: 'col-kind' }, d.hostOf ? `Hôte ${d.hostOf}` : d.hypervisor && d.kind === 'virtualMachine' ? `VM ${d.hypervisor}` : d.kindLabel);
      case 'latency': return h('td', { class: 'col-latency num' }, d.online ? (d.isSelf ? '—' : formatLatency(d.latencyMs) || h('span', { class: 'muted' }, '—')) : '');
      case 'services': return h('td', { class: 'col-services', title: (d.services || []).map((s) => s.label).join(', ') },
        h('span', { class: 'svc-list' }, (d.services || []).map((s) => s.label).join(', ')));
      case 'note': return h('td', { class: 'col-note' }, d.note || '');
      case 'lastSeen': return h('td', { class: 'col-lastSeen muted' }, d.online ? 'maintenant' : relativeDate(d.lastSeen) || '');
      default: return h('td');
    }
  }

  let rowsCache = [];
  function renderRows() {
    const devices = [...state.devices.values()];
    rowsCache = buildRows(devices, {
      filter: state.filter, query: state.query, sort: state.sort, expanded: state.expanded,
      showOffline: state.settings?.showOffline !== false,
    });
    const cols = visibleCols();
    fill(tbody, rowsCache.map((row) => {
      const d = row.device;
      const isNew = !seen.has(d.key);
      seen.add(d.key);
      return h('tr', {
        class: [d.online ? '' : 'is-offline', row.depth ? 'is-child' : '', d.key === state.selected ? 'is-selected' : '', isNew ? 'is-new' : ''].filter(Boolean).join(' '),
        dataset: { key: d.key }, 'aria-selected': String(d.key === state.selected), 'aria-level': row.depth + 1,
      }, cols.map((c) => cell(c, row)));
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
    fill(statusbar,
      h('span', null, h('strong', { class: 'num' }, online), ` en ligne sur ${formatCount(n, 'appareil')}`),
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
  function select(key, { scroll = false } = {}) {
    state.selected = key;
    for (const tr of tbody.rows) {
      const sel = tr.dataset.key === key;
      tr.classList.toggle('is-selected', sel);
      tr.setAttribute('aria-selected', String(sel));
      if (sel && scroll) tr.scrollIntoView({ block: 'nearest' });
    }
    emit('selection-changed');
  }

  function toggle(key, open = !state.expanded.has(key)) {
    if (open) state.expanded.add(key); else state.expanded.delete(key);
    persistUi(); renderRows();
  }

  tbody.addEventListener('click', (e) => {
    const t = e.target.closest('[data-toggle]');
    if (t) { e.stopPropagation(); toggle(t.dataset.toggle); return; }
    const tr = e.target.closest('tr');
    if (tr) { select(tr.dataset.key); wrap.focus({ preventScroll: true }); }
  });
  tbody.addEventListener('dblclick', (e) => {
    const tr = e.target.closest('tr');
    const row = tr && rowsCache.find((r) => r.device.key === tr.dataset.key);
    if (row?.childCount) toggle(row.device.key);
    else if (tr) { state.inspector = true; persistUi(); renderToolbar(); }
  });
  wrap.addEventListener('keydown', (e) => {
    if (!rowsCache.length) return;
    const i = rowsCache.findIndex((r) => r.device.key === state.selected);
    const row = rowsCache[i];
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const next = rowsCache[Math.min(rowsCache.length - 1, Math.max(0, i + (e.key === 'ArrowDown' ? 1 : -1)))];
      if (next) select(next.device.key, { scroll: true });
    } else if (e.key === 'ArrowRight' && row?.childCount) toggle(row.device.key, true);
    else if (e.key === 'ArrowLeft' && row) {
      if (row.childCount && row.expanded) toggle(row.device.key, false);
      else if (row.depth) select(row.device.parentKey, { scroll: true });
    } else if (e.key === 'Enter' && row?.childCount) toggle(row.device.key);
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
  on('select', (key) => {
    const d = state.devices.get(key);
    if (d?.parentKey && !state.expanded.has(d.parentKey)) { state.expanded.add(d.parentKey); persistUi(); renderRows(); }
    select(key, { scroll: true });
  });

  renderHead(); renderToolbar(); renderAlert(); renderRows();

  return {
    focusSearch() { search.focus(); search.select(); },
    toggleInspector() { state.inspector = !state.inspector; persistUi(); renderToolbar(); },
    inspector,
  };
}
