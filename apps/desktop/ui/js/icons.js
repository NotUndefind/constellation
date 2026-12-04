// Icônes SVG au trait (16px, stroke 1.4, currentColor), dans le style de Comète.

const svg = (body, size = 16) =>
  `<svg class="icon" width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">${body}</svg>`;

const P = {
  // Navigation et actions
  devices: '<circle cx="3.5" cy="4" r="1.5"/><circle cx="12.5" cy="3.5" r="1.5"/><circle cx="8" cy="9" r="1.5"/><circle cx="4" cy="13" r="1.5"/><circle cx="12.5" cy="12.5" r="1.5"/><path d="M4.8 4.8 6.8 8M11.3 4.6 9.1 7.9M6.9 10.1 5 11.9M9.4 9.8l2 1.8" opacity=".6"/>',
  sidebar: '<rect x="1.8" y="2.8" width="12.4" height="10.4" rx="1.6"/><path d="M10 2.8v10.4"/>',
  server: '<rect x="2.5" y="2" width="11" height="4" rx="1"/><rect x="2.5" y="7" width="11" height="4" rx="1"/><path d="M5 4h.01M5 9h.01M5.5 13.5h5M8 11v2.5"/>',
  virtualMachine: '<rect x="2" y="2" width="12" height="12" rx="2" stroke-dasharray="2 1.6"/><rect x="5" y="5" width="6" height="6" rx="1"/>',
  settings: '<circle cx="8" cy="8" r="2"/><path d="M8 1.5v1.7M8 12.8v1.7M14.5 8h-1.7M3.2 8H1.5M12.6 3.4l-1.2 1.2M4.6 11.4l-1.2 1.2M12.6 12.6l-1.2-1.2M4.6 4.6 3.4 3.4"/>',
  search: '<circle cx="7" cy="7" r="4.5"/><path d="m10.4 10.4 3.4 3.4"/>',
  scan: '<path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9"/><path d="M8 8l4-4"/><circle cx="8" cy="8" r="1.2" fill="currentColor"/>',
  stop: '<rect x="4" y="4" width="8" height="8" rx="1.6"/>',
  live: '<path d="M2 8h2.5l1.5-4 2.5 8 1.5-4H14"/>',
  refresh: '<path d="M13.5 8a5.5 5.5 0 0 1-9.6 3.6M2.5 8a5.5 5.5 0 0 1 9.6-3.6"/><path d="M12.6 1.8v2.8H9.8M3.4 14.2v-2.8h2.8"/>',
  edit: '<path d="M10.5 2.8 13.2 5.5 6 12.7l-3.3.6.6-3.3Z"/><path d="m9.3 4 2.7 2.7"/>',
  copy: '<rect x="5" y="5" width="8.5" height="8.5" rx="1.6"/><path d="M11 5V3.6A1.1 1.1 0 0 0 9.9 2.5H3.6a1.1 1.1 0 0 0-1.1 1.1v6.3A1.1 1.1 0 0 0 3.6 11H5"/>',
  open: '<path d="M9 2.5h4.5V7"/><path d="m13.5 2.5-6 6"/><path d="M12 9.5v3a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h3"/>',
  trash: '<path d="M2.8 4.2h10.4M6.2 4.2V2.6h3.6v1.6"/><path d="M4 4.2l.7 9.2h6.6l.7-9.2"/><path d="M6.7 6.8v4.2M9.3 6.8v4.2"/>',
  warning: '<path d="M8 2.2 14.2 13H1.8Z"/><path d="M8 6.5v3"/><circle cx="8" cy="11.2" r=".2" fill="currentColor"/>',
  lock: '<rect x="3" y="7" width="10" height="7" rx="1.6"/><path d="M5.2 7V5a2.8 2.8 0 0 1 5.6 0v2"/>',
  check: '<path d="m3.5 8.5 3 3 6-7"/>',
  close: '<path d="m4 4 8 8M12 4l-8 8"/>',
  chevron: '<path d="m6 4 4 4-4 4"/>',
  reset: '<path d="M2.5 8a5.5 5.5 0 1 0 1.6-3.9L2.5 5.6"/><path d="M2.5 2.5v3.1h3.1"/>',
  sparkle: '<path d="M8 2.2c.4 2.9 1.9 4.4 4.8 4.8-2.9.4-4.4 1.9-4.8 4.8-.4-2.9-1.9-4.4-4.8-4.8 2.9-.4 4.4-1.9 4.8-4.8Z"/>',

  // Types d'appareils
  router: '<rect x="2" y="9" width="12" height="4.5" rx="1.3"/><path d="M5 11.2h.01M7.5 11.2h.01"/><path d="M5.5 9 4 4M10.5 9 12 4"/>',
  computer: '<rect x="2.5" y="3" width="11" height="7.5" rx="1.2"/><path d="M1.5 13h13"/>',
  phone: '<rect x="4.5" y="1.8" width="7" height="12.4" rx="1.8"/><path d="M7 12h2"/>',
  tablet: '<rect x="3" y="2" width="10" height="12" rx="1.6"/><path d="M7 12h2"/>',
  tv: '<rect x="1.8" y="3" width="12.4" height="8" rx="1.2"/><path d="M5.5 14h5M8 11v3"/>',
  speaker: '<rect x="4" y="1.8" width="8" height="12.4" rx="2"/><circle cx="8" cy="9.5" r="2.3"/><circle cx="8" cy="4.8" r=".6" fill="currentColor"/>',
  printer: '<path d="M4.5 6V2.5h7V6"/><rect x="2" y="6" width="12" height="5.5" rx="1.2"/><path d="M4.5 9.5h7v4h-7Z"/>',
  nas: '<rect x="3" y="2" width="10" height="5" rx="1.2"/><rect x="3" y="9" width="10" height="5" rx="1.2"/><path d="M5.5 4.5h.01M5.5 11.5h.01"/>',
  camera: '<rect x="1.8" y="4.5" width="9" height="7" rx="1.4"/><path d="m10.8 7 3.4-2v6l-3.4-2"/>',
  console: '<path d="M4.5 5h7a3 3 0 0 1 3 3v1a2.5 2.5 0 0 1-4.4 1.6L9.3 10H6.7l-.8.6A2.5 2.5 0 0 1 1.5 9V8a3 3 0 0 1 3-3Z"/><path d="M4.5 7.2v2M3.5 8.2h2"/>',
  smartHome: '<path d="M2.5 7.5 8 2.8l5.5 4.7V13a.8.8 0 0 1-.8.8H3.3a.8.8 0 0 1-.8-.8Z"/><path d="M6.4 10.4a2.3 2.3 0 0 1 3.2 0M5.2 9a4 4 0 0 1 5.6 0"/>',
  thisMac: '<rect x="2.5" y="3" width="11" height="7.5" rx="1.2"/><path d="M1.5 13h13"/><path d="M8 5.2c.25 1.5 1 2.2 2.4 2.4-1.4.25-2.15.95-2.4 2.4-.25-1.45-1-2.15-2.4-2.4C7 7.4 7.75 6.7 8 5.2Z" fill="currentColor" stroke="none"/>',
  unknown: '<circle cx="8" cy="8" r="5.8"/><path d="M6.4 6.3a1.7 1.7 0 0 1 3.2.6c0 1.1-1.6 1.4-1.6 2.4"/><circle cx="8" cy="11.3" r=".3" fill="currentColor"/>',
};

export function icon(name, size) { return svg(P[name] || P.unknown, size); }
