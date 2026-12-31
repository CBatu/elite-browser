function brandIcon(address) {
  let host;
  try { host = new URL(address).hostname.toLowerCase(); } catch (_) { return ''; }
  if (host === 'youtu.be' || host === 'youtube.com' || host.endsWith('.youtube.com')) {
    return '<svg viewBox="0 0 40 40" aria-hidden="true"><rect x="2" y="7" width="36" height="26" rx="8" fill="#f03"/><path d="M16 13.5 27 20l-11 6.5z" fill="white"/></svg>';
  }
  if (host === 'twitch.tv' || host.endsWith('.twitch.tv')) {
    return '<svg viewBox="0 0 40 40" aria-hidden="true"><path fill="#9146ff" d="M6 3h30v23l-9 9h-8l-5 5v-5H6z"/><path fill="#fff" d="M11 7h21v16l-6 6h-7l-5 5v-5h-3z"/><path fill="#9146ff" d="M18 11h3v9h-3zm8 0h3v9h-3z"/></svg>';
  }
  return '';
}
