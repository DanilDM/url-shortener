import { zodResolver } from '@hookform/resolvers/zod'
import { useState } from 'react'
import { useForm } from 'react-hook-form'
import { Link, useNavigate } from 'react-router-dom'
import { register as registerUser } from '../../api/auth'
import { getErrorMessage } from '../../api/client'
import {
  passwordChecks,
  registerSchema,
  type RegisterFormValues,
} from '../../lib/validation'
import { Banner } from '../Banner/Banner'
import { CheckIcon } from '../Icons/Icons'
import { PasswordField } from '../PasswordField/PasswordField'
import styles from '../../pages/AuthPage/AuthPage.module.css'

export function RegisterForm() {
  const navigate = useNavigate()
  const [formError, setFormError] = useState<string | null>(null)
  const {
    register,
    handleSubmit,
    watch,
    formState: { errors, isSubmitting, isSubmitted },
  } = useForm<RegisterFormValues>({
    resolver: zodResolver(registerSchema),
    defaultValues: {
      username: '',
      password: '',
      repeatPassword: '',
    },
  })

  const password = watch('password')
  const checks = [
    { label: 'At least 8 characters', ok: passwordChecks.length(password) },
    { label: 'An uppercase and a lowercase letter', ok: passwordChecks.cases(password) },
    { label: 'At least one digit', ok: passwordChecks.digit(password) },
  ]

  const onSubmit = handleSubmit(async (values) => {
    setFormError(null)
    try {
      await registerUser(values.username, values.password)
      navigate('/auth/login', { replace: true })
    } catch (error) {
      setFormError(getErrorMessage(error, "Couldn't create your account"))
    }
  })

  return (
    <form className={styles.form} onSubmit={onSubmit} noValidate>
      <h1>Your links start here.</h1>
      <p className={styles.subhead}>Create an account to make long links a little simpler.</p>

      {formError ? <Banner tone="error">{formError}</Banner> : null}

      <label>
        Username
        <input
          type="text"
          autoComplete="username"
          placeholder="Choose a username"
          aria-invalid={Boolean(errors.username)}
          {...register('username')}
        />
        {errors.username ? (
          <span className={styles.fieldError}>{errors.username.message}</span>
        ) : null}
      </label>

      <label>
        Password
        <PasswordField
          autoComplete="new-password"
          placeholder="Create a password"
          aria-invalid={Boolean(errors.password)}
          {...register('password')}
        />
      </label>

      <ul className={styles.checks}>
        {checks.map((check) => {
          const state = check.ok
            ? styles.checkOk
            : isSubmitted || password
              ? styles.checkBad
              : styles.check
          return (
            <li key={check.label} className={state}>
              {check.ok || !(isSubmitted || password) ? <CheckIcon size={14} /> : '×'}
              {check.label}
            </li>
          )
        })}
      </ul>
      {errors.password && !password ? (
        <span className={styles.fieldError}>{errors.password.message}</span>
      ) : null}

      <label>
        Repeat password
        <PasswordField
          autoComplete="new-password"
          placeholder="Enter your password again"
          aria-invalid={Boolean(errors.repeatPassword)}
          {...register('repeatPassword')}
        />
        {errors.repeatPassword ? (
          <span className={styles.fieldError}>{errors.repeatPassword.message}</span>
        ) : null}
      </label>

      <button type="submit" disabled={isSubmitting}>
        {isSubmitting ? 'Signing up...' : 'Sign up'}
      </button>

      <p className={styles.footNote}>
        Once your account is created, sign in to get started.
      </p>
      <p className={styles.hint}>
        Already have an account? <Link to="/auth/login">Sign in</Link>
      </p>
    </form>
  )
}
