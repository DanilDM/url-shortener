import { useState } from 'react'
import { CreateLinkForm } from '../../components/CreateLinkForm/CreateLinkForm'
import { DashboardHeader } from '../../components/DashboardHeader/DashboardHeader'
import { LinksList } from '../../components/LinksList/LinksList'
import { formatLongDate } from '../../lib/linkStatus'
import styles from './DashboardPage.module.css'

export function DashboardPage() {
  const [refreshKey, setRefreshKey] = useState(0)

  return (
    <div className={styles.page}>
      <DashboardHeader />
      <main className={styles.main}>
        <section className={styles.intro}>
          <div>
            <p className={styles.eyebrow}>Your workspace</p>
            <h1>Good links live here.</h1>
            <p className={styles.lead}>Create a short link. Keep the bigger picture.</p>
          </div>
          <p className={styles.date}>{formatLongDate()}</p>
        </section>

        <section className={styles.card}>
          <CreateLinkForm onCreated={() => setRefreshKey((value) => value + 1)} />
        </section>

        <LinksList refreshKey={refreshKey} />

        <p className={styles.footer}>Short links open for everyone. Your workspace stays yours.</p>
      </main>
    </div>
  )
}
