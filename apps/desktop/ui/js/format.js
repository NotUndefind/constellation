// Formatage FR : nombres, dates relatives, latences.

const nf0 = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 0 });
const nf1 = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 1 });
const rtf = new Intl.RelativeTimeFormat('fr', { numeric: 'auto' });
const dateTime = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' });

export function formatNumber(n) { return nf0.format(n); }

export function formatCount(n, singular, plural = singular + 's') {
  return `${nf0.format(n)} ${n > 1 ? plural : singular}`;
}

/** 2.3 → "2,3 ms", 0.4 → "< 1 ms" */
export function formatLatency(ms) {
  if (ms == null) return '';
  if (ms < 1) return '< 1 ms';
  return `${(ms < 10 ? nf1 : nf0).format(ms)} ms`;
}

export function formatDuration(ms) {
  if (ms == null) return '';
  return ms < 1000 ? `${nf0.format(ms)} ms` : `${nf1.format(ms / 1000)} s`;
}

/** Secondes UNIX → "il y a 3 jours", "à l'instant". */
export function relativeDate(seconds, now = Date.now()) {
  if (!seconds) return null;
  const diff = seconds * 1000 - now;
  const abs = Math.abs(diff);
  const min = 60e3, hour = 60 * min, day = 24 * hour;
  if (abs < min) return "à l'instant";
  if (abs < hour) return rtf.format(Math.round(diff / min), 'minute');
  if (abs < day) return rtf.format(Math.round(diff / hour), 'hour');
  if (abs < 30 * day) return rtf.format(Math.round(diff / day), 'day');
  if (abs < 365 * day) return rtf.format(Math.round(diff / (30 * day)), 'month');
  return rtf.format(Math.round(diff / (365 * day)), 'year');
}

export function fullDate(seconds) {
  return seconds ? dateTime.format(new Date(seconds * 1000)) : '';
}
