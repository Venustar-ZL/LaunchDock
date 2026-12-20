export interface ParsedLabel {
  name: string;
  namespace: string | null;
}

/**
 * Splits reverse-DNS launchd labels into a readable display name and muted namespace.
 * Examples:
 * - "com.example.backup-sync" -> { name: "backup-sync", namespace: "com.example" }
 * - "com.example.updater.wake" -> { name: "updater.wake", namespace: "com.example" }
 * - "local.worker" -> { name: "worker", namespace: "local" }
 */
export function splitJobLabel(label: string): ParsedLabel {
  const parts = label.split(".");
  if (parts.length <= 1) {
    return { name: label, namespace: null };
  }
  if (parts.length === 2) {
    return { name: parts[1], namespace: parts[0] };
  }
  // Keep reverse-DNS vendor prefix (2 segments like com.apple / com.google / io.tailscale)
  const commonTlds = new Set(["com", "org", "net", "io", "ai", "dev", "me", "cn", "app", "co"]);
  if (commonTlds.has(parts[0].toLowerCase())) {
    return {
      namespace: `${parts[0]}.${parts[1]}`,
      name: parts.slice(2).join("."),
    };
  }
  return {
    namespace: parts.slice(0, -1).join("."),
    name: parts[parts.length - 1],
  };
}

/** Shortens /Users/<username>/... to ~/... for cleaner display. */
export function shortenHomePath(path: string): string {
  return path.replace(/^\/Users\/[^/]+(\/|$)/, "~$1");
}

function shellQuote(arg: string): string {
  if (/^[A-Za-z0-9_./:@=-]+$/.test(arg)) return arg;
  return `'${arg.replace(/'/g, "'\\''")}'`;
}

export function formatCommandLine(
  program: string | null,
  args: string[]
): string {
  if (args.length > 0) {
    if (program && args[0] !== program) {
      return [program, ...args.slice(1)].map(shellQuote).join(" ");
    }
    return args.map(shellQuote).join(" ");
  }
  return program ? shellQuote(program) : "";
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}
