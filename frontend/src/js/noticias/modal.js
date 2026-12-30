import { createFormModalController } from '../common/modalController.js'
import { requireElement, focusSoon } from '../common/dom.js'
import { buildNoticiaFormData } from './formData.js'
import {
  createImageSelectionTracker,
  loadCurrentImageFiles
} from '../common/imageSelection.js'
import { showToast } from '../common/toast.js'

/* ==========================================================
   MODAL FACTORY
========================================================== */

export function createNoticiaModal({
  create,
  update,
  refresh,
  imagePicker
} = {}) {
  validarConfiguracion({
    create,
    update,
    refresh,
    imagePicker
  })

  /* ========================================================
     ELEMENTOS
  ======================================================== */

  const titleInput = requireElement(
    '#noticia-titulo',
    'campo de título de la noticia'
  )

  const contentInput = requireElement(
    '#noticia-contenido',
    'campo de contenido de la noticia'
  )

  const dateInput = requireElement(
    '#noticia-fecha',
    'campo de fecha de la noticia'
  )

  const urlInput = requireElement('#noticia-url', 'campo de URL de la noticia')

  const urlTitleInput = requireElement(
    '#noticia-url-titulo',
    'campo de texto de la URL'
  )

  /*
   * Recuerda las imágenes precargadas al editar para enviar
   * archivos únicamente cuando el usuario los modificó.
   */
  const imageTracker = createImageSelectionTracker()

  /* ========================================================
     API CON BLOQUEO DE IMÁGENES
  ======================================================== */

  async function crearNoticia(formData) {
    imagePicker.setDisabled(true)

    try {
      return await create(formData)
    } finally {
      imagePicker.setDisabled(false)
    }
  }

  async function actualizarNoticia(id, formData) {
    imagePicker.setDisabled(true)

    try {
      return await update(id, formData)
    } finally {
      imagePicker.setDisabled(false)
    }
  }

  /* ========================================================
     CONTROLADOR
  ======================================================== */

  const controller = createFormModalController({
    modal: '#modal-noticia',

    form: '#form-noticia',

    titleElement: '#modal-noticia-titulo',

    saveButton: '#btn-guardar-noticia',

    closeButtons: ['#btn-cerrar-modal-noticia'],

    cancelButtons: ['#btn-cancelar-noticia'],

    backdrop: '[data-cerrar-modal-noticia]',

    hiddenClass: 'oculto',

    createTitle: 'Nueva noticia',

    editTitle: 'Editar noticia',

    createButtonText: 'Guardar noticia',

    editButtonText: 'Guardar cambios',

    creatingText: 'Creando noticia...',

    updatingText: 'Guardando cambios...',

    createSuccessMessage: 'La noticia fue creada correctamente.',

    updateSuccessMessage: 'La noticia fue actualizada correctamente.',

    errorMessage: 'No se pudo guardar la noticia.',

    create: crearNoticia,

    update: actualizarNoticia,

    refresh,

    focusElement: titleInput,

    disableFormWhileSubmitting: true,

    validate({ editing }) {
      validarFormulario({
        editing,

        titleInput,
        contentInput,
        urlInput,
        urlTitleInput,

        imagePicker,
        imageTracker
      })
    },

    buildPayload() {
      return buildNoticiaFormData({
        titulo: titleInput.value,

        contenido: contentInput.value,

        fecha: dateInput.value,

        url: urlInput.value,

        urlTitulo: urlTitleInput.value,

        /*
         * Si la selección es idéntica a la precargada, no se
         * envían imágenes y el backend conserva las actuales.
         */
        images: imageTracker.filesToSend(imagePicker.files)
      })
    },

    populate(_form, noticia) {
      titleInput.value = noticia.titulo ?? ''

      contentInput.value = noticia.contenido ?? ''

      dateInput.value = noticia.fecha ?? ''

      urlInput.value = noticia.url ?? ''

      urlTitleInput.value = noticia.url_titulo ?? ''
    },

    clear(form) {
      form.reset()

      imagePicker.setDisabled(false)

      imagePicker.reset()
    },

    onOpenCreate() {
      imageTracker.clear()

      imagePicker.setRequired(true)

      imagePicker.setHelpText(
        'Seleccioná entre 1 y 10 imágenes para la noticia.'
      )
    },

    async onOpenEdit({ item }) {
      imagePicker.setRequired(false)

      imagePicker.setHelpText(
        'Dejá este campo vacío para conservar las imágenes actuales.'
      )

      imageTracker.clear()

      const files = await loadCurrentImageFiles({
        endpoint: '/noticias/proxy-image',
        id: item.id,
        count: item.cant_img ?? 1,
        fileName: (index) => `noticia_${item.id}_img_${index}.avif`
      })

      if (!files || files.length === 0) {
        showToast(
          'No se pudieron cargar las imágenes actuales. Se conservarán sin cambios.',
          'warning'
        )

        return
      }

      imagePicker.setFiles(files, { synchronizeInput: true })

      imageTracker.setOriginal(imagePicker.files)
    },

    onClose() {
      imageTracker.clear()

      imagePicker.setDisabled(false)

      imagePicker.reset()
    }
  })

  return controller
}

/* ==========================================================
   VALIDACIÓN
========================================================== */

function validarFormulario({
  editing,

  titleInput,
  contentInput,
  urlInput,
  urlTitleInput,

  imagePicker,
  imageTracker
}) {
  const titulo = titleInput.value.trim()

  if (!titulo) {
    focusSoon(titleInput)

    throw new Error('El título es requerido.')
  }

  const contenido = contentInput.value.trim()

  if (!contenido) {
    focusSoon(contentInput)

    throw new Error('El contenido es requerido.')
  }

  const url = urlInput.value.trim()

  const urlTitulo = urlTitleInput.value.trim()

  if (urlTitulo && !url) {
    focusSoon(urlInput)

    throw new Error(
      'No podés agregar un texto para el botón sin ingresar una URL.'
    )
  }

  if (url && !esUrlHttpValida(url)) {
    focusSoon(urlInput)

    throw new Error('La URL debe comenzar con http:// o https://.')
  }

  imagePicker.validate()

  /*
   * Al editar, no seleccionar imágenes significa conservar
   * las que ya tiene la noticia.
   */
  if (!editing) {
    try {
      imagePicker.requireFiles(
        'Seleccioná al menos una imagen para crear la noticia.'
      )
    } catch (error) {
      imagePicker.focus()

      throw error
    }
  } else if (imageTracker.hasOriginal && imagePicker.count === 0) {
    /*
     * Se precargaron las imágenes actuales y el usuario las quitó
     * todas: no hay forma de interpretarlo como "conservar".
     */
    imagePicker.focus()

    throw new Error('La noticia debe conservar al menos una imagen.')
  }
}

/* ==========================================================
   HELPERS
========================================================== */

function esUrlHttpValida(value) {
  try {
    const url = new URL(value)

    return url.protocol === 'http:' || url.protocol === 'https:'
  } catch {
    return false
  }
}

function obtenerTituloNoticia(noticia) {
  const titulo = String(noticia?.titulo ?? '').trim()

  if (titulo) return titulo

  return `noticia ${noticia?.id ?? ''}`.trim()
}

/* ==========================================================
   CONFIGURACIÓN
========================================================== */

function validarConfiguracion({ create, update, refresh, imagePicker }) {
  const funciones = {
    create,
    update,
    refresh
  }

  for (const [nombre, funcion] of Object.entries(funciones)) {
    if (typeof funcion !== 'function')
      throw new TypeError(`createNoticiaModal requiere ${nombre}.`)
  }

  if (!imagePicker)
    throw new TypeError('createNoticiaModal requiere imagePicker.')

  const metodosImagePicker = [
    'validate',
    'requireFiles',
    'setRequired',
    'setDisabled',
    'setHelpText',
    'showCurrentImages',
    'reset',
    'focus'
  ]

  for (const metodo of metodosImagePicker) {
    if (typeof imagePicker[metodo] !== 'function')
      throw new TypeError(`imagePicker no implementa ${metodo}().`)
  }
}
