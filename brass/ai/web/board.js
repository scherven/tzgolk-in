// The board as SVG: towns with their build spaces, merchants, links, and an
// overlay showing where the AI's candidate actions point.
"use strict";

// Box centres, laid out roughly by real geography (engine location order).
const LOC_XY = [
  [800, 110],  // Belper
  [800, 240],  // Derby
  [480, 110],  // Leek
  [300, 215],  // Stoke-on-Trent
  [300, 355],  // Stone
  [560, 310],  // Uttoxeter
  [370, 470],  // Stafford
  [700, 430],  // Burton-on-Trent
  [480, 585],  // Cannock
  [770, 590],  // Tamworth
  [580, 700],  // Walsall
  [370, 705],  // Wolverhampton
  [170, 770],  // Coalbrookdale
  [420, 850],  // Dudley
  [260, 950],  // Kidderminster
  [450, 1085], // Worcester
  [690, 845],  // Birmingham
  [985, 845],  // Coventry
  [960, 660],  // Nuneaton
  [660, 1005], // Redditch
  [300, 590],  // Farm Brewery (Cannock)
  [300, 1035], // Farm Brewery (Kidderminster)
  [70, 640],   // Shrewsbury
  [560, 1185], // Gloucester
  [900, 1080], // Oxford
  [150, 60],   // Warrington
  [1010, 200], // Nottingham
];
const SLOT = 44, PAD = 6, BOX_H = 54;

function locSlots(S, l) {
  const out = [];
  S.slots.forEach((s, i) => { if (s.loc === l) out.push(i); });
  return out;
}
function locMspaces(S, l, n) {
  const out = [];
  S.mspaces.forEach((m, i) => { if (m.loc === l && m.minp <= n) out.push(i); });
  return out;
}
function boxOf(S, l, n) {
  const k = S.locs[l].kind === "merchant" ? Math.max(1, locMspaces(S, l, n).length) : locSlots(S, l).length;
  const w = k * SLOT + PAD * 2 - (SLOT - 40);
  const [cx, cy] = LOC_XY[l];
  return { x: cx - w / 2, y: cy - BOX_H / 2, w, h: BOX_H, cx, cy };
}
function slotXY(S, slot, n) {
  const l = S.slots[slot].loc;
  const b = boxOf(S, l, n);
  const i = locSlots(S, l).indexOf(slot);
  return { x: b.x + PAD + i * SLOT, y: b.y + PAD + 1, s: 40 };
}
function msXY(S, ms, n) {
  const l = S.mspaces[ms].loc;
  const b = boxOf(S, l, n);
  const i = locMspaces(S, l, n).indexOf(ms);
  return { x: b.x + PAD + i * SLOT, y: b.y + PAD + 1, s: 40 };
}

function tint(hex, a) {
  const v = parseInt(hex.slice(1), 16);
  const r = v >> 16, g = (v >> 8) & 255, b = v & 255;
  return `rgba(${r},${g},${b},${a})`;
}

function drawLinks(S, st) {
  let o = "";
  S.lines.forEach((ln, i) => {
    const pts = ln.locs.map((l) => LOC_XY[l]);
    const d = "M" + pts.map((p) => p.join(",")).join("L");
    const owner = st.links[i];
    const usable = st.era === 0 ? ln.canal : ln.rail;
    if (owner !== null && owner !== undefined) {
      o += `<path d="${d}" class="lnk own" stroke="#222" stroke-width="11" fill="none"/>`;
      o += `<path d="${d}" class="lnk own" stroke="${SEAT_COLOR[owner]}" stroke-width="7" fill="none" data-link="${i}"><title>${S.seat_names[owner]}'s ${st.era === 0 ? "canal" : "rail"} link</title></path>`;
    } else {
      const dash = ln.canal && ln.rail ? "" : ln.canal ? "2 5" : "9 6";
      const col = ln.canal && !ln.rail ? "#4f86b8" : ln.rail && !ln.canal ? "#555" : "#8a9aa8";
      o += `<path d="${d}" class="lnk${usable ? "" : " off"}" stroke="${col}" stroke-width="3" stroke-dasharray="${dash}" fill="none" data-link="${i}"><title>${ln.locs.map((l) => S.locs[l].name).join(" – ")}: ${ln.canal && ln.rail ? "canal and rail" : ln.canal ? "canal only" : "rail only"}</title></path>`;
    }
  });
  return o;
}

function drawSlot(S, st, slot) {
  const { x, y, s } = slotXY(S, slot, st.n);
  const t = st.slots[slot];
  let o = `<g class="slot" data-slot="${slot}">`;
  if (!t) {
    const inds = S.slots[slot].inds;
    o += `<rect x="${x}" y="${y}" width="${s}" height="${s}" rx="5" class="empty"/>`;
    inds.forEach((ind, k) => {
      const cx = x + (inds.length === 1 ? s / 2 : 11 + k * 18), cy = y + s / 2;
      o += `<g opacity=".45">${svgIcon(IND_KEY[ind], cx, cy, 17)}</g>`;
    });
    o += `<title>empty space: ${inds.map((i) => S.ind_names[i]).join(" / ")}</title>`;
  } else {
    const col = SEAT_COLOR[t.owner];
    o += `<rect x="${x}" y="${y}" width="${s}" height="${s}" rx="5" fill="${tint(col, t.flipped ? 0.85 : 0.28)}" stroke="${col}" stroke-width="3"/>`;
    o += svgIcon(IND_KEY[t.ind], x + s / 2, y + 16, 24);
    o += `<text x="${x + 4}" y="${y + s - 4}" class="lvl" fill="${t.flipped ? SEAT_INK[t.owner] : "#2b2a27"}">${ROMAN[t.level]}</text>`;
    if (t.flipped) o += `<text x="${x + s - 3}" y="${y + s - 4}" class="vpt" text-anchor="end" fill="${SEAT_INK[t.owner]}">${t.vp}</text>`;
    if (t.cubes > 0) {
      const kind = t.ind === 1 ? "cube-coal" : t.ind === 2 ? "cube-iron" : "beer";
      o += svgIcon(kind, x + s - 9, y + 9, 15) + `<text x="${x + s - 9}" y="${y + 24}" class="cubes" text-anchor="middle">${t.cubes}</text>`;
    }
    o += `<title>${S.seat_names[t.owner]}'s ${S.ind_names[t.ind]} ${ROMAN[t.level]}${t.flipped ? " (flipped: " + t.vp + " VP, " + t.link + " link VP)" : " (not flipped)"}${t.cubes ? ", " + t.cubes + " on it" : ""}</title>`;
  }
  return o + "</g>";
}

function drawTown(S, st, l) {
  const b = boxOf(S, l, st.n);
  const L = S.locs[l];
  let o = `<g class="loc" data-loc="${l}">`;
  const farm = L.kind === "farm";
  o += `<rect x="${b.x}" y="${b.y}" width="${b.w}" height="${b.h}" rx="9" class="${farm ? "farm" : "town"}"/>`;
  const name = farm ? "Farm brewery" : L.name;
  o += `<text x="${b.cx}" y="${b.y - 5}" class="tname" text-anchor="middle">${name}</text>`;
  for (const sl of locSlots(S, l)) o += drawSlot(S, st, sl);
  return o + "</g>";
}

function drawMerchant(S, st, l) {
  const b = boxOf(S, l, st.n);
  const L = S.locs[l];
  const ms = locMspaces(S, l, st.n);
  let o = `<g class="loc merch" data-loc="${l}">`;
  o += `<rect x="${b.x}" y="${b.y}" width="${b.w}" height="${b.h}" rx="9" class="merchant"/>`;
  o += `<text x="${b.cx}" y="${b.y - 5}" class="tname" text-anchor="middle">${L.name} <tspan class="bonus">(${L.bonus})</tspan></text>`;
  if (!ms.length) o += `<text x="${b.cx}" y="${b.cy + 4}" class="muted" text-anchor="middle">–</text>`;
  for (const m of ms) {
    const { x, y, s } = msXY(S, m, st.n);
    const kind = st.mtile[m];
    o += `<g data-ms="${m}"><rect x="${x}" y="${y}" width="${s}" height="${s}" rx="20" fill="#fff8ea" stroke="#a8946b"/>`;
    if (MKIND_ICON[kind]) o += svgIcon(MKIND_ICON[kind], x + s / 2, y + s / 2, 26);
    if (st.mbeer[m]) o += svgIcon("beer", x + s - 7, y + 8, 16);
    o += `<title>${S.mkind_names[kind]}${st.mbeer[m] ? ", merchant beer here (bonus: " + L.bonus + ")" : ""}</title></g>`;
  }
  return o + "</g>";
}

// overlay: {slot:{i:p}, link:{i:p}, loc:{i:p}, ms:{i:p}}; marks: [{target, cls}]
function drawOverlay(S, st, ov) {
  let o = "";
  const ring = (x, y, w, h, p, rx) => {
    const sw = 2 + 7 * Math.sqrt(p);
    return `<rect x="${x - sw / 2 - 1}" y="${y - sw / 2 - 1}" width="${w + sw + 2}" height="${h + sw + 2}" rx="${rx}" fill="none" stroke="#ff8c1a" stroke-opacity="${0.35 + 0.65 * p}" stroke-width="${sw}"/>` +
      (p >= 0.03 ? `<text x="${x + w / 2}" y="${y + h + sw + 11}" class="pct" text-anchor="middle">${Math.round(p * 100)}%</text>` : "");
  };
  for (const [i, p] of Object.entries(ov.link || {})) {
    const pts = S.lines[i].locs.map((l) => LOC_XY[l]);
    o += `<path d="M${pts.map((q) => q.join(",")).join("L")}" stroke="#ff8c1a" stroke-opacity="${0.3 + 0.6 * p}" stroke-width="${6 + 16 * Math.sqrt(p)}" fill="none" stroke-linecap="round"/>`;
    if (p >= 0.03) {
      const a = pts[0], z = pts[pts.length - 1];
      o += `<text x="${(a[0] + z[0]) / 2}" y="${(a[1] + z[1]) / 2 - 8}" class="pct" text-anchor="middle">${Math.round(p * 100)}%</text>`;
    }
  }
  for (const [i, p] of Object.entries(ov.slot || {})) { const r = slotXY(S, +i, st.n); o += ring(r.x, r.y, r.s, r.s, p, 7); }
  for (const [i, p] of Object.entries(ov.ms || {})) { const r = msXY(S, +i, st.n); o += ring(r.x, r.y, r.s, r.s, p, 22); }
  for (const [i, p] of Object.entries(ov.loc || {})) { const b = boxOf(S, +i, st.n); o += ring(b.x, b.y, b.w, b.h, p, 11); }
  return o;
}

function targetShape(S, st, t, cls) {
  if (!t) return "";
  let o = "";
  if (t.link !== undefined) {
    const pts = S.lines[t.link].locs.map((l) => LOC_XY[l]);
    o += `<path d="M${pts.map((q) => q.join(",")).join("L")}" class="${cls}" fill="none"/>`;
  }
  if (t.slot !== undefined) { const r = slotXY(S, t.slot, st.n); o += `<rect x="${r.x - 4}" y="${r.y - 4}" width="${r.s + 8}" height="${r.s + 8}" rx="8" class="${cls}" fill="none"/>`; }
  if (t.mspace !== undefined) { const r = msXY(S, t.mspace, st.n); o += `<rect x="${r.x - 4}" y="${r.y - 4}" width="${r.s + 8}" height="${r.s + 8}" rx="24" class="${cls}" fill="none"/>`; }
  else if (t.loc !== undefined) { const b = boxOf(S, t.loc, st.n); o += `<rect x="${b.x - 4}" y="${b.y - 4}" width="${b.w + 8}" height="${b.h + 8}" rx="12" class="${cls}" fill="none"/>`; }
  return o;
}

function renderBoard(S, st, ov, marks) {
  let o = `<svg viewBox="0 0 1080 1250" class="board" xmlns="http://www.w3.org/2000/svg">`;
  o += `<rect x="0" y="0" width="1080" height="1250" fill="#e8e0cc"/>`;
  o += drawLinks(S, st);
  o += `<g class="ov">${drawOverlay(S, st, ov || {})}</g>`;
  S.locs.forEach((L, l) => { o += L.kind === "merchant" ? drawMerchant(S, st, l) : drawTown(S, st, l); });
  for (const m of marks || []) o += targetShape(S, st, m.target, m.cls);
  // Legend.
  o += `<g transform="translate(830 1150)" class="legend"><text x="0" y="0">links:</text>
    <path d="M45-4h40" stroke="#8a9aa8" stroke-width="3"/><text x="90" y="0">canal+rail</text>
    <path d="M45 14h40" stroke="#4f86b8" stroke-width="3" stroke-dasharray="2 5"/><text x="90" y="18">canal only</text>
    <path d="M45 32h40" stroke="#555" stroke-width="3" stroke-dasharray="9 6"/><text x="90" y="36">rail only</text>
    <rect x="0" y="48" width="14" height="14" fill="none" stroke="#ff8c1a" stroke-width="4"/><text x="22" y="60">AI's candidate moves</text></g>`;
  return o + "</svg>";
}
