import { Link, Navigate, useParams } from 'react-router-dom'
import { BrandMark } from '../../components/BrandMark/BrandMark'
import { ArrowLeftIcon, ArrowUpRightIcon, LinkIcon } from '../../components/Icons/Icons'
import { LoginForm } from '../../components/LoginForm/LoginForm'
import { RegisterForm } from '../../components/RegisterForm/RegisterForm'
import { buildShortUrl } from '../../lib/shortUrl'
import { useAuthStore } from '../../store/authStore'
import styles from './AuthPage.module.css'

type AuthType = 'login' | 'register'

function isAuthType(value: string | undefined): value is AuthType {
  return value === 'login' || value === 'register'
}

export function AuthPage() {
  const { type } = useParams<{ type: string }>()
  const token = useAuthStore((state) => state.token)
  const isBootstrapping = useAuthStore((state) => state.isBootstrapping)

  if (!isAuthType(type)) {
    return <Navigate to="/auth/login" replace />
  }

  if (!isBootstrapping && token) {
    return <Navigate to="/dashboard" replace />
  }

  const isLogin = type === 'login'
  const previewShortUrl = buildShortUrl('k7mQ2x')

  return (
    <div className={styles.page}>
      <header className={styles.header}>
        <div className={styles.headerInner}>
          <Link to="/" className={styles.logo}>
            <BrandMark />
          </Link>
          <Link to="/" className={styles.home}>
            <ArrowLeftIcon size={14} />
            Home
          </Link>
        </div>
      </header>

      <main className={styles.main}>
        <aside className={styles.aside}>
          <p className={styles.asideEyebrow}>
            <span className={styles.dot} />
            Less link. More possibility.
          </p>
          <h2>
            Small links.
            <br />
            Clear impact.
          </h2>
          <p className={styles.asideLead}>
            A simple home for the links you share. Create a short URL, see its
            clicks, and keep everything in order.
          </p>
          <div className={styles.transform}>
            <div className={styles.longChip}>
              <LinkIcon size={14} />
              example.com/a-very-long-link-to-share
            </div>
            <div className={styles.down}>↓</div>
            <div className={styles.shortChip}>
              <span>{previewShortUrl}</span>
              <ArrowUpRightIcon size={16} />
            </div>
          </div>
          <p className={styles.asideFoot}>
            Short links open for everyone.
            <br />
            Your workspace stays yours.
          </p>
        </aside>

        <section className={styles.panel}>
          <div className={styles.card}>
            <div className={styles.tabs} role="tablist">
              <Link
                to="/auth/login"
                role="tab"
                aria-selected={isLogin}
                className={isLogin ? styles.tabActive : styles.tab}
              >
                Sign in
              </Link>
              <Link
                to="/auth/register"
                role="tab"
                aria-selected={!isLogin}
                className={!isLogin ? styles.tabActive : styles.tab}
              >
                Sign up
              </Link>
            </div>
            {isLogin ? <LoginForm /> : <RegisterForm />}
          </div>
          <p className={styles.tagline}>A little shorter. A lot easier to share.</p>
        </section>
      </main>
    </div>
  )
}
