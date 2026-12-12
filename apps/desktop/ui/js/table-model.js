// Modèle du tableau des appareils : tri, filtres, recherche, regroupement hôte → VMs.
// Pur (aucun accès au DOM) : testé par ui/tests/table-model.test.js.

export function ipToInt(ip) {
  if (!ip) return Number.MAX_SAFE_INTEGER;
  return ip.split('.').reduce((acc, x) => acc * 256 + Number(x), 0);
}

/** ['192.168.1.181', '192.168.1.150'] → "192.168.1.150 – .181" */
export function ipSpan(ips) {
  const list = ips.filter(Boolean).sort((a, b) => ipToInt(a) - ipToInt(b));
  if (!list.length) return '';
  const first = list[0], last = list[list.length - 1];
  if (first === last) return first;
  const a = first.split('.'), b = last.split('.');
  const sameNet = a.slice(0, 3).join('.') === b.slice(0, 3).join('.');
  return `${first} – ${sameNet ? '.' + b[3] : last}`;
}

const collator = new Intl.Collator('fr', { numeric: true, sensitivity: 'base' });

/** Valeur de tri d'une colonne ; null = toujours en fin de liste. */
function sortValue(d, col) {
  switch (col) {
    case 'ip': return d.ip ? ipToInt(d.ip) : null;
    case 'latency': return d.online && d.latencyMs != null ? d.latencyMs : null;
    case 'lastSeen': return d.lastSeen || null;
    case 'online': return d.online ? 1 : 0;
    case 'services': return d.services?.length || null;
    case 'mac': return d.mac || null;
    case 'vendor': return d.vendor || null;
    case 'kind': return d.kindLabel || null;
    case 'note': return d.note || null;
    case 'web': return d.websites?.length ? (d.websites.find((w) => w.title)?.title || d.webUrl) : null;
    default: return d.name || null;
  }
}

export function compare(a, b, col = 'ip', dir = 1) {
  const x = sortValue(a, col), y = sortValue(b, col);
  if (x == null && y == null) return 0;
  if (x == null) return 1;
  if (y == null) return -1;
  const c = typeof x === 'number' && typeof y === 'number' ? x - y : collator.compare(String(x), String(y));
  return c * dir;
}

export function matches(d, query, groupName) {
  const q = (query || '').trim().toLowerCase();
  if (!q) return true;
  const hay = [groupName, d.name, d.ip, d.mac, d.vendor, d.kindLabel, d.model, d.note, d.dnsName, d.mdnsName, d.mdnsInstance,
    d.netbiosName, d.hypervisor, d.hostOf, d.webUrl, ...(d.services || []).map((s) => s.label), ...(d.websites || []).map((w) => w.title)]
    .filter(Boolean).join(' ').toLowerCase();
  return q.split(/\s+/).every((w) => hay.includes(w));
}

/**
 * Lignes à afficher.
 * options : filter ('all' | 'online' | 'offline'), query, sort { col, dir }, expanded (Set de clés),
 *           showOffline (true par défaut), onlineFirst (true par défaut), groups (groupes libres, [] par défaut).
 * Chaque ligne : { device, depth, childCount, onlineChildren, span, expanded, forcedOpen }.
 * En-tête de groupe libre : { group, device: null, depth: 0, ... } ; clé de dépliage `group:<id>`.
 */
export function buildRows(devices, options = {}) {
  const { filter = 'all', query = '', sort = { col: 'ip', dir: 1 }, expanded = new Set(), showOffline = true, onlineFirst = true, groups = [] } = options;
  const groupById = new Map(groups.map((g) => [g.id, g]));
  const byKey = new Map(devices.map((d) => [d.key, d]));
  const children = new Map();
  const roots = [];
  const members = new Map(); // id de groupe → membres directs
  for (const d of devices) {
    if (d.parentKey && byKey.has(d.parentKey) && d.parentKey !== d.key) {
      if (!children.has(d.parentKey)) children.set(d.parentKey, []);
      children.get(d.parentKey).push(d);
    } else if (d.groupId && groupById.has(d.groupId)) {
      if (!members.has(d.groupId)) members.set(d.groupId, []);
      members.get(d.groupId).push(d);
    } else {
      roots.push(d);
    }
  }

  const passStatus = (d) => {
    if (filter === 'online') return d.online;
    if (filter === 'offline') return !d.online;
    return d.online || showOffline;
  };
  const cmp = (a, b) => (onlineFirst ? (b.online ? 1 : 0) - (a.online ? 1 : 0) : 0) || compare(a, b, sort.col, sort.dir) || compare(a, b, 'ip', 1);

  const rows = [];
  // Entrée affichable (racine ou membre) ; null si ni elle ni ses VMs ne passent filtre et recherche.
  const entryOf = (root, groupName) => {
    const kids = (children.get(root.key) || []).slice().sort((a, b) => compare(a, b, 'ip', 1));
    const kidsShown = kids.filter((k) => passStatus(k) && matches(k, query, groupName));
    const selfShown = passStatus(root) && matches(root, query, groupName);
    // Un hôte reste visible si une de ses VMs correspond (pour garder le contexte).
    if (!selfShown && !kidsShown.length) return null;
    const searching = !!query.trim() && kidsShown.length > 0;
    return { root, kids, kidsShown, searching };
  };
  const visibleRoots = [];
  for (const root of roots) {
    const e = entryOf(root);
    if (e) visibleRoots.push(e);
  }
  for (const [id, all] of members) {
    const group = groupById.get(id);
    const shown = all.slice().sort(cmp).map((m) => entryOf(m, group.name)).filter(Boolean);
    if (!shown.length) continue;
    // Position parmi les racines : premier membre affiché, ou nom du groupe si tri par nom.
    const proxy = sort.col === 'name' ? { ...shown[0].root, name: group.name } : shown[0].root;
    visibleRoots.push({ group, all, shown, root: proxy });
  }
  visibleRoots.sort((a, b) => cmp(a.root, b.root));

  const pushEntry = (e, depth, last) => {
    const { root, kids, kidsShown, searching } = e;
    const open = expanded.has(root.key) || searching;
    rows.push({
      device: root,
      depth,
      childCount: kids.length,
      onlineChildren: kids.filter((k) => k.online).length,
      span: kids.length ? ipSpan([root.ip, ...kids.map((k) => k.ip)]) : root.ip || '',
      expanded: open,
      forcedOpen: searching && !expanded.has(root.key),
      ...(last != null ? { last } : {}),
    });
    if (open) {
      kidsShown.forEach((k, i) => rows.push({ device: k, depth: depth + 1, childCount: 0, onlineChildren: 0, span: k.ip || '', expanded: false, forcedOpen: false, last: i === kidsShown.length - 1 }));
    }
  };

  for (const e of visibleRoots) {
    if (!e.group) { pushEntry(e, 0); continue; }
    const key = `group:${e.group.id}`;
    const searching = !!query.trim();
    const open = expanded.has(key) || searching;
    rows.push({
      group: e.group,
      device: null,
      depth: 0,
      childCount: e.all.length,
      onlineChildren: e.all.filter((m) => m.online).length,
      span: ipSpan(e.all.map((m) => m.ip)),
      expanded: open,
      forcedOpen: searching && !expanded.has(key),
    });
    if (open) e.shown.forEach((m, i) => pushEntry(m, 1, i === e.shown.length - 1));
  }
  return rows;
}

/** Enfants (VMs, IP secondaires) d'un appareil, triés par IP. */
export function childrenOf(devices, key) {
  return devices.filter((d) => d.parentKey === key).sort((a, b) => compare(a, b, 'ip', 1));
}
