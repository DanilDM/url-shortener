import { useEffect, useState } from 'react'
import { Link as RouterLink, useLocation, useParams } from 'react-router-dom'
import { toast } from 'sonner'
import { getLinkStats } from '../../api/urls'
import { getErrorMessage } from '../../api/client'
import type { Link } from '../../api/types'
import { DashboardHeader } from '../../components/DashboardHeader/DashboardHeader'
import { formatDate, isLinkActive } from '../../lib/linkStatus'
import { buildShortUrl } from '../../lib/shortUrl'
import styles from './LinkStatsPage.module.css'

type StatsLocationState = {
  link?: Link
}

export function LinkStatsPage() {
  const { id } = useParams<{ id: string }>()
  const location = useLocation()
  const stateLink = (location.state as StatsLocationState | null)?.link
  const link = stateLink && stateLink.id === id ? stateLink : undefined

  const [clicks, setClicks] = useState<number | null>(null)
  const [isLoading, setIsLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    if (!id) {
      setError('Missing link id.')
      setClicks(null)
      setIsLoading(false)
      return
    }

    let cancelled = false
    setIsLoading(true)
    setError(null)

    getLinkStats(id)
      .then(({ data }) => {
        if (cancelled) return
        if (typeof data !== 'number') {
          setClicks(null)
          setError('Could not load link stats')
          return
        }
        setClicks(data)
      })
      .catch((err: unknown) => {
        if (cancelled) return
        setClicks(null)
        setError(getErrorMessage(err, 'Could not load link stats'))
      })
      .finally(() => {
        if (!cancelled) setIsLoading(false)
      })

    return () => {
      cancelled = true
    }
  }, [id])

  const shortUrl = link ? buildShortUrl(link.code) : null

  const handleCopy = async () => {
    if (!shortUrl) return
    try {
      await navigator.clipboard.writeText(shortUrl)
      toast.success('Copied to clipboard')
    } catch {
      toast.error('Could not copy link')
    }
  }

  return (
    <div className={styles.page}>
      <DashboardHeader />
      <main className={styles.main}>
        <RouterLink to="/dashboard" className={styles.back}>
          Back to Dashboard
        </RouterLink>
        <section className={styles.card}>
          <h1>Link statistics</h1>
          {shortUrl ? (
            <div className={styles.shortRow}>
              <span className={styles.shortUrl}>{shortUrl}</span>
              <button className={styles.copy} type="button" onClick={() => void handleCopy()}>
                Copy
              </button>
            </div>
          ) : null}
          {link ? (
            <div className={styles.details}>
              <p className={styles.original} title={link.original_url}>
                {link.original_url}
              </p>
              <p>Created: {formatDate(link.created_at)}</p>
              <p>Expires: {formatDate(link.expires_at)}</p>
              <p>Status: {isLinkActive(link) ? 'Active' : 'Expired'}</p>
            </div>
          ) : null}
          {isLoading ? <p className={styles.meta}>Loading statistics...</p> : null}
          {!isLoading && error ? <p className={styles.error}>{error}</p> : null}
          {!isLoading && !error && clicks !== null ? (
            <p className={styles.clicks}>
              <span className={styles.clicksLabel}>Clicks</span>
              {clicks}
            </p>
          ) : null}
        </section>
      </main>
    </div>
  )
}
