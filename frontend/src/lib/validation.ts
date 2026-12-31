import { z } from 'zod'

export const passwordChecks = {
  length: (value: string) => value.length >= 8,
  cases: (value: string) => /[a-z]/.test(value) && /[A-Z]/.test(value),
  digit: (value: string) => /[0-9]/.test(value),
}

const passwordSchema = z
  .string()
  .min(1, 'Password is required.')
  .min(8, 'Password must be at least 8 characters.')
  .regex(/[0-9]/, 'Password must contain a digit.')
  .regex(/[a-z]/, 'Password must contain a lowercase letter.')
  .regex(/[A-Z]/, 'Password must contain an uppercase letter.')

export const loginSchema = z.object({
  username: z.string().min(1, 'Username is required.'),
  password: z.string().min(1, 'Password is required.'),
})

export const registerSchema = z
  .object({
    username: z.string().min(1, 'Username is required.'),
    password: passwordSchema,
    repeatPassword: z.string().min(1, 'Repeat password is required.'),
  })
  .refine((values) => values.password === values.repeatPassword, {
    message: 'Passwords do not match.',
    path: ['repeatPassword'],
  })

export const createLinkSchema = z.object({
  url: z
    .string()
    .min(1, 'Enter a valid URL starting with https:// or http://.')
    .trim()
    .url('Enter a valid URL starting with https:// or http://.')
    .refine((value) => {
      try {
        const parsed = new URL(value)
        return parsed.protocol === 'http:' || parsed.protocol === 'https:'
      } catch {
        return false
      }
    }, 'Enter a valid URL starting with https:// or http://.')
    .refine((value) => value.length <= 512, 'URL must be at most 512 characters.'),
  expiresAt: z
    .string()
    .optional()
    .refine((value) => {
      if (!value) return true
      const date = new Date(value)
      return !Number.isNaN(date.getTime()) && date.getTime() > Date.now()
    }, 'Expiration must be in the future.'),
})

export type LoginFormValues = z.infer<typeof loginSchema>
export type RegisterFormValues = z.infer<typeof registerSchema>
export type CreateLinkFormValues = z.infer<typeof createLinkSchema>
