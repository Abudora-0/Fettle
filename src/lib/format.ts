const GB = 1024 ** 3;
const TB = 1024 ** 4;

/** "3.2 GB", "476 GB", "1.8 TB". Matches how the design writes sizes. */
export function size(bytes: number, digits?: number): string {
  if (bytes >= TB) return `${(bytes / TB).toFixed(digits ?? 1)} TB`;
  if (bytes >= 10 * GB) return `${Math.round(bytes / GB)} GB`;
  if (bytes >= GB) return `${(bytes / GB).toFixed(digits ?? 1)} GB`;
  return `${Math.round(bytes / 1024 ** 2)} MB`;
}

/** Number and unit apart, for the large figures. */
export function sizeParts(bytes: number): [string, string] {
  const [n, unit] = size(bytes).split(" ");
  return [n, unit];
}

export function gb(bytes: number): number {
  return Math.round(bytes / GB);
}

/** Marketing size of a disk: 256 GB, 1 TB. */
export function diskSize(bytes: number): string {
  const decimal = bytes / 1e9;
  if (decimal >= 1000) return `${Math.round(decimal / 100) / 10} TB`;
  return `${Math.round(decimal)} GB`;
}

export function minutes(total: number): string {
  if (total < 60) return `${Math.round(total)} min`;
  const h = Math.floor(total / 60);
  const m = Math.round(total % 60);
  return m === 0 ? `${h} h` : `${h} h ${m} min`;
}

export function hoursAsAge(hours: number): string {
  const days = hours / 24;
  const years = Math.floor(days / 365);
  const months = Math.floor((days % 365) / 30);
  if (years === 0) return `About ${months} month${months === 1 ? "" : "s"}`;
  return `About ${years} year${years === 1 ? "" : "s"} ${months} month${months === 1 ? "" : "s"}`;
}

export function thousands(n: number): string {
  return n.toLocaleString("en-US");
}

export function round(n: number): number {
  return Math.round(n);
}

export function ago(unixSecs: number): string {
  const mins = Math.max(0, Math.round((Date.now() / 1000 - unixSecs) / 60));
  if (mins < 1) return "just now";
  if (mins < 60) return `${mins} min ago`;
  const hours = Math.round(mins / 60);
  return hours < 24 ? `${hours} h ago` : `${Math.round(hours / 24)} d ago`;
}
