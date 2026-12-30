import { getToken } from './api.js'

/* ==========================================================
   CARGA DE IMÁGENES ACTUALES
========================================================== */

/**
 * Descarga las imágenes ya guardadas de un recurso para poder
 * mostrarlas (y reordenarlas) dentro del selector de imágenes.
 *
 * Devuelve `null` si alguna imagen no pudo descargarse. Un
 * conjunto parcial NO debe cargarse en el selector: al guardar,
 * el backend reemplazaría todas las imágenes por ese subconjunto
 * y se perderían las que fallaron.
 */
export async function loadCurrentImageFiles({
  endpoint,
  id,
  count,
  fileName
}) {
  const apiUrl = (import.meta.env.PUBLIC_API_URL ?? '').replace(/\/+$/, '')
  const total = Number.isInteger(count) && count > 0 ? count : 1

  const token = getToken()
  const headers = token ? { Authorization: `Bearer ${token}` } : {}

  const files = []

  for (let index = 0; index < total; index++) {
    const url = `${apiUrl}${endpoint}?id=${id}&index=${index}`

    try {
      const response = await fetch(url, { headers, cache: 'no-cache' })

      if (!response.ok) {
        console.error(`Fetch not ok for image ${index} of resource ${id}`)
        return null
      }

      const blob = await response.blob()

      files.push(new File([blob], fileName(index), { type: blob.type }))
    } catch (error) {
      console.error(`Failed to fetch image ${index} of resource ${id}`, error)
      return null
    }
  }

  return files
}

/* ==========================================================
   DETECCIÓN DE CAMBIOS EN LA SELECCIÓN
========================================================== */

/**
 * Recuerda qué archivos se precargaron al abrir la edición y
 * permite saber si el usuario realmente modificó la selección
 * (agregó, quitó o reordenó imágenes).
 *
 * Los archivos precargados son copias de lo que ya está
 * guardado. Reenviarlos haría que el backend los vuelva a
 * procesar y registre un "cambio de imágenes" que no existió.
 */
export function createImageSelectionTracker() {
  let original = null

  return {
    /** Marca el conjunto de archivos cargado al abrir la edición. */
    setOriginal(files) {
      original = Array.isArray(files) ? [...files] : null
    },

    clear() {
      original = null
    },

    /** `true` si se precargaron las imágenes actuales. */
    get hasOriginal() {
      return original !== null
    },

    /** Indica si la selección actual difiere de la precargada. */
    hasChanged(files) {
      const current = Array.from(files ?? [])

      if (original === null) return current.length > 0

      if (current.length !== original.length) return true

      return current.some((file, index) => file !== original[index])
    },

    /**
     * Archivos que deben enviarse al backend: la selección
     * completa si cambió; ninguno si el usuario no tocó las
     * imágenes (el backend conserva las actuales).
     */
    filesToSend(files) {
      return this.hasChanged(files) ? Array.from(files ?? []) : []
    }
  }
}
