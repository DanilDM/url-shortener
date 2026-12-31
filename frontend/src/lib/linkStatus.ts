import type { Link } from '../api/types'

export function isLinkActive(link: Link) {
  if (!link.expires_at) return true
  return new Date(link.expires_at).getTime() > Date.now()
}

export function formatDate(value: string | null) {
  if (!value) return '—'
  return new Date(value).toLocaleDateString('en-US', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  })
}

export function formatLongDate(value: Date = new Date()) {
  return value.toLocaleDateString('en-US', {
    month: 'long',
    day: 'numeric',
    year: 'numeric',
  })
}

export function initialsFromUsername(username: string) {
  const parts = username.split(/[.\s_-]+/).filter(Boolean)
  if (parts.length >= 2) {
    return `${parts[0][0] ?? ''}${parts[1][0] ?? ''}`.toUpperCase()
  }
  return username.slice(0, 2).toUpperCase() || 'U'
}
