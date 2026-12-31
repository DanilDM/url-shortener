import { zodResolver } from '@hookform/resolvers/zod'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { createLink } from '../../api/urls'
import { getErrorMessage } from '../../api/client'
import type { CreateLinkResponse } from '../../api/types'
import { createLinkSchema, type CreateLinkFormValues } from '../../lib/validation'
import { Banner } from '../Banner/Banner'
import { ArrowRightIcon, LinkIcon } from '../Icons/Icons'
import styles from './CreateLinkForm.module.css'

function toIsoExpiresAt(value?: string) {
  if (!value) return undefined
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return undefined
  return date.toISOString()
}

type CreateLinkFormProps = {
  onCreated?: (link: CreateLinkResponse) => void
}

export function CreateLinkForm({ onCreated }: CreateLinkFormProps) {
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    reset,
    formState: { errors, isSubmitting },
  } = useForm<CreateLinkFormValues>({
    resolver: zodResolver(createLinkSchema),
    defaultValues: {
      url: '',
      expiresAt: '',
    },
  })

  const onSubmit = handleSubmit(async (values) => {
    setFormError(null)
    try {
      const payload = {
        url: values.url.trim(),
        ...(values.expiresAt
          ? { expires_at: toIsoExpiresAt(values.expiresAt) }
          : {}),
      }
      const { data } = await createLink(payload)
      reset({ url: '', expiresAt: '' })
      onCreated?.(data)
    } catch (error) {
      setFormError(getErrorMessage(error, "Couldn't shorten your link"))
    }
  })

  return (
    <form className={styles.form} onSubmit={onSubmit} noValidate>
      <div className={styles.titleRow}>
        <span className={styles.titleIcon}>
          <LinkIcon size={18} />
        </span>
        <h2>Make a new short link</h2>
      </div>

      {formError ? <Banner tone="error">Couldn&apos;t shorten your link</Banner> : null}

      <label className={styles.label} htmlFor="original-url">
        Original URL
      </label>
      <div className={styles.row}>
        <input
          id="original-url"
          className={styles.input}
          type="url"
          placeholder="https://example.com/your-long-link"
          aria-invalid={Boolean(errors.url)}
          {...register('url')}
        />
        <button className={styles.submit} type="submit" disabled={isSubmitting}>
          <ArrowRightIcon size={16} />
          {isSubmitting ? 'Shortening...' : 'Shorten'}
        </button>
      </div>
      {errors.url ? <span className={styles.fieldError}>{errors.url.message}</span> : null}

      <label className={styles.expiry}>
        Expires at (optional)
        <input className={styles.input} type="datetime-local" {...register('expiresAt')} />
        {errors.expiresAt ? (
          <span className={styles.fieldError}>{errors.expiresAt.message}</span>
        ) : null}
      </label>

      <p className={styles.helper}>Paste the full URL. We&apos;ll take care of the short version.</p>
    </form>
  )
}
