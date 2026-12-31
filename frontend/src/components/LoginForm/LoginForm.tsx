import { zodResolver } from '@hookform/resolvers/zod'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { Link, useNavigate } from 'react-router-dom'
import { login } from '../../api/auth'
import { getErrorMessage } from '../../api/client'
import { loginSchema, type LoginFormValues } from '../../lib/validation'
import { useAuthStore } from '../../store/authStore'
import { Banner } from '../Banner/Banner'
import { AlertIcon } from '../Icons/Icons'
import { PasswordField } from '../PasswordField/PasswordField'
import styles from '../../pages/AuthPage/AuthPage.module.css'

export function LoginForm() {
  const navigate = useNavigate()
  const setSession = useAuthStore((state) => state.setSession)
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    formState: { errors, isSubmitting },
  } = useForm<LoginFormValues>({
    resolver: zodResolver(loginSchema),
    defaultValues: {
      username: '',
      password: '',
    },
  })

  const onSubmit = handleSubmit(async (values) => {
    setFormError(null)
    try {
      const { data } = await login(values.username, values.password)
      setSession(data.access_token, data.user)
      navigate('/dashboard', { replace: true })
    } catch (error) {
      setFormError(getErrorMessage(error, "Couldn't sign in"))
    }
  })

  return (
    <form className={styles.form} onSubmit={onSubmit} noValidate>
      <h1>Good to see you.</h1>
      <p className={styles.subhead}>Sign in to create, track, and manage your links.</p>

      {formError ? <Banner tone="error">Couldn&apos;t sign in</Banner> : null}

      <label>
        Username
        <span className={styles.inputWrap}>
          <input
            type="text"
            autoComplete="username"
            placeholder="Enter your username"
            aria-invalid={Boolean(errors.username)}
            {...register('username')}
          />
          {errors.username ? (
            <span className={styles.inputIcon}>
              <AlertIcon size={16} />
            </span>
          ) : null}
        </span>
        {errors.username ? (
          <span className={styles.fieldError}>{errors.username.message}</span>
        ) : null}
      </label>

      <label>
        Password
        <PasswordField
          autoComplete="current-password"
          placeholder="Enter your password"
          aria-invalid={Boolean(errors.password)}
          {...register('password')}
        />
        {errors.password ? (
          <span className={styles.fieldError}>{errors.password.message}</span>
        ) : null}
      </label>

      <button type="submit" disabled={isSubmitting}>
        {isSubmitting ? 'Signing in...' : 'Sign in'}
      </button>

      <p className={styles.hint}>
        New here? <Link to="/auth/register">Sign up</Link>
      </p>
    </form>
  )
}
