export type User = {
  id: string
  username: string
}

export type LoginResponse = {
  access_token: string
  token_type: string
  expires_in: number
  user: User
}

export type ApiErrorBody = {
  error: string
}

export type CreateLinkRequest = {
  url: string
  expires_at?: string
}

export type Link = {
  id: string
  code: string
  original_url: string
  created_at: string
  expires_at: string | null
  click_count: number
  last_clicked_at: string | null
}

/** Backend create response is the same Link shape. */
export type CreateLinkResponse = Link

export type SortOrder = 'Ascending' | 'Descending'

export type LinksListQuery = {
  page: number
  per_page: number
  order: SortOrder
  /**
   * Omit for every link.
   * true = not expired. false = expired.
   */
  active?: boolean
}

export type PaginatedLinks = {
  data: Link[]
  page: number
  per_page: number
  total: number
  total_pages: number
}
