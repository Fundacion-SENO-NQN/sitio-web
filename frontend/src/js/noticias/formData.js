const MAX_IMAGES = 10
const MAX_IMAGE_SIZE = 12 * 1024 * 1024

const VALID_IMAGE_TYPES = new Set([
  'image/jpeg',
  'image/png',
  'image/webp',
  'image/avif'
])

const VALID_IMAGE_EXTENSIONS = new Set(['jpg', 'jpeg', 'png', 'webp', 'avif'])

/* ==========================================================
   FORM DATA
========================================================== */

export function buildNewsFormData({
  titulo,
  title,

  contenido,
  content,

  orden,
  order,

  /*
   * Fecha de publicación en texto libre (ej.: "4 de noviembre de 2026").
   * Opcional: si está vacía no se envía.
   */
  fecha,
  date,

  url = '',

  /*
   * Aceptamos múltiples nombres para mantener paridad con
   * Eventos y facilitar el uso desde distintos formularios.
   */
  urlTitulo = '',
  urlTitle = '',
  url_titulo = '',

  /*
   * Compatibilidad con componentes antiguos que entregan
   * una única imagen.
   */
  image = null,

  /*
   * Nueva selección múltiple. Puede ser:
   *
   * - File[]
   * - FileList
   * - Un único File
   * - null
   */
  images = null
} = {}) {
  const normalizedTitle = cleanRequiredText(
    titulo ?? title,
    'El título es requerido.'
  )

  const normalizedContent = cleanRequiredText(
    contenido ?? content,
    'El contenido es requerido.'
  )

  const normalizedOrder = normalizeOrder(orden ?? order ?? 0)

  const cleanUrl = cleanOptionalText(url)

  const cleanUrlTitle = cleanOptionalText(urlTitulo || urlTitle || url_titulo)

  const normalizedImages = normalizeImageSelection({
    image,
    images
  })

  validateNewsImages(normalizedImages)

  validateNewsUrl({
    url: cleanUrl,

    urlTitle: cleanUrlTitle
  })

  const formData = new FormData()

  formData.append('titulo', normalizedTitle)

  formData.append('contenido', normalizedContent)

  /*
   * POST /noticias necesita el orden.
   *
   * PATCH /noticias/:id puede ignorarlo cuando el orden se
   * modifica mediante el endpoint específico.
   */
  formData.append('orden', String(normalizedOrder))

  /*
   * La fecha se envía solo si el usuario la completó:
   *
   * - Al crear, el backend usa la fecha enviada y solo genera la
   *   de hoy cuando el campo no viene.
   * - Al editar, el backend actualiza la fecha enviada y conserva
   *   la existente cuando el campo no viene (un campo vacío
   *   sería rechazado por el backend).
   */
  const normalizedDate = String(fecha ?? date ?? '').trim()

  if (normalizedDate) formData.append('fecha', normalizedDate)

  /*
   * Una URL vacía permite eliminar el enlace anteriormente
   * relacionado con la noticia durante un PATCH.
   */
  formData.append('url', cleanUrl)

  formData.append('url_titulo', cleanUrlTitle)

  /*
   * Todos los archivos utilizan el mismo nombre de campo.
   *
   * En multipart se enviará:
   *
   * images: archivo-1
   * images: archivo-2
   * images: archivo-3
   */
  normalizedImages.forEach((currentImage) => {
    formData.append('images', currentImage, currentImage.name)
  })

  return formData
}

/*
 * Alias para los archivos que todavía utilizan el nombre
 * anterior.
 */
export const buildNoticiaFormData = buildNewsFormData

/* ==========================================================
   IMAGE VALIDATION
========================================================== */

export function validateNewsImage(image) {
  if (!(image instanceof File)) {
    throw new TypeError('Una de las imágenes no es un archivo válido.')
  }

  if (image.size === 0) {
    throw new Error(`La imagen “${image.name}” está vacía.`)
  }

  if (image.size > MAX_IMAGE_SIZE) {
    throw new Error(`La imagen “${image.name}” supera el límite de 12 MB.`)
  }

  if (!isValidImageFormat(image)) {
    throw new Error(`La imagen “${image.name}” debe ser JPG, PNG, WebP o AVIF.`)
  }

  return image
}

export function validateNewsImages(images) {
  const normalizedImages = normalizeImages(images)

  if (normalizedImages.length > MAX_IMAGES) {
    throw new Error(`Cada noticia admite como máximo ${MAX_IMAGES} imágenes.`)
  }

  normalizedImages.forEach(validateNewsImage)

  return normalizedImages
}

export const validateImages = validateNewsImages

/* ==========================================================
   URL VALIDATION
========================================================== */

export function validateNewsUrl({ url, urlTitle } = {}) {
  const cleanUrl = cleanOptionalText(url)

  const cleanUrlTitle = cleanOptionalText(urlTitle)

  if (cleanUrlTitle && !cleanUrl)
    throw new Error(
      'No podés agregar un texto para el botón sin ingresar una URL.'
    )

  if (cleanUrl && !isValidHttpUrl(cleanUrl))
    throw new Error('La URL debe comenzar con http:// o https://.')

  return true
}

/* ==========================================================
   CREATE VALIDATION
========================================================== */

/*
 * Se conserva para componentes antiguos que trabajan con una
 * única imagen.
 */
export function validateCreateNewsImage(image) {
  if (!image) {
    throw new Error('Seleccioná al menos una imagen para la noticia.')
  }

  return validateNewsImage(image)
}

export function validateCreateImages(images) {
  const normalizedImages = validateNewsImages(images)

  if (normalizedImages.length === 0) {
    throw new Error('Seleccioná al menos una imagen para la noticia.')
  }

  return normalizedImages
}

/* ==========================================================
   IMAGE NORMALIZATION
========================================================== */

function normalizeImageSelection({ image, images }) {
  const normalized = [...normalizeImages(image), ...normalizeImages(images)]

  /*
   * Evita agregar dos veces el mismo objeto File cuando un
   * componente entrega simultáneamente image e images.
   */
  return [...new Set(normalized)]
}

function normalizeImages(images) {
  if (images === null || images === undefined) {
    return []
  }

  if (images instanceof File) {
    return [images]
  }

  if (typeof FileList !== 'undefined' && images instanceof FileList) {
    return Array.from(images)
  }

  if (Array.isArray(images)) {
    return [...images]
  }

  try {
    return Array.from(images)
  } catch {
    throw new TypeError('La selección de imágenes no es válida.')
  }
}

function isValidImageFormat(image) {
  /*
   * Algunos navegadores pueden entregar un MIME vacío,
   * especialmente con determinados archivos AVIF.
   *
   * Por eso se valida también la extensión.
   */
  const validMime =
    image.type === '' ||
    VALID_IMAGE_TYPES.has(image.type.toLocaleLowerCase('en-US'))

  const extension = getFileExtension(image.name)

  const validExtension = VALID_IMAGE_EXTENSIONS.has(extension)

  return validMime && validExtension
}

function getFileExtension(filename) {
  const normalizedFilename = String(filename ?? '').trim()

  const lastDot = normalizedFilename.lastIndexOf('.')

  if (lastDot === -1 || lastDot === normalizedFilename.length - 1) {
    return ''
  }

  return normalizedFilename.slice(lastDot + 1).toLocaleLowerCase('en-US')
}

/* ==========================================================
   ORDER
========================================================== */

function normalizeOrder(value) {
  const normalizedOrder = Number(value)

  if (!Number.isInteger(normalizedOrder) || normalizedOrder < 0) {
    throw new TypeError(
      'El orden de la noticia debe ser un entero no negativo.'
    )
  }

  return normalizedOrder
}

/* ==========================================================
   TEXT
========================================================== */

function cleanRequiredText(value, errorMessage) {
  const cleaned = String(value ?? '').trim()

  if (!cleaned) {
    throw new Error(errorMessage)
  }

  return cleaned
}

function cleanOptionalText(value) {
  return String(value ?? '').trim()
}

/* ==========================================================
   URL
========================================================== */

function isValidHttpUrl(value) {
  try {
    const parsedUrl = new URL(value)

    return parsedUrl.protocol === 'http:' || parsedUrl.protocol === 'https:'
  } catch {
    return false
  }
}
