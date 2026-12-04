// Petits utilitaires DOM partagés : h(), pastilles, feuilles, toasts (repris de Comète).

import { icon, deviceIcon } from './icons.js';
import { colorFor } from './appearance.js';

/** h('div', { class: 'x', onClick }, 'texte', enfant) */
export function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k === 'class') el.className = v;
    else if (k === 'html') el.innerHTML = v;
    else if (k === 'dataset') Object.assign(el.dataset, v);
    else if (k.startsWith('on') && typeof v === 'function') el.addEventListener(k.slice(2).toLowerCase(), v);
    else if (typeof v !== 'string' && k in el) el[k] = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  append(el, kids);
  return el;
}

/** Remplace le contenu en ignorant null/false. */
export function fill(el, ...kids) { el.replaceChildren(); append(el, kids); return el; }

function append(el, kids) {
  for (const k of kids.flat(Infinity)) {
    if (k == null || k === false) continue;
    el.append(k instanceof Node ? k : document.createTextNode(String(k)));
  }
}

export const svgIcon = (name, size) => h('span', { class: 'i', html: icon(name, size) });

export function pill(text, tone = 'neutral', iconName) {
  return h('span', { class: `pill pill--${tone}` }, iconName && svgIcon(iconName, 11), text);
}

export function spinner(label = 'Chargement') {
  return h('span', { class: 'spinner', role: 'progressbar', 'aria-label': label });
}

export function button(text, { variant = 'secondary', iconName, onClick, size, attrs = {} } = {}) {
  return h('button', { type: 'button', class: `btn btn--${variant}${size ? ' btn--' + size : ''}`, onClick, ...attrs },
    iconName && svgIcon(iconName), text && h('span', null, text));
}

/** Pastille ronde colorée de statut (en ligne / hors ligne). */
export function statusDot(online, label) {
  return h('span', { class: `status-dot${online ? ' is-online' : ''}`, role: 'img', 'aria-label': label || (online ? 'En ligne' : 'Hors ligne') });
}

// ---------- Feuille modale (style sheet macOS) ----------
export function openSheet(build, { label = 'Confirmation', wide = false, closeOnBackdrop = false } = {}) {
  return new Promise((resolve) => {
    const dlg = h('dialog', { class: `sheet${wide ? ' sheet--wide' : ''}`, 'aria-label': label });
    let done = false;
    const close = (value = null) => {
      if (done) return; done = true;
      dlg.classList.add('is-closing');
      const end = () => { dlg.close(); dlg.remove(); resolve(value); };
      matchMedia('(prefers-reduced-motion: reduce)').matches ? end() : setTimeout(end, 160);
    };
    dlg.addEventListener('cancel', (e) => { e.preventDefault(); close(null); });
    // Un clic sur le fond (hors du contenu) a pour cible le <dialog> lui-même.
    if (closeOnBackdrop) dlg.addEventListener('mousedown', (e) => { if (e.target === dlg) close(null); });
    dlg.append(build(close, dlg));
    document.body.append(dlg);
    dlg.showModal();
    const auto = dlg.querySelector('[autofocus]') || dlg.querySelector('.btn--primary, .btn--danger');
    auto?.focus();
  });
}

// ---------- Toasts ----------
export function toast(message, tone = 'neutral') {
  const box = document.getElementById('toasts');
  const t = h('div', { class: `toast toast--${tone}` }, message);
  box.append(t);
  setTimeout(() => { t.classList.add('is-leaving'); setTimeout(() => t.remove(), 250); }, 3200);
}

/** Copie dans le presse-papiers avec un toast de confirmation. */
export async function copyText(text, what = 'Copié') {
  try {
    await navigator.clipboard.writeText(text);
    toast(`${what} : ${text}`, 'green');
  } catch {
    toast('Copie impossible', 'red');
  }
}

/** Icône de l'appareil (Lucide) dans un carré arrondi, coloré selon son type. */
export function kindGlyph(device, size = 32) {
  const c = colorFor(device);
  return h('span', { class: 'kind-glyph', style: `--s:${size}px;--g-light:${c.light};--g-dark:${c.dark}`, 'aria-hidden': 'true', html: deviceIcon(device, Math.round(size * 0.6)) });
}
