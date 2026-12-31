import { useState, type InputHTMLAttributes } from 'react'
import { EyeIcon, EyeOffIcon } from '../Icons/Icons'
import styles from './PasswordField.module.css'

type PasswordFieldProps = InputHTMLAttributes<HTMLInputElement>

export function PasswordField({ className, ...props }: PasswordFieldProps) {
  const [visible, setVisible] = useState(false)

  return (
    <div className={styles.wrap}>
      <input
        {...props}
        className={className}
        type={visible ? 'text' : 'password'}
      />
      <button
        type="button"
        className={styles.toggle}
        onClick={() => setVisible((value) => !value)}
        aria-label={visible ? 'Hide password' : 'Show password'}
      >
        {visible ? <EyeIcon /> : <EyeOffIcon />}
      </button>
    </div>
  )
}
