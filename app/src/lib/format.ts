export const modifier = /mac|iphone|ipad/i.test(navigator.platform) ? '⌘' : 'Ctrl';
export const title = (value: string | null) => value?.trim().split('\n')[0] || 'untitled';
export function age(date: string, now = Date.now()) {
  const mins = Math.floor((now - Date.parse(date)) / 60000);
  return mins < 1 ? 'now' : mins < 60 ? mins + 'm' : mins < 1440 ? Math.floor(mins / 60) + 'h' : Math.floor(mins / 1440) + 'd';
}
export function time(date: string) {
  return new Date(date).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
}
export function day(date: string) {
  const d = new Date(date);
  return d.toDateString() === new Date().toDateString() ? 'Today' : d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: d.getFullYear() !== new Date().getFullYear() ? 'numeric' : undefined });
}
export function compact(n: number) {
  return n.toLocaleString('en-US', { notation: 'compact', maximumFractionDigits: 1 }).replace('K', 'k');
}
export function command(args: string[]) {
  return args.map(s => /^[\w@%+=:,./-]+$/.test(s) ? s : "'" + s.replaceAll("'", "'\\''") + "'").join(' ');
}

export function bytes(value: number | null) {
  if (value === null) return 'Pending';
  if (value < 1024) return value + ' B';
  const unit = Math.min(4, Math.floor(Math.log(value) / Math.log(1024)));
  const amount = value / 1024 ** unit;
  return Number(amount.toFixed(amount < 10 ? 1 : 0)) + ' ' + ['B', 'KB', 'MB', 'GB', 'TB'][unit];
}
