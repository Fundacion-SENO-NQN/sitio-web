export default interface Noticia {
  id: number
  titulo: string
  fecha: string
  content?: string
  contenido?: string
  orden?: number
  cant_img?: number | null
  created_at: string | Date
  url_id?: number | null
  url?: string | null
  url_titulo?: string | null
}
