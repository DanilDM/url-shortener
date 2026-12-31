import { Link } from 'react-router-dom'
import { BrandMark } from '../../components/BrandMark/BrandMark'
import {
  ArrowRightIcon,
  ArrowUpRightIcon,
  CursorIcon,
  LinkIcon,
  ListIcon,
} from '../../components/Icons/Icons'
import { buildShortUrl } from '../../lib/shortUrl'
import { useAuthStore } from '../../store/authStore'
import styles from './LandingPage.module.css'

const features = [
  {
    icon: LinkIcon,
    number: '01',
    title: 'Less length. More clarity.',
    text: 'Create a short link for any long URL. Easy to copy, simple to share, and ready to go.',
  },
  {
    icon: CursorIcon,
    number: '02',
    title: 'Every click counts.',
    text: 'See the total clicks for each link. A straightforward number, without the noise.',
  },
  {
    icon: ListIcon,
    number: '03',
    title: 'A home for every link.',
    text: 'Keep active and expired links in view. Check their details or delete what you no longer need.',
  },
]

export function LandingPage() {
  const token = useAuthStore((state) => state.token)
  const isLoggedIn = Boolean(token)
  const previewShortUrl = buildShortUrl('k7mQ2x')

  return (
    <div className={styles.page}>
      <header className={styles.header}>
        <div className={styles.headerInner}>
          <Link to="/" className={styles.logo}>
            <BrandMark />
          </Link>
          <nav className={styles.nav}>
            {isLoggedIn ? (
              <Link to="/dashboard" className={styles.outlineBtn}>
                Dashboard
              </Link>
            ) : (
              <>
                <Link to="/auth/login" className={styles.signIn}>
                  Sign in
                </Link>
                <Link to="/auth/register" className={styles.outlineBtn}>
                  Sign up
                </Link>
              </>
            )}
          </nav>
        </div>
      </header>

      <main>
        <section className={styles.hero}>
          <div className={styles.heroCopy}>
            <p className={styles.eyebrow}>
              <span className={styles.dot} />
              The shorter way to share
            </p>
            <h1>
              Long links.
              <br />
              Made short.
            </h1>
            <p className={styles.lead}>
              Turn long URLs into short, shareable links. Track every click and
              manage your links in one clear workspace.
            </p>
            <Link
              to={isLoggedIn ? '/dashboard' : '/auth/register'}
              className={styles.cta}
            >
              <ArrowUpRightIcon size={16} />
              {isLoggedIn ? 'Open dashboard' : 'Get started'}
            </Link>
            <p className={styles.note}>
              {isLoggedIn
                ? 'Your workspace is ready when you are.'
                : 'Create an account to shorten your first link.'}
            </p>
          </div>

          <aside className={styles.preview} aria-hidden="true">
            <div className={styles.previewLong}>
              <p className={styles.previewLabel}>A little too long</p>
              <p>https://example.com/ideas/a-better-way-to-share-your-next-big-idea</p>
            </div>
            <div className={styles.previewArrow}>
              <ArrowRightIcon size={16} />
            </div>
            <div className={styles.previewShort}>
              <p className={styles.previewLabelLight}>Just right</p>
              <div className={styles.previewShortRow}>
                <span>{previewShortUrl}</span>
                <ArrowUpRightIcon size={16} />
              </div>
            </div>
            <p className={styles.previewCaption}>Same destination. Less to carry.</p>
          </aside>
        </section>

        <div className={styles.featuresBand}>
        <section className={styles.features}>
          <div className={styles.featuresHead}>
            <h2>
              Everything you need.
              <br />
              Nothing in the way.
            </h2>
            <p className={styles.featuresKicker}>Small tool. Real utility.</p>
          </div>
          <ul className={styles.featureGrid}>
            {features.map((feature) => {
              const Icon = feature.icon
              return (
                <li key={feature.number} className={styles.featureCard}>
                  <div className={styles.featureTop}>
                    <span className={styles.featureIcon}>
                      <Icon size={18} />
                    </span>
                    <span className={styles.featureNum}>{feature.number}</span>
                  </div>
                  <h3>{feature.title}</h3>
                  <p>{feature.text}</p>
                </li>
              )
            })}
          </ul>
        </section>
        </div>
      </main>
    </div>
  )
}
