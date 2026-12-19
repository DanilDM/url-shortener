import { useCallback, useEffect, useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import { toast } from 'sonner'
import { deleteLink, getLinks } from '../../api/urls'
import { getErrorMessage } from '../../api/client'
import type { Link as ShortLink, LinksListQuery } from '../../api/types'
import { buildShortUrl } from '../../lib/shortUrl'
import { formatDate, isLinkActive } from '../../lib/linkStatus'
import styles from './LinksList.module.css'

type LinksListProps = {
  refreshKey?: number
}

type LinkFilter = 'all' | 'active' | 'expired'

function listQuery(filter: LinkFilter): LinksListQuery {
  const query: LinksListQuery = {
    page: 1,
    per_page: 10,
    order: 'Descending',
  }
  if (filter === 'active') query.active = true
  if (filter === 'expired') query.active = false
  return query
}

export function LinksList({ refreshKey = 0 }: LinksListProps) {
  const [links, setLinks] = useState<ShortLink[]>([])
  const [total, setTotal] = useState(0)
  const [isLoading, setIsLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [filter, setFilter] = useState<LinkFilter>('all')
  const [deletingId, setDeletingId] = useState<string | null>(null)
  const requestId = useRef(0)

  const loadLinks = useCallback(async () => {
    const id = ++requestId.current
    setIsLoading(true)
    setError(null)

    try {
      const { data } = await getLinks(listQuery(filter))
      if (id !== requestId.current) return
      setLinks(data.data)
      setTotal(data.total)
    } catch (err) {
      if (id !== requestId.current) return
      const message = getErrorMessage(err, 'Could not load links')
      setError(message)
      setLinks([])
      setTotal(0)
      toast.error(message)
    } finally {
      if (id === requestId.current) setIsLoading(false)
    }
  }, [filter])

  const copyShortUrl = async (code: string) => {
    try {
      await navigator.clipboard.writeText(buildShortUrl(code))
      toast.success('Copied to clipboard')
    } catch {
      toast.error('Could not copy link')
    }
  }

  const handleDelete = async (linkId: string) => {
    if (!window.confirm('Delete this short link?')) return
    setDeletingId(linkId)
    try {
      await deleteLink(linkId)
      toast.success('Link deleted')
      await loadLinks()
    } catch (err) {
      toast.error(getErrorMessage(err, 'Could not delete link'))
    } finally {
      setDeletingId(null)
    }
  }

  useEffect(() => {
    void loadLinks()
  }, [loadLinks, refreshKey])

  const emptyMessage =
    filter === 'active'
      ? 'No active links.'
      : filter === 'expired'
        ? 'No expired links.'
        : 'No links yet. Create your first short URL above.'

  return (
    <div>
      <div className={styles.toolbar}>
        <div className={styles.filters} role="group" aria-label="Filter links">
          <button
            type="button"
            className={filter === 'all' ? styles.filterSelected : styles.filter}
            aria-pressed={filter === 'all'}
            onClick={() => setFilter('all')}
          >
            All
          </button>
          <button
            type="button"
            className={filter === 'active' ? styles.filterSelected : styles.filter}
            aria-pressed={filter === 'active'}
            onClick={() => setFilter('active')}
          >
            Active
          </button>
          <button
            type="button"
            className={filter === 'expired' ? styles.filterSelected : styles.filter}
            aria-pressed={filter === 'expired'}
            onClick={() => setFilter('expired')}
          >
            Expired
          </button>
        </div>
        <p className={styles.meta}>
          {total} link{total === 1 ? '' : 's'}
        </p>
      </div>

      {isLoading ? <p className={styles.state}>Loading links...</p> : null}
      {!isLoading && error ? <p className={styles.state}>{error}</p> : null}
      {!isLoading && !error && links.length === 0 ? (
        <p className={styles.state}>{emptyMessage}</p>
      ) : null}

      {!isLoading && !error && links.length > 0 ? (
        <ul className={styles.list}>
          {links.map((link) => {
            const active = isLinkActive(link)
            const isDeleting = deletingId === link.id
            return (
              <li key={link.id} className={styles.item}>
                <div className={styles.urls}>
                  <p className={styles.original} title={link.original_url}>
                    {link.original_url}
                  </p>
                  <div className={styles.shortRow}>
                    <span className={styles.shortUrl}>{buildShortUrl(link.code)}</span>
                    <button
                      type="button"
                      className={styles.copy}
                      onClick={() => void copyShortUrl(link.code)}
                    >
                      Copy
                    </button>
                    <Link
                      className={styles.stats}
                      to={`/dashboard/${link.id}`}
                      state={{ link }}
                    >
                      Stats
                    </Link>
                    <button
                      type="button"
                      className={styles.delete}
                      disabled={isDeleting}
                      onClick={() => void handleDelete(link.id)}
                    >
                      {isDeleting ? 'Deleting...' : 'Delete'}
                    </button>
                    <span
                      className={`${styles.status} ${
                        active ? styles.statusActive : styles.statusExpired
                      }`}
                    >
                      {active ? 'Active' : 'Expired'}
                    </span>
                  </div>
                </div>
                <div className={styles.details}>
                  <span>Created: {formatDate(link.created_at)}</span>
                  <span>Expires: {formatDate(link.expires_at)}</span>
                  <span>Clicks: {link.click_count}</span>
                </div>
              </li>
            )
          })}
        </ul>
      ) : null}
    </div>
  )
}
