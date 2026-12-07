import { useCallback, useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import { getLinks } from '../../api/urls'
import { getErrorMessage } from '../../api/client'
import type { Link as ShortLink } from '../../api/types'
import { buildShortUrl } from '../../lib/shortUrl'
import { formatDate, isLinkActive } from '../../lib/linkStatus'
import styles from './LinksList.module.css'

type LinksListProps = {
  refreshKey?: number
}

type LinkFilter = 'all' | 'active'

export function LinksList({ refreshKey = 0 }: LinksListProps) {
  const [links, setLinks] = useState<ShortLink[]>([])
  const [total, setTotal] = useState(0)
  const [isLoading, setIsLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [filter, setFilter] = useState<LinkFilter>('all')
  const requestId = useRef(0)

  const loadLinks = useCallback(async () => {
    const id = ++requestId.current
    setIsLoading(true)
    setError(null)

    try {
      const { data } = await getLinks({
        // This branch's GET /urls/all reads a JSON body.
        // null = all links; false = not expired. true would be expired only.
        active: filter === 'active' ? false : null,
        query: {
          page: 1,
          per_page: 50,
          order: 'Descending',
        },
      })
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

  useEffect(() => {
    void loadLinks()
  }, [loadLinks, refreshKey])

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
        </div>
        <p className={styles.meta}>
          {total} link{total === 1 ? '' : 's'}
        </p>
      </div>

      {isLoading ? <p className={styles.state}>Loading links...</p> : null}
      {!isLoading && error ? <p className={styles.state}>{error}</p> : null}
      {!isLoading && !error && links.length === 0 ? (
        <p className={styles.state}>
          {filter === 'active'
            ? 'No active links.'
            : 'No links yet. Create your first short URL above.'}
        </p>
      ) : null}

      {!isLoading && !error && links.length > 0 ? (
        <ul className={styles.list}>
          {links.map((link) => {
            const active = isLinkActive(link)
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
