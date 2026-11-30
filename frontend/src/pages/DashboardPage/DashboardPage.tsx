import { useState } from 'react'
import { CreateLinkForm } from '../../components/CreateLinkForm/CreateLinkForm'
import { DashboardHeader } from '../../components/DashboardHeader/DashboardHeader'
import { LinksList } from '../../components/LinksList/LinksList'
import styles from './DashboardPage.module.css'

export function DashboardPage() {
  const [refreshKey, setRefreshKey] = useState(0)

  return (
    <div className={styles.page}>
      <DashboardHeader />
      <main className={styles.main}>
        <section className={styles.section}>
          <h1>Create short link</h1>
          <CreateLinkForm onCreated={() => setRefreshKey((value) => value + 1)} />
        </section>
        <section className={styles.section}>
          <h2>Your links</h2>
          <LinksList refreshKey={refreshKey} />
        </section>
      </main>
    </div>
  )
}
