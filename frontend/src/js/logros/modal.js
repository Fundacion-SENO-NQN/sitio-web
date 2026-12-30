import { createFormModalController } from '../common/modalController.js'
import { focusSoon, requireElement } from '../common/dom.js'
import { buildAchievementFormData } from './formData.js'
import {
  createImageSelectionTracker,
  loadCurrentImageFiles,
} from '../common/imageSelection.js'
import { showToast } from '../common/toast.js'

/* ==========================================================
   MODAL FACTORY
========================================================== */

export function createLogroModal({
  create,
  update,
  refresh,
  imagePicker,
  setLoading,
} = {}) {
  validarConfiguracion({
    create,
    update,
    refresh,
    imagePicker,
    setLoading,
  })

  /* ========================================================
     ELEMENTOS
  ======================================================== */

  const titleInput = requireElement('#title', 'campo de título del logro')

  const contentInput = requireElement(
    '#description',
    'campo de descripción del logro',
  )

  /*
   * Recuerda las imágenes precargadas al editar para enviar
   * archivos únicamente cuando el usuario los modificó.
   */
  const imageTracker = createImageSelectionTracker()

  /* ========================================================
     PETICIONES
  ======================================================== */

  async function crearLogro(formData) {
    setLoading(true)
    imagePicker.setDisabled(true)

    try {
      return await create(formData)
    } finally {
      imagePicker.setDisabled(false)
      setLoading(false)
    }
  }

  async function actualizarLogro(id, formData) {
    setLoading(true)
    imagePicker.setDisabled(true)

    try {
      return await update(id, formData)
    } finally {
      imagePicker.setDisabled(false)
      setLoading(false)
    }
  }

  async function recargarLogros() {
    setLoading(true)

    try {
      return await refresh({
        showLoading: false,
      })
    } finally {
      setLoading(false)
    }
  }

  /* ========================================================
     CONTROLADOR
  ======================================================== */

  return createFormModalController({
    modal: '#achievementModal',

    form: '#achievementForm',

    titleElement: '#modalTitle',

    saveButton: '#btnSaveAchievement',

    closeButtons: ['#btnCancel'],

    cancelButtons: ['#btnCancelForm'],

    backdrop: '#achievementModal .modalBackdrop',

    hiddenClass: 'hidden',

    createTitle: 'Crear logro',

    editTitle: 'Editar logro',

    createButtonText: 'Crear logro',

    editButtonText: 'Guardar cambios',

    creatingText: 'Creando logro...',

    updatingText: 'Guardando cambios...',

    createSuccessMessage: 'Logro creado.',

    updateSuccessMessage: 'Logro actualizado.',

    errorMessage: 'No se pudo guardar el logro.',

    create: crearLogro,

    update: actualizarLogro,

    refresh: recargarLogros,

    focusElement: titleInput,

    disableFormWhileSubmitting: true,

    validate({ editing }) {
      validarFormulario({
        editing,
        titleInput,
        contentInput,
        imagePicker,
        imageTracker,
      })
    },

    buildPayload({ item, editing }) {
      return buildAchievementFormData({
        titulo: titleInput.value,

        contenido: contentInput.value,

        orden: editing ? Number(item?.orden) : 0,

        /*
         * Si la selección es idéntica a la precargada, no se
         * envían imágenes y el backend conserva las actuales.
         */
        image: imageTracker.filesToSend(imagePicker.files),
      })
    },

    populate(_form, logro) {
      titleInput.value = logro.titulo ?? ''

      contentInput.value = logro.contenido ?? ''
    },

    clear(form) {
      form.reset()

      imagePicker.setDisabled(false)
      imagePicker.reset()
      imagePicker.setRequired(false)
    },

    onOpenCreate() {
      imageTracker.clear()

      imagePicker.setRequired(true)
      imagePicker.setHelpText('Seleccioná hasta 3 imágenes para el logro.')
    },

    async onOpenEdit({ item }) {
      imagePicker.setRequired(false)

      imagePicker.setHelpText(
        'Podés reordenar, agregar o eliminar las imágenes.',
      )

      imageTracker.clear()

      const files = await loadCurrentImageFiles({
        endpoint: '/logros/proxy-image',
        id: item.id,
        count: item.image_count ?? 1,
        fileName: (index) => `logro_${item.id}_img_${index + 1}.avif`,
      })

      if (!files || files.length === 0) {
        showToast(
          'No se pudieron cargar las imágenes actuales. Se conservarán sin cambios.',
          'warning',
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
      imagePicker.setRequired(false)
    },
  })
}

/* ==========================================================
   VALIDACIÓN
========================================================== */

function validarFormulario({
  editing,
  titleInput,
  contentInput,
  imagePicker,
  imageTracker,
}) {
  const titulo = titleInput.value.trim()

  if (titulo.length < 3) {
    focusSoon(titleInput, {
      selectText: true,
    })

    throw new Error('El título es muy corto.')
  }

  const contenido = contentInput.value.trim()

  if (contenido.length < 10) {
    focusSoon(contentInput)

    throw new Error('La descripción es muy corta.')
  }

  imagePicker.validate()

  /*
   * Al crear, la imagen es obligatoria. Al editar solo se exige
   * cuando las imágenes actuales se precargaron (el usuario las
   * puede haber quitado todas); si no se pudieron cargar, un
   * selector vacío significa "conservar las actuales".
   */
  if (editing && !imageTracker.hasOriginal) return

  try {
    imagePicker.requireFiles('La imagen es requerida.')
  } catch (error) {
    imagePicker.focus()

    throw error
  }
}

/* ==========================================================
   CONFIGURACIÓN
========================================================== */

function validarConfiguracion({
  create,
  update,
  refresh,
  imagePicker,
  setLoading,
}) {
  const funciones = {
    create,
    update,
    refresh,
    setLoading,
  }

  for (const [nombre, funcion] of Object.entries(funciones)) {
    if (typeof funcion !== 'function')
      throw new TypeError(`createLogroModal requiere ${nombre}.`)
  }

  if (!imagePicker)
    throw new TypeError('createLogroModal requiere imagePicker.')

  const metodosRequeridos = [
    'validate',
    'requireFiles',
    'setRequired',
    'setDisabled',
    'reset',
    'focus',
    'setHelpText',
    'showCurrentImages',
  ]

  for (const metodo of metodosRequeridos) {
    if (typeof imagePicker[metodo] !== 'function')
      throw new TypeError(`imagePicker no implementa ${metodo}().`)
  }
}
