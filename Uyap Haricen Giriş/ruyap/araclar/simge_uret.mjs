// UYAP simgelerini (fe icon-* yazı tipi ve Font Awesome) kendi simge setimizle değiştiren simge.css'i üretir (13.12.2026).
// Kaynak set: Phosphor Icons "regular" (MIT lisansı, https://phosphoricons.com) — UYAP'ın simgelerinden ayrı bir çizim dili.
// Kullanım: node araclar/simge_uret.mjs <phosphor assets/regular klasörü> uyap_core/enjekte/simge.css
// Phosphor: npm pack @phosphor-icons/core → package/assets/regular/*.svg
// Eşleme tablosu aşağıda; UYAP yeni bir simge adı kullanırsa buraya bir satır eklenip yeniden üretilir.
import fs from 'node:fs';
import path from 'node:path';

const [kaynak, cikti] = process.argv.slice(2);
if (!kaynak || !cikti) { console.error('Kullanım: node simge_uret.mjs <phosphor/regular> <simge.css>'); process.exit(2); }

// UYAP "fe icon-<ad>" → Phosphor adı
const FE = {
  'a-arrow-down': 'sort-descending', 'a-arrow-up': 'sort-ascending', 'activity': 'pulse', 'alarm-clock': 'alarm',
  'alert-circle': 'warning-circle', 'alert-octagon': 'warning-octagon', 'alert-triangle': 'warning',
  'arrow-big-down': 'arrow-fat-down', 'arrow-big-up': 'arrow-fat-up', 'arrow-down': 'arrow-down', 'arrow-up': 'arrow-up',
  'arrow-left': 'arrow-left', 'arrow-right': 'arrow-right', 'arrow-up-down': 'arrows-down-up', 'bar-chart-2': 'chart-bar',
  'bell': 'bell', 'book-open': 'book-open', 'bookmark': 'bookmark-simple', 'building': 'buildings', 'calculator': 'calculator',
  'calendar': 'calendar-blank', 'calendar-check-2': 'calendar-check', 'calendar-days': 'calendar-dots', 'car': 'car',
  'check': 'check', 'check-circle': 'check-circle', 'chevron-down': 'caret-down', 'chevron-left': 'caret-left',
  'chevron-right': 'caret-right', 'chevron-up': 'caret-up', 'chevrons-down': 'caret-double-down', 'circle': 'circle',
  'clipboard': 'clipboard', 'clipboard-edit': 'clipboard-text', 'clipboard-list': 'list-checks', 'clock': 'clock',
  'clock-4': 'clock', 'copy': 'copy', 'corner-up-left': 'arrow-bend-up-left', 'credit-card': 'credit-card',
  'delete': 'backspace', 'download': 'download-simple', 'edit': 'pencil-simple', 'edit-2': 'pencil-line',
  'edit-3': 'note-pencil', 'eye': 'eye', 'eye-off': 'eye-slash', 'file': 'file', 'file-check-2': 'seal-check',
  'file-clock': 'clock-countdown', 'file-input': 'file-arrow-down', 'file-minus': 'file-minus', 'file-plus-2': 'file-plus',
  'file-scan': 'scan', 'file-search': 'file-magnifying-glass', 'file-signature': 'signature', 'file-spreadsheet': 'file-xls',
  'file-text': 'file-text', 'file-warning': 'file-dashed', 'files': 'files', 'filter': 'funnel-simple', 'flag': 'flag',
  'folder': 'folder', 'folder-key': 'folder-lock', 'folder-minus': 'folder-minus', 'folder-open': 'folder-open',
  'folder-output': 'folder-simple-dashed', 'folder-plus': 'folder-plus', 'folder-x': 'folder-dashed', 'gauge': 'gauge',
  'gift': 'gift', 'git-compare': 'git-diff', 'git-pull-request': 'git-pull-request', 'handshake': 'handshake',
  'help-circle': 'question', 'hourglass': 'hourglass', 'image': 'image', 'image-off': 'image-broken', 'image-plus': 'image-square',
  'info': 'info', 'landmark': 'bank', 'layers': 'stack', 'layout': 'layout', 'layout-grid': 'squares-four',
  'layout-template': 'columns', 'link': 'link', 'loader': 'spinner', 'lock': 'lock-simple', 'log-in': 'sign-in',
  'log-out': 'sign-out', 'mail': 'envelope-simple', 'mail-check': 'envelope-simple-open', 'mail-open': 'envelope-open',
  'map-pin': 'map-pin', 'maximize': 'arrows-out', 'message-circle': 'chat-circle', 'minimize': 'arrows-in', 'minus': 'minus',
  'moon': 'moon', 'more-vertical': 'dots-three-vertical', 'network': 'tree-structure', 'palette': 'palette',
  'paperclip': 'paperclip', 'percent': 'percent', 'phone': 'phone', 'pie-chart': 'chart-pie-slice', 'pin': 'push-pin',
  'pin-off': 'push-pin-slash', 'play': 'play', 'plus': 'plus', 'plus-circle': 'plus-circle', 'printer': 'printer',
  'refresh-ccw': 'arrow-counter-clockwise', 'refresh-cw': 'arrow-clockwise', 'reply': 'arrow-bend-up-left', 'rocket': 'rocket',
  'rotate-ccw': 'arrow-counter-clockwise', 'rotate-cw': 'arrow-clockwise', 'save': 'floppy-disk', 'scale': 'scales',
  'search': 'magnifying-glass', 'send': 'paper-plane-tilt', 'settings': 'gear-six', 'settings-2': 'sliders-horizontal',
  'share-2': 'share-network', 'sidebar-close': 'sidebar-simple', 'slash': 'prohibit', 'star': 'star', 'sticky-note': 'note',
  'stop-circle': 'stop-circle', 'sun': 'sun', 'tag': 'tag', 'timer-off': 'timer', 'timer-reset': 'timer', 'trash': 'trash-simple',
  'trash-2': 'trash', 'trending-up': 'trend-up', 'tv-2': 'television-simple', 'upload': 'upload-simple', 'usb': 'usb',
  'user': 'user', 'user-check': 'user-check', 'user-plus': 'user-plus', 'user-round': 'user-circle',
  'user-round-check': 'user-circle-check', 'user-round-search': 'user-focus', 'users': 'users', 'wallet': 'wallet',
  'x': 'x', 'x-circle': 'x-circle', 'x-square': 'x-square', 'zoom-in': 'magnifying-glass-plus', 'zoom-out': 'magnifying-glass-minus',
  'list-text': 'list-dashes', 'content': 'article', 'list-item': 'list-bullets', 'warning': 'warning', 'success': 'check-circle',
  'question': 'question', 'menu': 'list', 'square': 'square',
};

// Font Awesome "fa-<ad>" (fa, fas, far, fa-solid, fa-regular) → Phosphor adı
const FA = {
  'angle-double-left': 'caret-double-left', 'angle-double-right': 'caret-double-right', 'angle-up': 'caret-up',
  'angle-down': 'caret-down', 'apple': 'apple-logo', 'bars': 'list', 'bell': 'bell', 'bell-slash': 'bell-slash',
  'calendar': 'calendar-blank', 'check': 'check', 'check-circle': 'check-circle', 'chrome': 'google-chrome-logo',
  'circle': 'circle', 'clock': 'clock', 'cloud-download': 'cloud-arrow-down', 'credit-card': 'credit-card',
  'download': 'download-simple', 'exclamation-circle': 'warning-circle', 'exclamation-triangle': 'warning', 'eye': 'eye',
  'eye-slash': 'eye-slash', 'file-text': 'file-text', 'pencil': 'pencil-simple', 'pencil-square': 'note-pencil',
  'play-circle-o': 'play-circle', 'plus': 'plus', 'search': 'magnifying-glass', 'sort': 'arrows-down-up', 'spinner': 'spinner',
  'times': 'x', 'trash': 'trash', 'turkish-lira': 'currency-try', 'lira-sign': 'currency-try', 'user': 'user',
  'video-camera': 'video-camera', 'volume-up': 'speaker-high', 'volume-mute': 'speaker-slash', 'window-maximize': 'browser',
  'window-restore': 'copy-simple', 'times-circle': 'x-circle', 'star': 'star', 'address-card': 'identification-card',
  'balance-scale': 'scales', 'bezier-curve': 'bezier-curve', 'bullhorn': 'megaphone', 'chevron-left': 'caret-left',
  'chevron-right': 'caret-right', 'city': 'city', 'copy': 'copy', 'directions': 'signpost', 'exchange-alt': 'arrows-left-right',
  'file': 'file', 'file-excel': 'file-xls', 'file-export': 'export', 'file-medical': 'first-aid', 'file-pdf': 'file-pdf',
  'hourglass': 'hourglass', 'info': 'info', 'info-circle': 'info', 'list': 'list-bullets', 'medal': 'medal',
  'mobile-alt': 'device-mobile', 'paper-plane': 'paper-plane-tilt', 'paperclip': 'paperclip', 'play': 'play',
  'plus-circle': 'plus-circle', 'print': 'printer', 'question-circle': 'question', 'save': 'floppy-disk',
  'sticky-note': 'note', 'stopwatch': 'timer', 'sync': 'arrows-clockwise', 'sync-alt': 'arrows-clockwise',
  'ticket-alt': 'ticket', 'user-check': 'user-check', 'user-clock': 'user-gear', 'user-friends': 'users',
};
// "Dolu" (fas fa-star) yıldız: sık kullanılan menü işareti; dolu biçimi korunur.
const FA_DOLU = { 'star': 'star' };

// Phosphor'da olmayan, kendi çizdiğimiz simgeler (256 birimlik tuval, 16 birim çizgi = regular kalınlığı)
const OZEL = {
  'currency-try': '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><g fill="none" stroke="black" stroke-width="16" stroke-linecap="round" stroke-linejoin="round"><path d="M100 40v176c52 0 92-34 92-86"/><path d="M64 124l92-36"/><path d="M64 164l92-36"/></g></svg>',
};
function svgOku(ad, kat = kaynak) {
  if (OZEL[ad] && kat === kaynak) return OZEL[ad];
  const p = path.join(kat, ad + '.svg');
  if (!fs.existsSync(p)) return null;
  return fs.readFileSync(p, 'utf8').replace(/\s+/g, ' ').replace(/fill="currentColor"/, '').trim();
}
function veriUrl(svg) {
  const s = svg.replace('<svg ', '<svg fill="black" ').replace(/"/g, "'")
    .replace(/%/g, '%25').replace(/#/g, '%23').replace(/</g, '%3C').replace(/>/g, '%3E');
  return `url("data:image/svg+xml,${s}")`;
}

const eksik = [];
const degisken = new Map();  // phosphor adı → değişken adı (aynı simge bir kez gömülür)
function degiskenAl(ph, kat, ek = '') {
  const anahtar = ph + ek;
  if (degisken.has(anahtar)) return degisken.get(anahtar);
  const svg = svgOku(kat === kaynak ? ph : ph + '-fill', kat);
  if (!svg) { eksik.push(ph + ek); return null; }
  const ad = `--cu-s-${anahtar}`;
  degisken.set(anahtar, { ad, url: veriUrl(svg) });
  return degisken.get(anahtar);
}

const kurallar = [];
for (const [fe, ph] of Object.entries(FE)) {
  const d = degiskenAl(ph, kaynak);
  if (d) kurallar.push(`.fe.icon-${fe}::before{--cu-simge:var(${d.ad})}`);
}
for (const [fa, ph] of Object.entries(FA)) {
  const d = degiskenAl(ph, kaynak);
  if (d) kurallar.push(`:is(.fa,.fas,.far,.fa-solid,.fa-regular).fa-${fa}::before{--cu-simge:var(${d.ad})}`);
}
const dolukat = path.join(path.dirname(kaynak), 'fill');
for (const [fa, ph] of Object.entries(FA_DOLU)) {
  const d = degiskenAl(ph, dolukat, '-dolu');
  if (d) kurallar.push(`:is(.fas,.fa-solid).fa-${fa}::before{--cu-simge:var(${d.ad})}`);
}

const bas = `/* ══ SİMGELER — OTOMATİK ÜRETİLDİ (araclar/simge_uret.mjs), ELLE DÜZENLEMEYİN ══
   UYAP'ın "fe icon-*" ve Font Awesome simgeleri kendi simge setimizle (Phosphor Icons regular, MIT lisansı)
   CSS maskesiyle değişir: simge yazı tipinin karakteri boşaltılır, yerine aynı boyutta, yazı renginde (currentColor)
   çizgi simge çizilir. Bütün temalarda geçerli (kullanıcı kararı 13.12.2026). Dosya penceresi hariç değildir:
   simge yalnız görünüştür, düzeni değiştirmez. Eşlemesi olmayan simge UYAP'ınkiyle kalır (üretici uyarır). */
:root{${[...degisken.values()].map(d => `${d.ad}:${d.url}`).join(';')}}
.fe[class*="icon-"]::before,:is(.fa,.fas,.far,.fa-solid,.fa-regular)[class*="fa-"]::before{
  content:""!important;display:inline-block;width:1em;height:1em;vertical-align:-0.125em;
  background-color:currentColor;-webkit-mask:var(--cu-simge) center/contain no-repeat;mask:var(--cu-simge) center/contain no-repeat}
.fe[class*="icon-"],:is(.fa,.fas,.far,.fa-solid,.fa-regular)[class*="fa-"]{font-style:normal;line-height:1}
/* Eşlemesi olmayan simge: maske yoksa UYAP'ın karakteri kalsın diye boş maskeyle görünmez olmasın */
.fe[class*="icon-"]:not(${Object.keys(FE).map(k => '.icon-' + k).join(',')})::before{content:revert!important;background:none;-webkit-mask:none;mask:none;width:auto;height:auto}
:is(.fa,.fas,.far,.fa-solid,.fa-regular)[class*="fa-"]:not(${Object.keys(FA).map(k => '.fa-' + k).join(',')})::before{content:revert!important;background:none;-webkit-mask:none;mask:none;width:auto;height:auto}
/* Dönen yükleme simgesi */
@media (prefers-reduced-motion: no-preference){.fe.icon-loader::before,.fa-spinner::before{animation:cu-simge-don 1s linear infinite}}
@keyframes cu-simge-don{to{transform:rotate(360deg)}}
`;
fs.writeFileSync(cikti, bas + kurallar.join('\n') + '\n');
console.log(`${degisken.size} simge gömüldü, ${kurallar.length} kural yazıldı → ${cikti}`);
if (eksik.length) { console.log('EKSİK (Phosphor\'da bulunamadı):', eksik.join(', ')); process.exitCode = 1; }
