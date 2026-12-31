import { AlertIcon, CheckIcon } from '../Icons/Icons'
import styles from './Banner.module.css'

type BannerProps = {
  tone: 'error' | 'success'
  children: string
}

export function Banner({ tone, children }: BannerProps) {
  return (
    <div className={`${styles.banner} ${styles[tone]}`} role="status">
      <span className={styles.icon}>
        {tone === 'error' ? <AlertIcon size={16} /> : <CheckIcon size={16} />}
      </span>
      <span>{children}</span>
    </div>
  )
}
