const time = new Intl.DateTimeFormat("de", { hour: "2-digit", minute: "2-digit" });
const date = new Intl.DateTimeFormat("de", { day: "2-digit", month: "2-digit", year: "numeric" });
const weekday = new Intl.DateTimeFormat("de", { weekday: "long", day: "numeric", month: "long" });

export const now = () => Math.floor(Date.now() / 1000);
export const hhmm = (ts: number) => time.format(ts * 1000);
export const day = (ts: number) => date.format(ts * 1000);
export const full = (ts: number) => `${day(ts)}, ${hhmm(ts)}`;

export function dayLabel(ts: number) {
  const d = day(ts);
  if (d === day(now())) return "Heute";
  if (d === day(now() - 86400)) return "Gestern";
  return weekday.format(ts * 1000);
}
export const shortTime = (ts: number) => (day(ts) === day(now()) ? hhmm(ts) : day(ts).slice(0, 6));

export function size(bytes: number) {
  const units = ["Byte", "kB", "MB", "GB", "TB"];
  let i = 0;
  while (bytes >= 1000 && i < units.length - 1) {
    bytes /= 1000;
    i++;
  }
  return `${bytes.toLocaleString("de", { maximumFractionDigits: i ? 1 : 0 })} ${units[i]}`;
}

/** Feste Farbe je Client, aus seiner Kennung. */
export function color(id: string) {
  const num = parseInt(id.slice(-6), 16) || 0x667788;
  const [r, g, b] = [(num >> 16) & 255, (num >> 8) & 255, num & 255];
  const light = (r * 299 + g * 587 + b * 114) / 1000 > 140;
  return { bg: `rgb(${r} ${g} ${b})`, fg: light ? "#111" : "#fff" };
}

export function initials(name: string) {
  const w = name.trim().split(/\s+/);
  const s = w.length > 1 ? [...w[0]][0] + [...w[1]][0] : [...w[0]].slice(0, 2).join("");
  return s.toUpperCase();
}
