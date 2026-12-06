import { api } from './client'
import type {
  CreateLinkRequest,
  CreateLinkResponse,
  LinksListRequest,
  PaginatedLinks,
} from './types'

export function createLink(payload: CreateLinkRequest) {
  return api.post<CreateLinkResponse>('/urls/new', payload)
}

/**
 * Backend exposes GET /urls/all with a JSON body (AllRequest).
 */
export function getLinks(payload: LinksListRequest) {
  return api.request<PaginatedLinks>({
    method: 'GET',
    url: '/urls/all',
    data: payload,
  })
}
