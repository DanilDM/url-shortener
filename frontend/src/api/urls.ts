import { api } from './client'
import type {
  CreateLinkRequest,
  CreateLinkResponse,
  LinksListQuery,
  PaginatedLinks,
} from './types'

export function createLink(payload: CreateLinkRequest) {
  return api.post<CreateLinkResponse>('/urls/new', payload)
}

/** GET /urls/all?page=&per_page=&order=&active= — omit active for all links. */
export function getLinks(params: LinksListQuery) {
  return api.get<PaginatedLinks>('/urls/all', { params })
}

/** DELETE /urls/delete/{id} — 204 on success. */
export function deleteLink(id: string) {
  return api.delete<void>(`/urls/delete/${id}`)
}

/** 200 body is a bare JSON number (click count). */
export function getLinkStats(id: string) {
  return api.get<number>(`/urls/stats/${id}`)
}
