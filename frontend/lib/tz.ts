/** Offset (ms) of `tz` from UTC at instant `utcMs`. */
function offsetAt(utcMs: number, tz: string): number {
  const f = new Intl.DateTimeFormat("en-US", { timeZone: tz, hourCycle: "h23", year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit" });
  const p: Record<string, number> = {}; for (const x of f.formatToParts(new Date(utcMs))) if (x.type !== "literal") p[x.type] = Number(x.value);
  return Date.UTC(p.year, p.month - 1, p.day, p.hour % 24, p.minute, p.second) - utcMs;
}
/** "2027-01-15T09:30" as wall-clock time in `tz` → ISO string in UTC. Handles DST changes. */
export function zonedToUtcIso(local: string, tz: string): string {
  const m = local.match(/^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})/); if (!m) throw new Error("invalid date-time");
  const guess = Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]);
  let utc = guess - offsetAt(guess, tz); utc = guess - offsetAt(utc, tz);
  return new Date(utc).toISOString();
}
/** UTC ISO → "YYYY-MM-DDTHH:mm" wall clock in `tz` (for datetime-local inputs). */
export function utcToZonedLocal(iso: string, tz: string): string {
  const ms = new Date(iso).getTime(); const d = new Date(ms + offsetAt(ms, tz));
  return d.toISOString().slice(0, 16);
}
export const browserTz = () => { try { return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC"; } catch { return "UTC"; } };
export const COMMON_TZ = ["Europe/Dublin", "Europe/London", "Europe/Paris", "Europe/Berlin", "America/New_York", "America/Chicago", "America/Los_Angeles", "Asia/Kolkata", "Asia/Singapore", "Australia/Sydney", "UTC"];
