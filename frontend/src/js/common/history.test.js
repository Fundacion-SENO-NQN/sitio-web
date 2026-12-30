import { describe, expect, it } from 'vitest'
import {
  areValuesEqual,
  computeHistoryDiff,
  describeHistoryEntry,
  filterHistoryEntries,
  formatActorName,
  formatBingoQuoteChanges,
  formatBingoQuotes,
  formatHistoryValue,
  getFieldLabel,
  getMethodMeta
} from './history.js'

describe('history formatting and diff helpers', () => {
  it('returns Spanish method metadata for standard HTTP methods and fallback', () => {
    expect(getMethodMeta('post')).toEqual({
      code: 'POST',
      label: 'Creación',
      pluralLabel: 'Creaciones',
      tone: 'create'
    })
    expect(getMethodMeta('PATCH')).toMatchObject({
      label: 'Edición',
      pluralLabel: 'Ediciones',
      tone: 'update'
    })
    expect(getMethodMeta('PUT')).toMatchObject({
      label: 'Actualización',
      pluralLabel: 'Actualizaciones',
      tone: 'replace'
    })
    expect(getMethodMeta('DELETE')).toMatchObject({
      label: 'Eliminación',
      pluralLabel: 'Eliminaciones',
      tone: 'delete'
    })
    expect(getMethodMeta('OTHER')).toMatchObject({
      label: 'Acción',
      tone: 'neutral'
    })
  })

  it('formats actor names with full name and username fallback', () => {
    expect(
      formatActorName({
        user_id: 1,
        user_name: 'María',
        user_last_name: 'Gómez',
        username: 'mgomez'
      })
    ).toBe('María Gómez (@mgomez)')

    expect(formatActorName({ user_id: 2, username: 'admin' })).toBe('@admin')
    expect(formatActorName({ user_id: 9 })).toBe('Usuario #9')
  })

  it('describes entries cleanly across all services and resource types', () => {
    expect(
      describeHistoryEntry({
        service_name: 'admin_bingo',
        after: { nro_bingo: 104, name: 'Ana', last_name: 'López' }
      }).title
    ).toBe('Bingo · N.º 104 (Ana López)')

    expect(
      describeHistoryEntry({
        service_name: 'admin_users',
        after: { _recurso: 'rol', id: 3, name: 'Editor', services: [] }
      }).title
    ).toBe('Rol · Editor')

    expect(
      describeHistoryEntry({
        service_name: 'admin_users',
        after: { _recurso: 'usuario_contrasena', id: 5, username: 'santi' }
      }).title
    ).toBe('Contraseña de usuario · @santi')

    expect(
      describeHistoryEntry({
        service_name: 'admin_noticias',
        after: {
          _recurso: 'orden_noticias',
          elementos: [
            { id: 1, label: 'A', orden: 0 },
            { id: 2, label: 'B', orden: 1 }
          ]
        }
      }).title
    ).toBe('Orden de noticias · 2 elementos')

    expect(
      describeHistoryEntry({
        service_name: 'upload_img_donacion',
        after: {
          _recurso: 'lote_imagenes_donacion',
          website_uploaded: 3,
          publish_instagram: true,
          instagram_status: 'published'
        }
      }).title
    ).toBe('Lote de imágenes de donación · 3 imágenes + Instagram')
  })

  it('computes field-by-field diff for PATCH updates and decodes bingo quotes', () => {
    // 1 = quote 1 paid cash; 9 = quote 1 cash + quote 2 transfer (0b10_01 = 9)
    const diff = computeHistoryDiff({
      service_name: 'admin_bingo',
      method: 'PATCH',
      before: {
        id: 10,
        nro_bingo: 104,
        name: 'Ana',
        last_name: 'López',
        start_month: 3,
        quote: 1,
        late_payment_notice: 0,
        cancelled: false,
        created_at: '2026-03-01T00:00:00Z'
      },
      after: {
        id: 10,
        nro_bingo: 104,
        name: 'Ana',
        last_name: 'López',
        start_month: 3,
        quote: 9,
        late_payment_notice: 31,
        cancelled: true,
        created_at: '2026-03-01T00:00:00Z'
      }
    })

    expect(diff.mode).toBe('update')
    expect(diff.changed.map((row) => row.key)).toEqual([
      'quote',
      'late_payment_notice',
      'cancelled'
    ])
    expect(diff.unchanged.some((row) => row.key === 'created_at')).toBe(false)

    const quoteRow = diff.changed.find((row) => row.key === 'quote')
    expect(quoteRow.quoteChanges).toEqual([
      {
        quoteNumber: 2,
        label: 'Cuota 2 (Abril)',
        before: 'Sin pagar',
        after: 'Transferencia'
      }
    ])

    const noticeRow = diff.changed.find(
      (row) => row.key === 'late_payment_notice'
    )
    expect(noticeRow.beforeText).toBe('Nunca')
    expect(noticeRow.afterText).toBe('Último día')

    const cancelledRow = diff.changed.find((row) => row.key === 'cancelled')
    expect(cancelledRow.beforeText).toBe('No')
    expect(cancelledRow.afterText).toBe('Sí')
  })

  it('formats creation and deletion snapshots and hides internal helper keys', () => {
    const createDiff = computeHistoryDiff({
      service_name: 'admin_users',
      method: 'POST',
      before: null,
      after: {
        _recurso: 'usuario',
        id: 4,
        username: 'lucia',
        role_id: 2,
        role_name: 'Editor',
        active: true,
        created_at: '2026-05-01T10:00:00Z'
      }
    })

    expect(createDiff.mode).toBe('create')
    expect(createDiff.changed.map((r) => r.key)).toEqual([
      'id',
      'username',
      'role_name',
      'active'
    ])
    expect(
      createDiff.changed.find((r) => r.key === 'active')?.afterText
    ).toBe('Activo')

    const deleteDiff = computeHistoryDiff({
      service_name: 'admin_metodos_pago_donacion',
      method: 'DELETE',
      before: {
        id: 7,
        nombre: 'Mercado Pago',
        informacion: [{ titulo: 'Alias', valor: 'seno.nqn' }]
      },
      after: null
    })

    expect(deleteDiff.mode).toBe('delete')
    expect(
      deleteDiff.changed.find((r) => r.key === 'informacion')?.beforeText
    ).toBe('Alias: seno.nqn')

    const newsUrlDiff = computeHistoryDiff({
      service_name: 'admin_noticias',
      method: 'PATCH',
      before: {
        id: 9,
        titulo: 'Campaña',
        contenido: 'Texto',
        fecha: '1 de mayo de 2026',
        cant_img: 1,
        url_id: null,
        url: null,
        url_titulo: null
      },
      after: {
        id: 9,
        titulo: 'Campaña',
        contenido: 'Texto',
        fecha: '1 de mayo de 2026',
        cant_img: 1,
        url_id: 4,
        url: 'https://fundacionseno.org',
        url_titulo: 'Ver campaña'
      }
    })

    expect(newsUrlDiff.mode).toBe('update')
    expect(newsUrlDiff.changed.map((r) => r.key)).toEqual([
      'url',
      'url_titulo'
    ])
    expect(newsUrlDiff.changed.map((r) => r.label)).toEqual([
      'Enlace (URL)',
      'Texto del enlace'
    ])
    expect(
      [...newsUrlDiff.changed, ...newsUrlDiff.unchanged].some(
        (r) => r.key === 'url_id'
      )
    ).toBe(false)
  })

  it('formats bingo quote helpers and deep equality checks accurately', () => {
    expect(formatBingoQuotes(0, 1)).toBe('Sin cuotas pagas (0/8)')
    expect(formatBingoQuotes(9, 1)).toContain('C1 (Ene): Efectivo')
    expect(formatBingoQuotes(9, 1)).toContain('C2 (Feb): Transferencia')
    expect(formatBingoQuoteChanges(0, 3, 1, 1)).toEqual([
      {
        quoteNumber: 1,
        label: 'Cuota 1 (Enero)',
        before: 'Sin pagar',
        after: 'Medio desconocido'
      }
    ])

    expect(
      formatHistoryValue('services', [{ id: 1, titulo: 'Bingo' }], {
        serviceName: 'admin_users'
      })
    ).toBe('Bingo')
    expect(
      getFieldLabel('name', { serviceName: 'admin_users', resource: 'rol' })
    ).toBe('Nombre del rol')
    expect(areValuesEqual({ b: 2, a: 1 }, { a: 1, b: 2 })).toBe(true)
    expect(areValuesEqual({ a: 1 }, { a: 2 })).toBe(false)
  })

  it('filters history entries client-side by action and accent-insensitive search', () => {
    const entries = [
      {
        id: 1,
        user_name: 'María',
        user_last_name: 'Gómez',
        username: 'mgomez',
        service_name: 'admin_bingo',
        method: 'POST',
        before: null,
        after: { nro_bingo: 104, name: 'Ana', last_name: 'López', quote: 0 },
        created_at: '2026-11-25T10:00:00Z'
      },
      {
        id: 2,
        user_name: 'Lucas',
        user_last_name: 'Pérez',
        username: 'lperez',
        service_name: 'admin_bingo',
        method: 'PATCH',
        before: { nro_bingo: 104, name: 'Ana', last_name: 'López', quote: 0, start_month: 1 },
        after: { nro_bingo: 104, name: 'Ana', last_name: 'López', quote: 2, start_month: 1 },
        created_at: '2026-11-25T11:00:00Z'
      },
      {
        id: 3,
        user_name: 'Sofía',
        user_last_name: 'Díaz',
        username: 'sdiaz',
        service_name: 'admin_bingo',
        method: 'DELETE',
        before: { nro_bingo: 205, name: 'Carlos', last_name: 'Ruiz' },
        after: null,
        created_at: '2026-11-25T12:00:00Z'
      }
    ]

    expect(filterHistoryEntries(entries).map((e) => e.id)).toEqual([1, 2, 3])
    expect(
      filterHistoryEntries(entries, { method: 'POST' }).map((e) => e.id)
    ).toEqual([1])
    expect(
      filterHistoryEntries(entries, { method: 'DELETE' }).map((e) => e.id)
    ).toEqual([3])

    // Accent-insensitive search on actor, Spanish action label, and formatted values
    expect(
      filterHistoryEntries(entries, { search: 'maria' }).map((e) => e.id)
    ).toEqual([1])
    expect(
      filterHistoryEntries(entries, { search: 'eliminacion' }).map((e) => e.id)
    ).toEqual([3])
    expect(
      filterHistoryEntries(entries, { search: 'transferencia' }).map((e) => e.id)
    ).toEqual([2])
    expect(
      filterHistoryEntries(entries, { method: 'POST', search: 'carlos' })
    ).toEqual([])
  })
})
