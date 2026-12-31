import { useState } from 'react'
import { Link, useNavigate } from 'react-router-dom'
import { BrandMark } from '../BrandMark/BrandMark'
import { LogoutIcon } from '../Icons/Icons'
import { initialsFromUsername } from '../../lib/linkStatus'
import { useAuthStore } from '../../store/authStore'
import styles from './DashboardHeader.module.css'

export function DashboardHeader() {
  const username = useAuthStore((state) => state.user?.username) ?? 'User'
  const logout = useAuthStore((state) => state.logout)
  const navigate = useNavigate()
  const [error, setError] = useState(false)

  const handleLogout = async () => {
    try {
      await logout()
      navigate('/', { replace: true })
    } catch {
      setError(true)
      navigate('/', { replace: true })
    }
  }

  return (
    <header className={styles.header}>
      <div className={styles.inner}>
        <Link to="/" className={styles.logo}>
          <BrandMark />
        </Link>
        <div className={styles.actions}>
          <span className={styles.avatar} aria-hidden="true">
            {initialsFromUsername(username)}
          </span>
          <span className={styles.username}>{username}</span>
          <button type="button" className={styles.logout} onClick={() => void handleLogout()}>
            Log out
            <LogoutIcon size={16} />
          </button>
        </div>
      </div>
      {error ? <p className={styles.error}>Could not log out</p> : null}
    </header>
  )
}
