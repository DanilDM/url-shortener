import type { Link } from '../api/types'

export function isLinkActive(link: Link) {
  if (!link.expires_at) return true
  return new Date(link.expires_at).getTime() > Date.now()
}

export function formatDate(value: string | null) {
  if (!value) return '—'
  return new Date(value).toLocaleString()
}
