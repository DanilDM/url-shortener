import { Link, useParams } from 'react-router-dom'
import { toast } from 'sonner'
import { DashboardHeader } from '../../components/DashboardHeader/DashboardHeader'
import { buildShortUrl } from '../../lib/shortUrl'
import styles from './LinkStatsPage.module.css'

export function LinkStatsPage() {
  const { shortCode } = useParams<{ shortCode: string }>()
  const shortUrl = shortCode ? buildShortUrl(shortCode) : null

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
        <Link to="/dashboard" className={styles.back}>
          Back to Dashboard
        </Link>
        <section className={styles.card}>
          <h1>Link statistics</h1>
          {shortUrl ? (
            <div className={styles.shortRow}>
              <span className={styles.shortUrl}>{shortUrl}</span>
              <button className={styles.copy} type="button" onClick={() => void handleCopy()}>
                Copy
              </button>
            </div>
          ) : (
            <p className={styles.meta}>Missing short code.</p>
          )}
          <p className={styles.placeholder}>
            Detailed link stats will appear here.
          </p>
        </section>
      </main>
    </div>
  )
}
