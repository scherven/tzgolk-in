// Icons for the Brass GUI: original SVG drawings (no game art), as <symbol>s
// in a hidden sprite; use with icon("cotton", 20).
"use strict";

const IND_COLOR = ["#7d9cc0", "#3b3b3b", "#c46a2b", "#7b5aa6", "#b8513e", "#c99a2e"];
const SEAT_COLOR = ["#c0392b", "#d4a017", "#7d3c98", "#e9e6df"];
const SEAT_INK = ["#fff", "#2b2a27", "#fff", "#2b2a27"];
const IND_KEY = ["cotton", "coal", "iron", "manu", "pottery", "brewery"];

const SPRITE = `
<svg xmlns="http://www.w3.org/2000/svg" style="display:none">
 <symbol id="i-cotton" viewBox="0 0 32 32">
  <rect x="9" y="4" width="14" height="4" rx="1.5" fill="#6b4a2b"/>
  <rect x="9" y="24" width="14" height="4" rx="1.5" fill="#6b4a2b"/>
  <rect x="11" y="8" width="10" height="16" fill="#f3efe6" stroke="#9db3cc" stroke-width="1"/>
  <path d="M11 11h10M11 14h10M11 17h10M11 20h10" stroke="#9db3cc" stroke-width="1.2"/>
  <path d="M21 12 C27 13 27 19 30 21" fill="none" stroke="#f3efe6" stroke-width="1.6"/>
 </symbol>
 <symbol id="i-coal" viewBox="0 0 32 32">
  <path d="M5 13h22l-3 11H8z" fill="#6d4c33" stroke="#3d2a1c" stroke-width="1.2"/>
  <circle cx="10" cy="12" r="3.2" fill="#222"/><circle cx="15.5" cy="10.5" r="3.6" fill="#2d2d2d"/>
  <circle cx="21.5" cy="12" r="3.2" fill="#1b1b1b"/>
  <circle cx="11" cy="26" r="2.6" fill="#444" stroke="#222"/><circle cx="21" cy="26" r="2.6" fill="#444" stroke="#222"/>
  <path d="M3 29h26" stroke="#8a7a6a" stroke-width="1.4"/>
 </symbol>
 <symbol id="i-iron" viewBox="0 0 32 32">
  <path d="M4 10h18c0 3 3 4 7 4v2c-5 0-8 1-9 3h-8c-1-2-4-3-8-3z" fill="#5a5f66" stroke="#2f3236" stroke-width="1.2"/>
  <rect x="12" y="19" width="8" height="5" fill="#4a4f55"/>
  <path d="M8 27h16l-2-3H10z" fill="#3a3e43"/>
  <path d="M24 6l3-3M26 9l4-1M21 5l0-4" stroke="#e3832e" stroke-width="1.6" stroke-linecap="round"/>
 </symbol>
 <symbol id="i-manu" viewBox="0 0 32 32">
  <g transform="translate(16 16)" fill="#7b5aa6" stroke="#3f2d5a" stroke-width="1">
   <path d="M-2.2-12h4.4l.8 3.4 3.2 1.4 3-1.9 3.1 3.1-1.9 3 1.4 3.2 3.4.8v4.4l-3.4.8-1.4 3.2 1.9 3-3.1 3.1-3-1.9-3.2 1.4-.8 3.4h-4.4l-.8-3.4-3.2-1.4-3 1.9-3.1-3.1 1.9-3-1.4-3.2-3.4-.8v-4.4l3.4-.8 1.4-3.2-1.9-3 3.1-3.1 3 1.9 3.2-1.4z" transform="scale(.95)"/>
   <circle r="4.2" fill="#efe9dc"/>
  </g>
 </symbol>
 <symbol id="i-pottery" viewBox="0 0 32 32">
  <path d="M12 4h8v3c0 1 4 3 5 8 1 6-3 12-9 12S6 21 7 15c1-5 5-7 5-8z" fill="#c7643f" stroke="#7a3a22" stroke-width="1.2"/>
  <path d="M8 14h16M7.5 18h17" stroke="#f0d3b8" stroke-width="1.4"/>
  <rect x="11" y="3" width="10" height="2.4" rx="1" fill="#7a3a22"/>
 </symbol>
 <symbol id="i-brewery" viewBox="0 0 32 32">
  <path d="M8 5h16c2 4 2 18 0 22H8c-2-4-2-18 0-22z" fill="#b7782f" stroke="#6a4317" stroke-width="1.2"/>
  <path d="M6.8 10h18.4M6.4 22h19.2" stroke="#4b4b4b" stroke-width="2"/>
  <path d="M12 6v20M20 6v20" stroke="#8d5a22" stroke-width=".9"/>
 </symbol>
 <symbol id="i-beer" viewBox="0 0 32 32">
  <path d="M8 9h13v17a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2z" fill="#e6a82a" stroke="#7a5410" stroke-width="1.2"/>
  <path d="M21 13h3a3 3 0 0 1 3 3v3a3 3 0 0 1-3 3h-3" fill="none" stroke="#7a5410" stroke-width="2"/>
  <path d="M7 9c0-4 4-5 6-3 1-3 6-3 7 0 3-1 4 2 2 4H7z" fill="#fffaf0" stroke="#c9b99a" stroke-width=".8"/>
 </symbol>
 <symbol id="i-cube-coal" viewBox="0 0 32 32">
  <path d="M16 4l11 6v12l-11 6-11-6V10z" fill="#2a2a2a"/><path d="M16 4l11 6-11 6-11-6z" fill="#4a4a4a"/>
  <path d="M16 16v12" stroke="#151515"/>
 </symbol>
 <symbol id="i-cube-iron" viewBox="0 0 32 32">
  <path d="M16 4l11 6v12l-11 6-11-6V10z" fill="#c2621f"/><path d="M16 4l11 6-11 6-11-6z" fill="#e58a45"/>
  <path d="M16 16v12" stroke="#8a420f"/>
 </symbol>
 <symbol id="i-money" viewBox="0 0 32 32">
  <circle cx="16" cy="16" r="12" fill="#e9c35a" stroke="#9a7417" stroke-width="1.6"/>
  <circle cx="16" cy="16" r="9" fill="none" stroke="#c99d2c" stroke-width="1"/>
  <text x="16" y="21.5" text-anchor="middle" font-size="15" font-weight="700" fill="#6b4f0e" font-family="Georgia,serif">£</text>
 </symbol>
 <symbol id="i-vp" viewBox="0 0 32 32">
  <path d="M16 3l3.6 7.6 8.4 1-6.2 5.8 1.6 8.3L16 21.6l-7.4 4.1 1.6-8.3L4 11.6l8.4-1z" fill="#2f6f5e" stroke="#174236" stroke-width="1.2"/>
 </symbol>
 <symbol id="i-income" viewBox="0 0 32 32">
  <circle cx="16" cy="16" r="12" fill="#3d7f4f"/><path d="M16 8l7 8h-4.5v8h-5v-8H9z" fill="#eaf5ec"/>
 </symbol>
 <symbol id="i-link" viewBox="0 0 32 32">
  <rect x="3" y="11" width="15" height="10" rx="5" fill="none" stroke="#555" stroke-width="3"/>
  <rect x="14" y="11" width="15" height="10" rx="5" fill="none" stroke="#555" stroke-width="3"/>
 </symbol>
 <symbol id="i-canal" viewBox="0 0 32 32">
  <path d="M5 15h20l-3 5H8z" fill="#7a5230"/><rect x="11" y="10" width="7" height="5" fill="#a77b4f"/>
  <path d="M2 24c3-2 5-2 7 0s5 2 7 0 5-2 7 0 5 2 7 0" fill="none" stroke="#3f7fb3" stroke-width="2"/>
 </symbol>
 <symbol id="i-rail" viewBox="0 0 32 32">
  <path d="M10 3L6 29M22 3l4 26" stroke="#444" stroke-width="2.2"/>
  <path d="M8 8h16M7.3 14h17.4M6.6 20h18.8M6 26h20" stroke="#8a6a4a" stroke-width="2.4"/>
 </symbol>
 <symbol id="i-card" viewBox="0 0 32 32">
  <rect x="7" y="3" width="18" height="26" rx="2.5" fill="#f7f2e6" stroke="#6b604f" stroke-width="1.4"/>
  <path d="M11 9h10M11 13h10M11 17h6" stroke="#b0a58f" stroke-width="1.4"/>
 </symbol>
 <symbol id="i-wild" viewBox="0 0 32 32">
  <rect x="7" y="3" width="18" height="26" rx="2.5" fill="#2f6f5e" stroke="#174236" stroke-width="1.4"/>
  <path d="M16 8l2.2 4.6 5 .7-3.6 3.5.9 5L16 19.4l-4.5 2.4.9-5-3.6-3.5 5-.7z" fill="#f4d35e"/>
 </symbol>
 <symbol id="i-merchant" viewBox="0 0 32 32">
  <path d="M4 13l12-8 12 8v15H4z" fill="#d8c8a8" stroke="#6b5a3e" stroke-width="1.4"/>
  <rect x="12" y="18" width="8" height="10" fill="#8a6a43"/><rect x="7" y="15" width="4" height="4" fill="#fff8e6" stroke="#6b5a3e"/>
  <rect x="21" y="15" width="4" height="4" fill="#fff8e6" stroke="#6b5a3e"/>
 </symbol>
 <symbol id="i-any" viewBox="0 0 32 32">
  <circle cx="16" cy="16" r="12" fill="#efe9dc" stroke="#6b5a3e" stroke-width="1.4"/>
  <path d="M10 16h12M16 10v12" stroke="#6b5a3e" stroke-width="2.6"/>
 </symbol>
 <symbol id="i-blank" viewBox="0 0 32 32">
  <circle cx="16" cy="16" r="12" fill="#e4ddcd" stroke="#a89b80" stroke-width="1.2" stroke-dasharray="3 2"/>
 </symbol>
</svg>`;

document.body.insertAdjacentHTML("afterbegin", SPRITE);

function icon(name, size = 18, cls = "") {
  return `<svg class="ic ${cls}" width="${size}" height="${size}" aria-hidden="true"><use href="#i-${name}"/></svg>`;
}
function svgIcon(name, x, y, size) {
  return `<use href="#i-${name}" x="${x - size / 2}" y="${y - size / 2}" width="${size}" height="${size}"/>`;
}
function indIcon(ind, size) { return icon(IND_KEY[ind], size); }
const ROMAN = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII"];
// Merchant tile kinds (engine order: 0 none, 1 blank, 2 cotton, 3 goods, 4 pottery, 5 all).
const MKIND_ICON = [null, "blank", "cotton", "manu", "pottery", "any"];
