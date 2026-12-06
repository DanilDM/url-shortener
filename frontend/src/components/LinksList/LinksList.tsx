import { useCallback, useEffect, useState } from 'react'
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

export function LinksList({ refreshKey = 0 }: LinksListProps) {
  const [links, setLinks] = useState<ShortLink[]>([])
  const [total, setTotal] = useState(0)
  const [isLoading, setIsLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)

  const loadLinks = useCallback(async () => {
    setIsLoading(true)
    setError(null)

    try {
      const { data } = await getLinks({
        active: null,
        query: {
          page: 1,
          per_page: 50,
          order: 'Descending',
        },
      })
      setLinks(data.data)
      setTotal(data.total)
    } catch (err) {
      const message = getErrorMessage(err, 'Could not load links')
      setError(message)
      setLinks([])
      setTotal(0)
      toast.error(message)
    } finally {
      setIsLoading(false)
    }
  }, [])

  useEffect(() => {
    void loadLinks()
  }, [loadLinks, refreshKey])

  return (
    <div>
      <p className={styles.meta}>{total} link{total === 1 ? '' : 's'}</p>

      {isLoading ? <p className={styles.state}>Loading links...</p> : null}
      {!isLoading && error ? <p className={styles.state}>{error}</p> : null}
      {!isLoading && !error && links.length === 0 ? (
        <p className={styles.state}>No links yet. Create your first short URL above.</p>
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
