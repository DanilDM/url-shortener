import { useCallback, useEffect, useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import { deleteLink, getLinks } from '../../api/urls'
import { getErrorMessage } from '../../api/client'
import type { Link as ShortLink, LinksListQuery } from '../../api/types'
import { buildShortUrl } from '../../lib/shortUrl'
import { formatDate, isLinkActive } from '../../lib/linkStatus'
import { Banner } from '../Banner/Banner'
import { DeleteDialog } from '../DeleteDialog/DeleteDialog'
import {
  ArrowUpRightIcon,
  CheckIcon,
  CopyIcon,
  LinkIcon,
} from '../Icons/Icons'
import styles from './LinksList.module.css'

type LinksListProps = {
  refreshKey?: number
}

type LinkFilter = 'all' | 'active' | 'expired'

function listQuery(filter: LinkFilter, page: number): LinksListQuery {
  const query: LinksListQuery = {
    page,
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
  const [page, setPage] = useState(1)
  const [totalPages, setTotalPages] = useState(1)
  const [isLoading, setIsLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [filter, setFilter] = useState<LinkFilter>('all')
  const [deletingId, setDeletingId] = useState<string | null>(null)
  const [pendingDelete, setPendingDelete] = useState<ShortLink | null>(null)
  const [copiedId, setCopiedId] = useState<string | null>(null)
  const [copyBanner, setCopyBanner] = useState<string | null>(null)
  const requestId = useRef(0)

  const loadLinks = useCallback(async () => {
    const id = ++requestId.current
    setIsLoading(true)
    setError(null)

    try {
      const { data } = await getLinks(listQuery(filter, page))
      if (id !== requestId.current) return
      setLinks(data.data)
      setTotal(data.total)
      setTotalPages(Math.max(1, data.total_pages))
    } catch (err) {
      if (id !== requestId.current) return
      const message = getErrorMessage(err, 'Could not load links')
      setError(message)
      setLinks([])
      setTotal(0)
    } finally {
      if (id === requestId.current) setIsLoading(false)
    }
  }, [filter, page])

  const copyShortUrl = async (link: ShortLink) => {
    try {
      await navigator.clipboard.writeText(buildShortUrl(link.code))
      setCopiedId(link.id)
      setCopyBanner('Link copied')
      window.setTimeout(() => {
        setCopiedId((current) => (current === link.id ? null : current))
        setCopyBanner(null)
      }, 2000)
    } catch {
      setCopyBanner(null)
      setError('Could not copy link')
    }
  }

  const confirmDelete = async () => {
    if (!pendingDelete) return
    setDeletingId(pendingDelete.id)
    try {
      await deleteLink(pendingDelete.id)
      setPendingDelete(null)
      await loadLinks()
    } catch (err) {
      setError(getErrorMessage(err, 'Could not delete link'))
    } finally {
      setDeletingId(null)
    }
  }

  useEffect(() => {
    void loadLinks()
  }, [loadLinks, refreshKey])

  const emptyMessage =
    filter === 'active'
      ? 'No active links yet.'
      : filter === 'expired'
        ? 'No expired links yet.'
        : 'No links yet. Paste a long URL into the form above and select Shorten to create your first one.'

  return (
    <section className={styles.section}>
      <div className={styles.toolbar}>
        <div className={styles.heading}>
          <h2>Your links</h2>
          <span className={styles.count}>{total}</span>
        </div>
        <div className={styles.filters} role="group" aria-label="Filter links">
          <button
            type="button"
            className={filter === 'all' ? styles.filterSelected : styles.filter}
            aria-pressed={filter === 'all'}
            onClick={() => {
              setFilter('all')
              setPage(1)
            }}
          >
            All links
          </button>
          <button
            type="button"
            className={filter === 'active' ? styles.filterSelected : styles.filter}
            aria-pressed={filter === 'active'}
            onClick={() => {
              setFilter('active')
              setPage(1)
            }}
          >
            Active only
          </button>
          <button
            type="button"
            className={filter === 'expired' ? styles.filterSelected : styles.filter}
            aria-pressed={filter === 'expired'}
            onClick={() => {
              setFilter('expired')
              setPage(1)
            }}
          >
            Expired
          </button>
        </div>
      </div>

      {copyBanner ? <Banner tone="success">{copyBanner}</Banner> : null}
      {isLoading ? <p className={styles.state}>Loading links...</p> : null}
      {!isLoading && error ? <Banner tone="error">{error}</Banner> : null}

      {!isLoading && !error && links.length === 0 ? (
        <div className={styles.empty}>
          <span className={styles.emptyIcon}>
            <LinkIcon size={22} />
          </span>
          <h3>Your first link starts here.</h3>
          <p>{emptyMessage}</p>
          {filter === 'all' ? (
            <button
              type="button"
              className={styles.emptyAction}
              onClick={() => document.getElementById('original-url')?.focus()}
            >
              <ArrowUpRightIcon size={14} />
              Start with an original URL
            </button>
          ) : null}
        </div>
      ) : null}

      {!isLoading && !error && links.length > 0 ? (
        <>
          <div className={styles.tableWrap}>
            <table className={styles.table}>
              <thead>
                <tr>
                  <th>Original URL</th>
                  <th>Short URL</th>
                  <th>Created</th>
                  <th>Expires</th>
                  <th>Clicks</th>
                  <th>Status</th>
                  <th>Actions</th>
                </tr>
              </thead>
              <tbody>
                {links.map((link) => {
                  const active = isLinkActive(link)
                  const shortUrl = buildShortUrl(link.code)
                  return (
                    <tr key={link.id}>
                      <td className={styles.original} title={link.original_url}>
                        {link.original_url}
                      </td>
                      <td>
                        <div className={styles.shortCell}>
                          <a href={shortUrl} target="_blank" rel="noreferrer">
                            {shortUrl}
                          </a>
                          <button
                            type="button"
                            className={styles.iconBtn}
                            aria-label="Copy short URL"
                            onClick={() => void copyShortUrl(link)}
                          >
                            {copiedId === link.id ? <CheckIcon size={15} /> : <CopyIcon size={15} />}
                          </button>
                        </div>
                      </td>
                      <td>{formatDate(link.created_at)}</td>
                      <td>{formatDate(link.expires_at)}</td>
                      <td className={styles.clicks}>{link.click_count}</td>
                      <td>
                        <span
                          className={`${styles.status} ${
                            active ? styles.statusActive : styles.statusExpired
                          }`}
                        >
                          {active ? 'Active' : 'Expired'}
                        </span>
                      </td>
                      <td>
                        <div className={styles.actions}>
                          <Link
                            className={styles.stats}
                            to={`/dashboard/${link.id}`}
                            state={{ link }}
                          >
                            <ArrowUpRightIcon size={14} />
                            Stats
                          </Link>
                          <button
                            type="button"
                            className={styles.delete}
                            onClick={() => setPendingDelete(link)}
                          >
                            Delete
                          </button>
                        </div>
                      </td>
                    </tr>
                  )
                })}
              </tbody>
            </table>
          </div>

          <ul className={styles.cards}>
            {links.map((link) => {
              const active = isLinkActive(link)
              const shortUrl = buildShortUrl(link.code)
              return (
                <li key={link.id} className={styles.card}>
                  <p className={styles.original} title={link.original_url}>
                    {link.original_url}
                  </p>
                  <div className={styles.shortCell}>
                    <a href={shortUrl} target="_blank" rel="noreferrer">
                      {shortUrl}
                    </a>
                    <button
                      type="button"
                      className={styles.iconBtn}
                      aria-label="Copy short URL"
                      onClick={() => void copyShortUrl(link)}
                    >
                      {copiedId === link.id ? <CheckIcon size={15} /> : <CopyIcon size={15} />}
                    </button>
                  </div>
                  <div className={styles.cardMeta}>
                    <span>Created {formatDate(link.created_at)}</span>
                    <span>Expires {formatDate(link.expires_at)}</span>
                    <span>{link.click_count} clicks</span>
                    <span
                      className={`${styles.status} ${
                        active ? styles.statusActive : styles.statusExpired
                      }`}
                    >
                      {active ? 'Active' : 'Expired'}
                    </span>
                  </div>
                  <div className={styles.actions}>
                    <Link
                      className={styles.stats}
                      to={`/dashboard/${link.id}`}
                      state={{ link }}
                    >
                      <ArrowUpRightIcon size={14} />
                      Stats
                    </Link>
                    <button
                      type="button"
                      className={styles.delete}
                      onClick={() => setPendingDelete(link)}
                    >
                      Delete
                    </button>
                  </div>
                </li>
              )
            })}
          </ul>
        </>
      ) : null}

      {totalPages > 1 ? (
        <div className={styles.pager}>
          <button
            type="button"
            disabled={page <= 1}
            onClick={() => setPage((value) => Math.max(1, value - 1))}
          >
            Previous
          </button>
          <span>
            Page {page} of {totalPages}
          </span>
          <button
            type="button"
            disabled={page >= totalPages}
            onClick={() => setPage((value) => value + 1)}
          >
            Next
          </button>
        </div>
      ) : null}

      {pendingDelete ? (
        <DeleteDialog
          shortUrl={buildShortUrl(pendingDelete.code)}
          originalUrl={pendingDelete.original_url}
          isDeleting={deletingId === pendingDelete.id}
          onCancel={() => setPendingDelete(null)}
          onConfirm={() => void confirmDelete()}
        />
      ) : null}
    </section>
  )
}
