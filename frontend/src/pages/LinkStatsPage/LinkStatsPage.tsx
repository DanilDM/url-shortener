import { useEffect, useState } from 'react'
import { Link as RouterLink, useLocation, useParams } from 'react-router-dom'
import { getLinks, getLinkStats } from '../../api/urls'
import { getErrorMessage } from '../../api/client'
import type { Link } from '../../api/types'
import { Banner } from '../../components/Banner/Banner'
import { DashboardHeader } from '../../components/DashboardHeader/DashboardHeader'
import { ArrowLeftIcon, CopyIcon, CursorIcon, InfoIcon } from '../../components/Icons/Icons'
import { formatDate, isLinkActive } from '../../lib/linkStatus'
import { buildShortUrl } from '../../lib/shortUrl'
import styles from './LinkStatsPage.module.css'

type StatsLocationState = {
  link?: Link
}

async function findLinkById(id: string) {
  let page = 1
  while (page <= 20) {
    const { data } = await getLinks({
      page,
      per_page: 100,
      order: 'Descending',
    })
    const found = data.data.find((item) => item.id === id)
    if (found) return found
    if (page >= data.total_pages) return undefined
    page += 1
  }
  return undefined
}

export function LinkStatsPage() {
  const { id } = useParams<{ id: string }>()
  const location = useLocation()
  const stateLink = (location.state as StatsLocationState | null)?.link
  const [link, setLink] = useState<Link | undefined>(
    stateLink && stateLink.id === id ? stateLink : undefined,
  )

  const [clicks, setClicks] = useState<number | null>(null)
  const [isLoading, setIsLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [copyBanner, setCopyBanner] = useState<string | null>(null)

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

    const knownLink = stateLink && stateLink.id === id ? stateLink : undefined

    Promise.all([
      getLinkStats(id),
      knownLink ? Promise.resolve(knownLink) : findLinkById(id),
    ])
      .then(([statsResponse, found]) => {
        if (cancelled) return
        if (typeof statsResponse.data !== 'number') {
          setClicks(null)
          setError('Could not load link stats')
          return
        }
        setClicks(statsResponse.data)
        if (found) setLink(found)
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
  const active = link ? isLinkActive(link) : false

  const handleCopy = async () => {
    if (!shortUrl) return
    try {
      await navigator.clipboard.writeText(shortUrl)
      setCopyBanner('Link copied')
      window.setTimeout(() => setCopyBanner(null), 2000)
    } catch {
      setError('Could not copy link')
    }
  }

  const footnote = !link
    ? 'Click totals stay available even if the original details need a refresh.'
    : active
      ? link.expires_at
        ? `This link is active. Anyone with the short URL can open its destination until ${formatDate(link.expires_at)}.`
        : 'This link is active. Anyone with the short URL can open its destination.'
      : 'This link has expired. The short URL no longer opens its destination.'

  return (
    <div className={styles.page}>
      <DashboardHeader />
      <main className={styles.main}>
        <RouterLink to="/dashboard" className={styles.back}>
          <ArrowLeftIcon size={14} />
          Back to Dashboard
        </RouterLink>

        <section className={styles.intro}>
          <p className={styles.eyebrow}>Link statistics</p>
          <h1>A closer look.</h1>
          <p className={styles.lead}>One link. Its details. Every click counted.</p>
        </section>

        {copyBanner ? <Banner tone="success">{copyBanner}</Banner> : null}
        {isLoading ? <p className={styles.meta}>Loading statistics...</p> : null}
        {!isLoading && error ? <Banner tone="error">{error}</Banner> : null}

        {!isLoading && !error ? (
          <div className={styles.grid}>
            <aside className={styles.clicksCard}>
              <div className={styles.clicksHead}>
                <span>Total clicks</span>
                <CursorIcon size={18} />
              </div>
              <p className={styles.clicks}>{clicks ?? 0}</p>
              <p className={styles.clicksNote}>
                Total times this short link has been opened.
              </p>
            </aside>

            <section className={styles.detailsCard}>
              <div className={styles.detailsHead}>
                <h2>Link details</h2>
                {link ? (
                  <span
                    className={`${styles.status} ${
                      active ? styles.statusActive : styles.statusExpired
                    }`}
                  >
                    {active ? 'Active' : 'Expired'}
                  </span>
                ) : null}
              </div>

              {shortUrl ? (
                <div className={styles.block}>
                  <p className={styles.label}>Short URL</p>
                  <div className={styles.shortRow}>
                    <a href={shortUrl} target="_blank" rel="noreferrer">
                      {shortUrl}
                    </a>
                    <button type="button" className={styles.copy} onClick={() => void handleCopy()}>
                      <CopyIcon size={15} />
                      Copy link
                    </button>
                  </div>
                </div>
              ) : null}

              {link ? (
                <>
                  <div className={styles.block}>
                    <p className={styles.label}>Original URL</p>
                    <p className={styles.original}>{link.original_url}</p>
                  </div>
                  <div className={styles.dates}>
                    <div>
                      <p className={styles.label}>Created</p>
                      <p>{formatDate(link.created_at)}</p>
                    </div>
                    <div>
                      <p className={styles.label}>Expires</p>
                      <p>{formatDate(link.expires_at)}</p>
                    </div>
                  </div>
                </>
              ) : (
                <p className={styles.meta}>
                  Link details are unavailable. The click count is still shown.
                </p>
              )}
            </section>
          </div>
        ) : null}

        <p className={styles.footnote}>
          <InfoIcon size={15} />
          {footnote}
        </p>
        <p className={styles.footer}>Short links open for everyone. Your workspace stays yours.</p>
      </main>
    </div>
  )
}
