/** Public short link. Routes live under /api/v1, including redirect. */
export function buildShortUrl(code: string) {
  const apiBase = import.meta.env.VITE_API_URL ?? 'http://localhost:3000/api/v1'

  try {
    const origin = new URL(apiBase).origin
    return `${origin}/api/v1/redirect/${code}`
  } catch {
    return `/api/v1/redirect/${code}`
  }
}
