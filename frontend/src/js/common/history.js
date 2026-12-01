import {
  QUOTE_STATE,
  decodeQuotes,
  getMonthName,
  getQuoteMonthName
} from './quotes.js'
import { formatLatePaymentNotice } from '../bingo/constants.js'

/* ==========================================================
   METHOD METADATA
========================================================== */

export const HISTORY_METHODS = Object.freeze(['POST', 'PATCH', 'PUT', 'DELETE'])

export const HISTORY_METHOD_META = Object.freeze({
  POST: Object.freeze({
    code: 'POST',
    label: 'Creación',
    pluralLabel: 'Creaciones',
    tone: 'create'
  }),
  PATCH: Object.freeze({
    code: 'PATCH',
    label: 'Edición',
    pluralLabel: 'Ediciones',
    tone: 'update'
  }),
  PUT: Object.freeze({
    code: 'PUT',
    label: 'Actualización',
    pluralLabel: 'Actualizaciones',
    tone: 'replace'
  }),
  DELETE: Object.freeze({
    code: 'DELETE',
    label: 'Eliminación',
    pluralLabel: 'Eliminaciones',
    tone: 'delete'
  })
})

export function getMethodMeta(method) {
  const normalized = String(method ?? '').trim().toUpperCase()
  return (
    HISTORY_METHOD_META[normalized] ?? {
      code: normalized || 'ACCIÓN',
      label: 'Acción',
      pluralLabel: 'Acciones',
      tone: 'neutral'
    }
  )
}

/* ==========================================================
   FIELD LABELS
========================================================== */

const COMMON_FIELD_LABELS = Object.freeze({
  id: 'ID',
  orden: 'Orden',
  titulo: 'Título',
  descripcion: 'Descripción',
  contenido: 'Contenido',
  fecha: 'Fecha',
  horario: 'Horario',
  lugar: 'Lugar',
  nombre: 'Nombre',
  apellido: 'Apellido',
  puesto: 'Puesto',
  cant_img: 'Cantidad de imágenes',
  image_count: 'Cantidad de imágenes',
  url: 'Enlace (URL)',
  url_titulo: 'Texto del enlace',
  url_id: 'ID de enlace',
  imagenes_actualizadas: 'Imágenes reemplazadas',
  imagen_actualizada: 'Fotografía reemplazada',
  icono_actualizado: 'Ícono reemplazado',
  elementos: 'Orden de elementos',
  created_at: 'Fecha de creación',
  updated_at: 'Última actualización'
})

const SERVICE_FIELD_LABELS = Object.freeze({
  admin_bingo: Object.freeze({
    nro_bingo: 'N.º de bingo',
    name: 'Nombre',
    last_name: 'Apellido',
    phone: 'Teléfono',
    address: 'Dirección',
    neighborhood: 'Barrio',
    locality: 'Localidad',
    collection_locate: 'Lugar de cobro',
    collection_date: 'Fecha de cobro',
    start_month: 'Mes de inicio',
    quote: 'Cuotas',
    late_payment_notice: 'Aviso automático',
    seller: 'Vendedor',
    cancelled: 'Cancelado'
  }),
  admin_users: Object.freeze({
    username: 'Usuario',
    email: 'Correo electrónico',
    name: 'Nombre',
    last_name: 'Apellido',
    role_name: 'Rol',
    role_id: 'ID de rol',
    active: 'Estado',
    services: 'Servicios asignados',
    contrasena_actualizada: 'Contraseña actualizada'
  }),
  admin_metodos_pago_donacion: Object.freeze({
    informacion: 'Datos de pago'
  }),
  upload_img_donacion: Object.freeze({
    slot: 'Posición en carrusel',
    slots: 'Posiciones actualizadas',
    next_index: 'Próxima posición',
    image_key: 'Archivo guardado',
    request_id: 'ID de envío',
    website_uploaded: 'Imágenes subidas a la web',
    publish_instagram: 'Publicar en Instagram',
    instagram_status: 'Estado de Instagram',
    instagram_media_id: 'ID de publicación en Instagram',
    instagram_comments_enabled: 'Comentarios en Instagram',
    title: 'Título',
    description: 'Descripción',
    platform: 'Plataforma',
    external_user_id: 'ID de cuenta externa',
    username: 'Cuenta',
    expires_at: 'Vencimiento del token'
  })
})

const RESOURCE_LABELS = Object.freeze({
  orden_noticias: 'Orden de noticias',
  orden_eventos: 'Orden de eventos',
  orden_logros: 'Orden de logros',
  orden_equipo: 'Orden de miembros',
  logros_destacados: 'Logros destacados',
  usuario: 'Usuario',
  usuario_contrasena: 'Contraseña de usuario',
  rol: 'Rol',
  imagen_donacion: 'Imagen de donación',
  lote_imagenes_donacion: 'Lote de imágenes de donación',
  conexion_instagram: 'Conexión de Instagram'
})

const SERVICE_DEFAULT_RESOURCE_LABELS = Object.freeze({
  admin_bingo: 'Bingo',
  admin_noticias: 'Noticia',
  admin_eventos: 'Evento',
  admin_logros: 'Logro',
  admin_miembros: 'Miembro',
  admin_metodos_pago_donacion: 'Método de donación',
  admin_users: 'Usuario',
  upload_img_donacion: 'Imagen de donación'
})

const QUOTE_STATE_LABELS = Object.freeze({
  [QUOTE_STATE.UNPAID]: 'Sin pagar',
  [QUOTE_STATE.CASH]: 'Efectivo',
  [QUOTE_STATE.TRANSFER]: 'Transferencia',
  [QUOTE_STATE.UNKNOWN]: 'Medio desconocido'
})

const INSTAGRAM_STATUS_LABELS = Object.freeze({
  published: 'Publicada',
  skipped: 'Solo web (sin Instagram)',
  unknown: 'Sin confirmar',
  failed: 'Con error',
  processing: 'Procesando'
})

const ALWAYS_HIDDEN_KEYS = new Set(['_recurso'])
const TIMESTAMPS_KEYS = new Set(['created_at', 'updated_at'])

export function getFieldLabel(key, { serviceName = '', resource = '' } = {}) {
  if (resource === 'rol' && key === 'name') {
    return 'Nombre del rol'
  }
  if (resource === 'logros_destacados' && key === 'elementos') {
    return 'Logros destacados'
  }

  return (
    SERVICE_FIELD_LABELS[serviceName]?.[key] ??
    COMMON_FIELD_LABELS[key] ??
    humanizeKey(key)
  )
}

function humanizeKey(key) {
  const cleaned = String(key ?? '')
    .replace(/_/g, ' ')
    .trim()
  if (!cleaned) return ''
  return cleaned.charAt(0).toUpperCase() + cleaned.slice(1)
}

/* ==========================================================
   FORMATTING HELPERS
========================================================== */

export function formatActorName(entry) {
  const fullName = `${entry?.user_name ?? ''} ${entry?.user_last_name ?? ''}`.trim()
  const username = String(entry?.username ?? '').trim()

  if (fullName && username) {
    return `${fullName} (@${username})`
  }
  if (fullName) return fullName
  if (username) return `@${username}`
  if (entry?.user_id) return `Usuario #${entry.user_id}`
  return 'Usuario desconocido'
}

export function formatHistoryDate(value) {
  if (!value) return '—'

  const date = value instanceof Date ? value : new Date(value)
  if (Number.isNaN(date.getTime())) {
    return String(value)
  }

  try {
    return new Intl.DateTimeFormat('es-AR', {
      day: '2-digit',
      month: '2-digit',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit'
    }).format(date)
  } catch {
    return date.toISOString()
  }
}

export function formatBingoQuotes(rawQuote, startMonth = null) {
  const states = decodeQuotes(rawQuote)
  const paidParts = []

  states.forEach((state, index) => {
    if (state === QUOTE_STATE.UNPAID) return
    const month = getQuoteMonthName(startMonth, index)
    const monthTag = month ? ` (${month.slice(0, 3)})` : ''
    paidParts.push(
      `C${index + 1}${monthTag}: ${QUOTE_STATE_LABELS[state] ?? state}`
    )
  })

  if (paidParts.length === 0) {
    return 'Sin cuotas pagas (0/8)'
  }

  return `${paidParts.join(' · ')} (${paidParts.length}/8 pagas)`
}

export function formatBingoQuoteChanges(
  beforeQuote,
  afterQuote,
  beforeStartMonth = null,
  afterStartMonth = null
) {
  const beforeStates = decodeQuotes(beforeQuote)
  const afterStates = decodeQuotes(afterQuote)
  const startMonth = afterStartMonth ?? beforeStartMonth
  const changes = []

  for (let index = 0; index < beforeStates.length; index++) {
    if (beforeStates[index] === afterStates[index]) continue
    const month = getQuoteMonthName(startMonth, index)
    const monthTag = month ? ` (${month})` : ''
    changes.push({
      quoteNumber: index + 1,
      label: `Cuota ${index + 1}${monthTag}`,
      before: QUOTE_STATE_LABELS[beforeStates[index]] ?? String(beforeStates[index]),
      after: QUOTE_STATE_LABELS[afterStates[index]] ?? String(afterStates[index])
    })
  }

  return changes
}

export function formatHistoryValue(
  key,
  value,
  { serviceName = '', snapshot = null } = {}
) {
  if (value === null || value === undefined || value === '') {
    return '—'
  }

  if (serviceName === 'admin_bingo') {
    if (key === 'quote') {
      return formatBingoQuotes(value, snapshot?.start_month)
    }
    if (key === 'start_month') {
      return getMonthName(value) || String(value)
    }
    if (key === 'late_payment_notice') {
      return formatLatePaymentNotice(value)
    }
  }

  if (serviceName === 'admin_users') {
    if (key === 'active' && typeof value === 'boolean') {
      return value ? 'Activo' : 'Inactivo'
    }
    if (key === 'services' && Array.isArray(value)) {
      if (value.length === 0) return 'Sin servicios asignados'
      return value
        .map((service) =>
          typeof service === 'object' && service !== null
            ? service.titulo || service.name || `#${service.id}`
            : String(service)
        )
        .join(', ')
    }
  }

  if (serviceName === 'admin_metodos_pago_donacion' && key === 'informacion') {
    if (!Array.isArray(value) || value.length === 0) {
      return 'Sin datos adicionales'
    }
    return value
      .map((item) =>
        item && typeof item === 'object'
          ? `${item.titulo ?? ''}: ${item.valor ?? ''}`.trim()
          : String(item)
      )
      .join('\n')
  }

  if (serviceName === 'upload_img_donacion') {
    if (key === 'slot' || key === 'next_index') {
      const numeric = Number(value)
      return Number.isInteger(numeric) ? `Posición ${numeric + 1}` : String(value)
    }
    if (key === 'slots' && Array.isArray(value)) {
      if (value.length === 0) return 'Ninguna'
      return value
        .map((slot) => {
          const numeric = Number(slot)
          return Number.isInteger(numeric) ? `#${numeric + 1}` : String(slot)
        })
        .join(', ')
    }
    if (key === 'instagram_status') {
      return INSTAGRAM_STATUS_LABELS[value] ?? String(value)
    }
    if (key === 'expires_at') {
      return formatHistoryDate(value)
    }
  }

  if (key === 'elementos' && Array.isArray(value)) {
    if (value.length === 0) return 'Lista vacía'
    return value
      .map((item, idx) => {
        if (item && typeof item === 'object') {
          const position =
            Number.isInteger(Number(item.orden)) ? Number(item.orden) + 1 : idx + 1
          const label = item.label || item.titulo || item.name || `#${item.id}`
          return `${position}. ${label} (ID ${item.id})`
        }
        return `${idx + 1}. ${String(item)}`
      })
      .join('\n')
  }

  if (typeof value === 'boolean') {
    return value ? 'Sí' : 'No'
  }

  if (typeof value === 'number') {
    return String(value)
  }

  if (typeof value === 'string') {
    if (TIMESTAMPS_KEYS.has(key)) {
      return formatHistoryDate(value)
    }
    return value
  }

  if (Array.isArray(value)) {
    if (value.length === 0) return 'Vacío'
    return value
      .map((item) =>
        typeof item === 'object' && item !== null
          ? JSON.stringify(item)
          : String(item)
      )
      .join(', ')
  }

  return JSON.stringify(value)
}

/* ==========================================================
   ENTRY DESCRIPTION (HEADLINE)
========================================================== */

export function describeHistoryEntry(entry) {
  const serviceName = String(entry?.service_name ?? '')
  const after = isPlainObject(entry?.after) ? entry.after : null
  const before = isPlainObject(entry?.before) ? entry.before : null
  const primary = after ?? before ?? {}
  const resource = typeof primary._recurso === 'string' ? primary._recurso : ''

  const resourceLabel =
    RESOURCE_LABELS[resource] ??
    SERVICE_DEFAULT_RESOURCE_LABELS[serviceName] ??
    entry?.service_titulo ??
    'Registro'

  const targetTitle = extractTargetTitle(serviceName, resource, primary)

  return {
    resource,
    resourceLabel,
    title: targetTitle ? `${resourceLabel} · ${targetTitle}` : resourceLabel
  }
}

function extractTargetTitle(serviceName, resource, data) {
  if (!isPlainObject(data)) return ''

  if (
    resource === 'orden_noticias' ||
    resource === 'orden_eventos' ||
    resource === 'orden_logros' ||
    resource === 'orden_equipo' ||
    resource === 'logros_destacados'
  ) {
    const count = Array.isArray(data.elementos) ? data.elementos.length : 0
    return count > 0 ? `${count} elemento${count === 1 ? '' : 's'}` : ''
  }

  if (serviceName === 'admin_bingo') {
    const holder = `${data.name ?? ''} ${data.last_name ?? ''}`.trim()
    if (data.nro_bingo !== undefined && data.nro_bingo !== null) {
      return holder
        ? `N.º ${data.nro_bingo} (${holder})`
        : `N.º ${data.nro_bingo}`
    }
    return holder
  }

  if (serviceName === 'admin_miembros') {
    const fullName = `${data.nombre ?? ''} ${data.apellido ?? ''}`.trim()
    return fullName || (data.id ? `#${data.id}` : '')
  }

  if (serviceName === 'admin_users') {
    if (resource === 'rol') {
      return data.name ? String(data.name) : data.id ? `#${data.id}` : ''
    }
    if (data.username) {
      return `@${data.username}`
    }
    const fullName = `${data.name ?? ''} ${data.last_name ?? ''}`.trim()
    return fullName || (data.id ? `#${data.id}` : '')
  }

  if (serviceName === 'upload_img_donacion') {
    if (resource === 'imagen_donacion' && data.slot !== undefined) {
      return `Posición ${Number(data.slot) + 1}`
    }
    if (resource === 'lote_imagenes_donacion') {
      const uploaded = Number(data.website_uploaded ?? 0)
      const igSuffix =
        data.publish_instagram && data.instagram_status === 'published'
          ? ' + Instagram'
          : ''
      return `${uploaded} ${uploaded === 1 ? 'imagen' : 'imágenes'}${igSuffix}`
    }
    if (resource === 'conexion_instagram') {
      return data.username ? `@${data.username}` : 'Instagram'
    }
  }

  if (data.titulo) return String(data.titulo)
  if (data.nombre) return String(data.nombre)
  if (data.id !== undefined && data.id !== null) return `#${data.id}`
  return ''
}

/* ==========================================================
   STRUCTURED DIFF COMPUTATION
========================================================== */

export function computeHistoryDiff(entry) {
  const serviceName = String(entry?.service_name ?? '')
  const before = isPlainObject(entry?.before) ? entry.before : null
  const after = isPlainObject(entry?.after) ? entry.after : null
  const resource =
    (typeof after?._recurso === 'string' && after._recurso) ||
    (typeof before?._recurso === 'string' && before._recurso) ||
    ''

  if (!before && !after) {
    return { mode: 'empty', changed: [], unchanged: [] }
  }

  if (!before && after) {
    const keys = filterVisibleKeys(Object.keys(after), after, null, {
      includeTimestamps: false
    })
    const rows = keys.map((key) => ({
      key,
      label: getFieldLabel(key, { serviceName, resource }),
      beforeText: null,
      afterText: formatHistoryValue(key, after[key], {
        serviceName,
        snapshot: after
      }),
      changed: true,
      quoteChanges: null
    }))
    return { mode: 'create', changed: rows, unchanged: [] }
  }

  if (before && !after) {
    const keys = filterVisibleKeys(Object.keys(before), before, null, {
      includeTimestamps: false
    })
    const rows = keys.map((key) => ({
      key,
      label: getFieldLabel(key, { serviceName, resource }),
      beforeText: formatHistoryValue(key, before[key], {
        serviceName,
        snapshot: before
      }),
      afterText: null,
      changed: true,
      quoteChanges: null
    }))
    return { mode: 'delete', changed: rows, unchanged: [] }
  }

  const allKeys = collectOrderedKeys(before, after)
  const visibleKeys = filterVisibleKeys(allKeys, after, before, {
    includeTimestamps: false
  })

  const changed = []
  const unchanged = []

  for (const key of visibleKeys) {
    const beforeVal = before[key]
    const afterVal = after[key]
    const isSame = areValuesEqual(beforeVal, afterVal)

    const quoteChanges =
      !isSame && serviceName === 'admin_bingo' && key === 'quote'
        ? formatBingoQuoteChanges(
            beforeVal,
            afterVal,
            before.start_month,
            after.start_month
          )
        : null

    const row = {
      key,
      label: getFieldLabel(key, { serviceName, resource }),
      beforeText: formatHistoryValue(key, beforeVal, {
        serviceName,
        snapshot: before
      }),
      afterText: formatHistoryValue(key, afterVal, {
        serviceName,
        snapshot: after
      }),
      changed: !isSame,
      quoteChanges
    }

    if (isSame) {
      unchanged.push(row)
    } else {
      changed.push(row)
    }
  }

  return { mode: 'update', changed, unchanged }
}

function collectOrderedKeys(before, after) {
  const keys = []
  const seen = new Set()

  for (const source of [before, after]) {
    if (!isPlainObject(source)) continue
    for (const key of Object.keys(source)) {
      if (!seen.has(key)) {
        seen.add(key)
        keys.push(key)
      }
    }
  }

  return keys
}

function filterVisibleKeys(
  keys,
  primarySnapshot,
  secondarySnapshot,
  { includeTimestamps = false } = {}
) {
  const hasRoleName =
    hasOwnKey(primarySnapshot, 'role_name') ||
    hasOwnKey(secondarySnapshot, 'role_name')
  const hasUrl =
    hasOwnKey(primarySnapshot, 'url') || hasOwnKey(secondarySnapshot, 'url')

  return keys.filter((key) => {
    if (ALWAYS_HIDDEN_KEYS.has(key)) return false
    if (!includeTimestamps && TIMESTAMPS_KEYS.has(key)) return false
    if (key === 'role_id' && hasRoleName) return false
    if (key === 'url_id' && hasUrl) return false
    return true
  })
}

function hasOwnKey(obj, key) {
  return isPlainObject(obj) && Object.hasOwn(obj, key)
}

function isPlainObject(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

export function areValuesEqual(a, b) {
  if (a === b) return true
  if (a === null || a === undefined || b === null || b === undefined) {
    return (a ?? null) === (b ?? null)
  }
  return stableStringify(a) === stableStringify(b)
}

function stableStringify(value) {
  if (value === null || typeof value !== 'object') {
    return JSON.stringify(value)
  }
  if (Array.isArray(value)) {
    return `[${value.map(stableStringify).join(',')}]`
  }
  const sortedKeys = Object.keys(value).sort()
  return `{${sortedKeys
    .map((key) => `${JSON.stringify(key)}:${stableStringify(value[key])}`)
    .join(',')}}`
}

/* ==========================================================
   CLIENT-SIDE FILTERING
========================================================== */

export function normalizeSearchText(value) {
  return String(value ?? '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .trim()
}

export function buildHistorySearchText(entry) {
  const methodMeta = getMethodMeta(entry?.method)
  const description = describeHistoryEntry(entry)
  const diff = computeHistoryDiff(entry)

  const parts = [
    methodMeta.label,
    methodMeta.pluralLabel,
    description.resourceLabel,
    description.title,
    formatActorName(entry),
    entry?.username,
    entry?.user_name,
    entry?.user_last_name,
    formatHistoryDate(entry?.created_at)
  ]

  for (const row of [...diff.changed, ...diff.unchanged]) {
    parts.push(row.label, row.beforeText, row.afterText)
    if (Array.isArray(row.quoteChanges)) {
      for (const change of row.quoteChanges) {
        parts.push(change.label, change.before, change.after)
      }
    }
  }

  return normalizeSearchText(parts.filter(Boolean).join(' '))
}

export function filterHistoryEntries(
  entries,
  { method = '', search = '' } = {}
) {
  if (!Array.isArray(entries) || entries.length === 0) return []

  const normalizedMethod = String(method ?? '').trim().toUpperCase()
  const normalizedSearch = normalizeSearchText(search)

  return entries.filter((entry) => {
    if (
      normalizedMethod &&
      String(entry?.method ?? '').trim().toUpperCase() !== normalizedMethod
    ) {
      return false
    }

    if (!normalizedSearch) return true

    return buildHistorySearchText(entry).includes(normalizedSearch)
  })
}
