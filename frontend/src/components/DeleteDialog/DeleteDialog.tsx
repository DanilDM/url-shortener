import { CloseIcon, TrashIcon } from '../Icons/Icons'
import styles from './DeleteDialog.module.css'

type DeleteDialogProps = {
  shortUrl: string
  originalUrl: string
  isDeleting: boolean
  onCancel: () => void
  onConfirm: () => void
}

export function DeleteDialog({
  shortUrl,
  originalUrl,
  isDeleting,
  onCancel,
  onConfirm,
}: DeleteDialogProps) {
  return (
    <div className={styles.overlay} role="presentation" onClick={onCancel}>
      <div
        className={styles.dialog}
        role="dialog"
        aria-modal="true"
        aria-labelledby="delete-title"
        onClick={(event) => event.stopPropagation()}
      >
        <button type="button" className={styles.close} onClick={onCancel} aria-label="Close">
          <CloseIcon />
        </button>
        <div className={styles.iconWrap}>
          <TrashIcon size={18} />
        </div>
        <h2 id="delete-title">Delete this link?</h2>
        <p className={styles.copy}>
          This short link will stop working. The link and its click count will be
          permanently deleted.
        </p>
        <div className={styles.preview}>
          <span className={styles.short}>{shortUrl}</span>
          <span className={styles.original} title={originalUrl}>
            {originalUrl}
          </span>
        </div>
        <p className={styles.note}>This action cannot be undone.</p>
        <div className={styles.actions}>
          <button type="button" className={styles.cancel} onClick={onCancel}>
            Cancel
          </button>
          <button
            type="button"
            className={styles.confirm}
            onClick={onConfirm}
            disabled={isDeleting}
          >
            {isDeleting ? 'Deleting...' : 'Delete link'}
          </button>
        </div>
      </div>
    </div>
  )
}
