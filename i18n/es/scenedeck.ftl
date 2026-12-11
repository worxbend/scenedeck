## Cadenas de la interfaz de SceneDeck (español).
##
## Agrupadas por el módulo desde el que se usa cada mensaje. Los ids de los
## mensajes llevan el prefijo del módulo para evitar ambigüedades en este
## único archivo compartido.

## Interno — usado solo por la prueba de regresión del propio cargador de
## i18n, no se muestra en la interfaz. Todo idioma debe definir este mensaje
## para que la prueba pueda confirmar que el paquete del idioma se cargó (y
## no solo el idioma `en` de reserva).
i18n-loader-smoke-test = Localización cargada.

## presentation/error.rs — representaciones de AppError orientadas al usuario.
## `detail` es texto sin procesar proveniente de OBS o del sistema operativo
## y nunca se traduce.
error-connection = Fallo de conexión con OBS: { $detail }
error-auth = Fallo de autenticación con OBS: { $detail }
error-request = Fallo en la solicitud a OBS: { $detail }
error-storage = Error de almacenamiento: { $detail }
error-credential = Error del almacén de credenciales: { $detail }
obs-error-thumbnail-cancelled = Miniatura cancelada
obs-error-source-budget = Se agotó el presupuesto de inspección de fuentes
obs-error-container-budget = Se agotó el presupuesto de inspección de contenedores
obs-error-input-budget = El inventario de entradas supera el presupuesto de inspección
obs-error-audio-budget = El inventario de audio supera el presupuesto de inspección
obs-error-text-builtin = Solo se pueden editar las fuentes de texto integradas
obs-error-text-file = Las fuentes de texto basadas en archivo no se pueden editar
obs-error-seek-duration = Duración del medio no disponible; búsqueda desactivada
obs-error-seek-outside = La posición del medio está fuera de la duración actual
obs-error-mute = Silencio de { $subject } no disponible: { $detail }
obs-error-volume = Volumen de { $subject } no disponible: { $detail }
obs-error-invalid-volume = { $subject } devolvió un volumen de audio no válido
obs-error-visibility = Visibilidad de { $subject } no disponible: { $detail }
obs-error-named = { $subject }: { $detail }
obs-error-text-defaults = Valores predeterminados de texto no disponibles; edición desactivada: { $detail }
obs-error-input-settings = Ajustes de entrada: { $detail }
obs-error-filters = Filtros: { $detail }
obs-error-media = Medios: { $detail }
obs-error-audio-mute = Silencio de audio no disponible: { $detail }
obs-error-audio-volume = Volumen de audio no disponible: { $detail }
obs-error-advanced-audio = Audio avanzado: { $detail }
obs-error-invalid-scene-item = Visibilidad de { $owner } / { $item } no disponible: OBS informó un id de elemento de escena no válido { $id }
obs-error-stale = solicitud omitida porque ya no coincide con el estado actual de OBS; no se envió
obs-error-gate-timeout = OBS no respondió antes del plazo de la solicitud; el resultado es desconocido y la solicitud no se reintentó
obs-error-connection-retired = esta conexión con OBS se retiró; la solicitud se abandonó y no se reintentó
obs-error-retired-cancelled = Solicitud a OBS cancelada; los resultados pendientes y la relectura son desconocidos; los comandos no se reintentaron
obs-error-retired-deadline = Se superó el plazo de la solicitud a OBS; los resultados pendientes y la relectura son desconocidos; los comandos no se reintentaron
error-notification-title = Error de SceneDeck: { $message }
# ui/presenters/save_error.rs: shown in place of the detail when another process holds the store lock.
storage-busy = otra instancia de SceneDeck en ejecución está guardando el mismo archivo; no se escribió nada, inténtalo de nuevo
events-resync-warning = Se perdieron notificaciones de OBS. SceneDeck se está resincronizando; el historial de salidas puede estar incompleto.

## domain/audio.rs — AudioSourceScope::label()
audio-scope-global = Global
audio-scope-active = Escena
audio-scope-nested = Anidado
audio-scope-group = Grupo

## domain/graph.rs — EdgeStatus summary label/tooltip
edge-status-ok-label = OK
edge-status-warning-label = Advertencia
edge-status-forbidden-label = Prohibido
edge-status-ok-tooltip = Conexiones que cumplen la política del grafo
edge-status-warning-tooltip = Conexiones fuera de una lista de permitidos
edge-status-forbidden-tooltip = Conexiones prohibidas por la política del grafo

## domain/output.rs — OutputRunState::label(), OutputStatus::summary()
output-state-inactive = Inactivo
output-state-starting = Iniciando
output-state-active = Activo
output-state-stopping = Deteniendo
output-state-reconnecting = Reconectando
output-state-paused = Pausado
output-state-unknown = Desconocido

## domain/role.rs — SceneRole::label()/description()
role-primary = Principal
role-secondary = Secundaria
role-module = Módulo
role-raw = Sin procesar
role-debug = Depuración
role-archive = Archivada
role-unassigned = Sin asignar
role-primary-desc = Escena conmutable en directo
role-secondary-desc = Escena válida, oculta de Directo de forma predeterminada
role-module-desc = Escena anidada reutilizable, no conmutable directamente
role-raw-desc = Escena contenedora de hardware o fuente
role-debug-desc = Escena de prueba temporal
role-archive-desc = Guardada para más adelante, oculta en Directo

## domain/mixer.rs — MixerMode / MixerGrouping labels
mixer-mode-active = Activo
mixer-mode-selected = Seleccionado
mixer-mode-pinned = Fijado
mixer-mode-active-desc = Sigue la escena de programa de OBS.
mixer-mode-selected-desc = Inspecciona la escena seleccionada sin seguir a OBS.
mixer-mode-pinned-desc = Mantiene estable la escena seleccionada mientras se opera.
mixer-grouping-scope = Ámbito
mixer-grouping-scene-path = Ruta de la escena
mixer-grouping-none = Ninguno

## domain/diagnostic.rs — DiagnosticSeverity label/count
diag-label-info = Información
diag-label-warning = Advertencias
diag-label-error = Errores
diag-count-info = { $count ->
    [one] { $count } elemento de información
   *[other] { $count } elementos de información
}
diag-count-warning = { $count ->
    [one] { $count } advertencia
   *[other] { $count } advertencias
}
diag-count-error = { $count ->
    [one] { $count } error
   *[other] { $count } errores
}

## ui/pages/inventory.rs
inventory-no-role-assigned = Sin rol asignado

## ui/presenters/diagnostics.rs — diagnostic message/suggestion templates
doctor-no-role = Esta escena aún no tiene rol.
doctor-no-role-suggestion = Abra Inventario y asigne un rol.
doctor-stale-entry = SceneDeck tiene ajustes guardados para una escena que ya no está en OBS.
doctor-stale-entry-suggestion = Elimínelos en Inventario, en «Escenas que ya no están en OBS».
doctor-protected-switchable = La escena protegida está en el rol conmutable «{ $role }».
doctor-protected-switchable-suggestion = Las escenas protegidas suelen ser bloques de construcción; considere Módulo o Sin procesar.
doctor-cycle = Referencia circular de escenas entre «{ $parent }» y «{ $child }».
doctor-cycle-suggestion = Elimine el bucle de escenas anidadas; OBS no puede representar ciclos.
doctor-edge-primary-debug = La escena Principal depende de una escena de Depuración. (→ «{ $child }»)
doctor-edge-primary-debug-suggestion = Elimine la escena de Depuración de la ruta en directo antes de salir al aire.
doctor-edge-primary-raw = La escena Principal envuelve directamente una fuente Sin procesar. (→ «{ $child }»)
doctor-edge-primary-raw-suggestion = Envuelva la fuente Sin procesar en una escena Módulo para facilitar la reutilización y la claridad.
doctor-edge-module-primary = El Módulo depende de una escena Principal, invirtiendo la jerarquía. (→ «{ $child }»)
doctor-edge-module-primary-suggestion = Los módulos deben ser bloques de construcción, no consumidores de escenas Principales.
doctor-edge-raw-nests = La escena Sin procesar anida otra escena. (→ «{ $child }»)
doctor-edge-raw-nests-suggestion = Las escenas Sin procesar deben ser contenedores de fuente terminales, sin escenas anidadas.
doctor-edge-forbidden = La dependencia de escena está prohibida por la política del grafo. (→ «{ $child }»)
doctor-edge-outside-policy = La dependencia de escena está fuera de la política del grafo configurada. (→ «{ $child }»)
doctor-edge-adjust-suggestion = Cambie cómo se anidan estas escenas, o cambie las reglas del grafo en el archivo de configuración de escenas y vuelva a importarlo.

## controller/app_controller.rs
controller-not-connected = No conectado a OBS
controller-output-journal-full = Demasiados comandos de OBS siguen esperando respuesta; este comando no se envió
controller-command-capacity-full = Demasiados comandos de OBS siguen en curso; este comando no se envió

## controller/state.rs — Page titles and ObsStatus labels
page-live = Directo
page-stats = Estadísticas
page-mixer = Mezclador
page-graph = Grafo
page-inventory = Inventario
page-doctor = Diagnóstico
page-settings = Preferencias
obs-status-disconnected = Desconectado
obs-status-connecting = Conectando…
obs-status-connected = Conectado
obs-status-error = Error

## presentation/config_notice.rs — config startup notices
config-first-launch = Aún no hay ajustes guardados. Se cargan los valores predeterminados.
config-read-failed = No se pudieron leer los ajustes: { $detail }
config-parse-failed = No se pudieron analizar los ajustes: { $detail }

## graph.rs

graph-page-title = Dependencias de escenas
graph-reset-tooltip = Restablecer la disposición del grafo
graph-edge-summary-count = { $label } { $count }

## mixer.rs

## Page chrome / empty state
mixer-empty-title = Sin datos del mezclador
mixer-empty-description = Conéctese a OBS para cargar las escenas y las fuentes de audio.
mixer-scenes-loading-title = Cargando escenas
mixer-scenes-loading-description = Esperando a que OBS informe de las escenas de esta colección.
mixer-no-scenes-title = Sin escenas
mixer-no-scenes-description = OBS no tiene escenas en esta colección. Cree una escena en OBS para mezclar su audio.
mixer-page-title = Mezclador
mixer-controls-title = Controles del mezclador
mixer-summary-title = Fuente actual del mezclador

## Control rows (ComboRow / EntryRow titles+subtitles)
mixer-mode-row-title = Modo
mixer-mode-row-subtitle = Activo sigue a OBS; Seleccionado y Fijado mantienen estable la escena elegida.
mixer-scene-row-title = Escena
mixer-scene-row-subtitle = Usado por los modos Seleccionado y Fijado.
mixer-scene-row-unset = Escena activa de OBS
mixer-grouping-row-title = Agrupar por
mixer-grouping-row-subtitle = Controla cómo se organizan a continuación las fuentes de audio.
mixer-search-row-title = Buscar

## Scene-loading / no-scene placeholders
mixer-no-scene-title = Ninguna escena seleccionada
mixer-no-scene-description = Elija una escena para cargar su audio del mezclador.
mixer-loading-title = Cargando audio del mezclador
mixer-loading-description = Cargando fuentes de audio de { $scene }.

## Audio-source empty states
mixer-current-scene-fallback = La escena actual
mixer-no-audio-sources-title = Sin fuentes de audio
mixer-no-audio-sources-description = { $scene } no tiene fuentes de audio de OBS configuradas que coincidan.
mixer-no-matching-title = Ninguna fuente de audio coincidente
mixer-no-matching-description = Ajuste el filtro de búsqueda para mostrar las fuentes de audio disponibles.

## Group titles
mixer-group-all-sources = Todas las fuentes
mixer-group-global-fallback = Global

## Error placeholder + retry
mixer-error-title = Audio del mezclador no disponible
mixer-error-description = No se pudieron cargar las fuentes de audio de { $scene }: { $message }
mixer-retry-button-label = Reintentar
mixer-retry-button-tooltip = Reintentar la carga del audio del mezclador

## Current-source summary row (source_summary / scene_target_summary)
mixer-summary-following-active = Siguiendo la escena activa de OBS: { $scene }
mixer-summary-no-scene-selected = Ninguna escena seleccionada
mixer-summary-selected-scene = Escena seleccionada: { $scene }
mixer-summary-pinned-scene = Escena fijada: { $scene }
mixer-summary-selected-fallback = No se ha definido una escena seleccionada; se usa la escena activa de OBS: { $scene }
mixer-summary-pinned-selected-fallback = No se ha definido una escena fijada; se usa la escena seleccionada: { $scene }
mixer-summary-pinned-active-fallback = No se han definido ni la escena fijada ni la seleccionada; se usa la escena activa de OBS: { $scene }

## doctor.rs — page chrome, summary row, and all-clear text for the Doctor
## page. Diagnostic finding messages themselves (`doctor-no-role`,
## `doctor-cycle*`, `doctor-edge-*`, etc.) already exist in
## src/ui/presenters/diagnostics.rs and are NOT redefined here.
doctor-page-title = Diagnóstico
doctor-summary-row-title = Diagnósticos
doctor-all-clear-title = No se encontraron problemas
doctor-all-clear-detail = Su configuración de escenas supera todas las comprobaciones.

## inventory.rs — page chrome, group titles, YAML import/export UI, and
## status messages. Role names/descriptions themselves are NOT redefined
## here — they already exist in src/domain/role.rs (`role-*`,
## `role-*-desc`, `role-unassigned`) and are reused directly via
## SceneRole::label()/description()/unassigned_label(). The already-present
## `inventory-no-role-assigned` message is also left untouched.
inventory-empty-state-title = Sin escenas
inventory-empty-state-description = Conéctese a OBS para cargar la lista de escenas.
inventory-scenes-group-title = Escenas de OBS
inventory-scenes-group-description = Asigne roles para controlar qué escenas aparecen en la página Directo.
inventory-stale-group-title = Escenas que ya no están en OBS
inventory-stale-group-description = SceneDeck tiene ajustes guardados para estas escenas, pero OBS ya no las tiene, o una escena renombrada ya usa su nombre. Los ajustes no se aplican. Elimina los que ya no necesites.
inventory-remove-stale-tooltip = Eliminar ajustes guardados
inventory-yaml-row-title = Archivo de configuración de escenas (YAML)
inventory-yaml-row-subtitle = Exporte o importe roles de escenas, etiquetas, marcas de protección y reglas del grafo.
inventory-yaml-filter-name = Archivos YAML
inventory-accent-clear-tooltip = Quitar el color de acento de la escena
inventory-drag-tooltip = Arrastre para reordenar la escena
inventory-accent-dialog-title = Color de acento de la escena
inventory-accent-choose-tooltip = Elija el color de acento de la escena

# Shared between the row's Export button, the export FileChooserNative's
# accept label, and (for Cancel) both the export and import dialogs.
inventory-export-button-label = Exportar
inventory-export-tooltip = Exportar la configuración de escenas a un archivo YAML
inventory-import-button-label = Importar
inventory-import-tooltip = Importar la configuración de escenas desde un archivo YAML
inventory-dialog-cancel-label = Cancelar

inventory-export-dialog-title = Exportar configuración de escenas
inventory-export-success = Configuración de escenas exportada a { $path }.
inventory-export-error = Error al exportar. Comprueba que puedes escribir en la carpeta elegida y vuelve a intentarlo. Detalles: { $error }
inventory-export-no-file = Error al exportar: no se seleccionó ningún archivo.

inventory-import-dialog-title = Importar configuración de escenas
inventory-import-error = Error al importar. Comprueba que el archivo es una exportación de configuración de escenas de SceneDeck y vuelve a intentarlo. Detalles: { $error }
inventory-import-no-file = Error al importar: no se seleccionó ningún archivo.

## window.rs

window-stream-live-tooltip = Transmitiendo en directo
window-about-tooltip = Acerca de SceneDeck
window-refresh-tooltip = Actualizar la página actual

window-status-connecting = Conectando con OBS…
window-connect-btn-connecting = Conectando…
window-status-connected = Conectado — OBS { $version }
window-connect-btn-disconnect = Desconectar
window-status-disconnected = Desconectado
window-connect-btn-connect = Conectar a OBS
window-live-disconnected-hint = Conéctese a OBS para usar los controles de Directo
window-current-scene = Escena actual: { $scene }
window-status-error = Error: { $error }
window-connect-btn-retry = Reintentar
window-obs-connection-failed = Fallo de conexión con OBS
window-toast-obs-error = Error de OBS: { $error }

window-output-kind-stream = Transmisión
window-output-kind-record = Grabación

window-sidebar-start-stream = Iniciar transmisión
window-sidebar-stop-stream = Detener transmisión
window-sidebar-start-recording = Iniciar grabación
window-sidebar-stop-recording = Detener grabación

window-selector-profile-label = Perfil
window-selector-profile-tooltip = Cambiar de perfil de OBS
window-selector-collection-label = Colección
window-selector-collection-tooltip = Cambiar de colección de escenas de OBS

## live.rs

live-start-stream-label = Iniciar transmisión
live-stop-stream-label = Detener transmisión
live-audio-section-label = Audio
live-disconnected-title = Conéctese a OBS para usar los controles de Directo
live-disconnected-detail = Use el control de conexión en la parte inferior de la barra lateral.
live-button-working = Procesando…
live-output-label = { $kind }: { $state }
live-output-label-with-elapsed = { $kind }: { $state } · { $elapsed }
live-scenes-no-primary-hint = No se encontraron escenas con rol Principal. Asigne roles en Inventario.
live-audio-empty-hint = No hay entradas de audio configuradas.
live-cancel-button-label = Cancelar
live-start-stream-confirm-heading = ¿Iniciar transmisión?
live-start-stream-confirm-body = OBS comenzará a enviar la transmisión en directo.
live-stop-stream-confirm-heading = ¿Detener transmisión?
live-stop-stream-confirm-body = OBS dejará de enviar la transmisión en directo.
live-start-recording-confirm-heading = ¿Iniciar grabación?
live-start-recording-confirm-body = OBS iniciará una nueva grabación.
live-start-recording-confirm-label = Iniciar grabación
live-stop-recording-confirm-heading = ¿Detener grabación?
live-stop-recording-confirm-body = OBS detendrá la grabación actual.
live-stop-recording-confirm-label = Detener grabación

## audio_card.rs
audio-card-mute-tooltip = Silenciar entrada
audio-card-source-path-tooltip = { $scope }: { $path }
audio-card-fader-tooltip = Control deslizante de volumen
audio-card-lock-tooltip = Bloquear el control deslizante de volumen
audio-card-fine-plus-tooltip = +1 dB
audio-card-fine-reset-tooltip = Restablecer a 0.0 dB
audio-card-fine-minus-tooltip = -1 dB
audio-card-meter-tooltip-title = Medidor de volumen: { $channels }
audio-card-meter-tooltip-zones = Verde por debajo de -20 dB · Amarillo hasta -9 dB · Rojo por encima, cerca del recorte
audio-card-meter-tooltip-indicators = Barra: nivel de pico con caída · Línea: pico más alto en 20 s · Punto: sonoridad · Base: nivel que llega del dispositivo
audio-card-meter-tooltip-waiting = Medidor de volumen: esperando niveles de OBS

## icon.rs
icon-none = Sin icono
icon-camera = Cámara
icon-desktop = Escritorio
icon-game = Juego
icon-film = Película
icon-images = Imágenes
icon-television = Televisión
icon-browser = Navegador
icon-terminal = Terminal
icon-code = Código
icon-chat = Chat
icon-guests = Invitados
icon-star = Estrella
icon-alert = Aviso
icon-break = Descanso
icon-countdown = Cuenta atrás
icon-start = Inicio
icon-pause = Pausa
icon-stop = Parada
icon-settings = Ajustes
icon-layers = Capas
icon-microphone = Micrófono
icon-headset = Auriculares con micrófono
icon-headphones = Auriculares
icon-speaker = Altavoz
icon-volume = Volumen
icon-music = Música
icon-instrument = Instrumento
icon-radio = Radio
icon-call = Llamada
icon-waveform = Forma de onda
inventory-scene-icon-tooltip = Elegir un icono para esta escena
mixer-input-icon-tooltip = Elegir un icono para esta fuente de audio

## meter.rs
audio-meter-channel-mono = Mono
audio-meter-channel-left = Izquierdo
audio-meter-channel-right = Derecho
audio-meter-channel-front-left = Frontal izquierdo
audio-meter-channel-front-right = Frontal derecho
audio-meter-channel-front-center = Frontal central
audio-meter-channel-lfe = LFE
audio-meter-channel-rear-left = Trasero izquierdo
audio-meter-channel-rear-right = Trasero derecho
audio-meter-channel-side-left = Lateral izquierdo
audio-meter-channel-side-right = Lateral derecho
audio-meter-channel-numbered = Canal { $index }

## hotkey.rs
hotkey-modifier-ctrl = Ctrl+
hotkey-modifier-alt = Alt+
hotkey-modifier-shift = Mayús+
hotkey-modifier-super = Súper+
hotkey-modifier-ctrl-alt = Ctrl+Alt+
hotkey-modifier-ctrl-shift = Ctrl+Mayús+
hotkey-style-plain = Solo el dígito
hotkey-style-ctrl = Ctrl + dígito
hotkey-style-alt = Alt + dígito
hotkey-style-shift = Mayús + dígito
hotkey-style-super = Súper + dígito
hotkey-style-ctrl-alt = Ctrl+Alt + dígito
hotkey-style-ctrl-shift = Ctrl+Mayús + dígito
hotkey-style-leader = Tecla líder y luego dígito
hotkey-leader-space = Espacio
hotkey-leader-comma = Coma
hotkey-leader-semicolon = Punto y coma
hotkey-leader-backslash = Barra invertida
hotkey-leader-grave = Acento grave
hotkey-shortcut-leader = { $leader } y luego { $digit }
hotkey-hint-plain = Pulsa 1 … 0
hotkey-hint-modifier = Pulsa { $modifier }1 … 0
hotkey-hint-leader = Pulsa { $leader } y luego 1 … 0
hotkey-hint-leader-armed = Líder activo — pulsa 1 … 0
hotkey-hint-empty-slot = No hay escena en la posición { $slot }

## scene_card.rs
scene-card-tooltip = { $status } ({ $role })
scene-card-tooltip-with-hotkey = { $status } ({ $role }) · { $hotkey }
scene-card-role-suffix = Escena { $role }
scene-card-tooltip-ready = Cambiar a esta escena

## status_bar.rs
status-bar-stream-inactive = Transmisión: Inactiva
status-bar-record-inactive = Grabación: Inactiva
status-bar-fps-placeholder = FPS —
status-bar-cpu-placeholder = CPU —
status-bar-bitrate-placeholder = Tasa de bits —
status-bar-fps = FPS { $value }
status-bar-cpu = CPU { $value }%
status-bar-bitrate = Tasa de bits { $value } kbps
status-bar-dropped = { $count ->
    [one] { $count } descartado
   *[other] { $count } descartados
}
status-bar-dropped-placeholder = Descartados —

## settings.rs

settings-page-title = Preferencias
settings-appearance-title = Apariencia
settings-appearance-description = Las aplicaciones de GNOME deberían seguir el estilo del sistema de forma predeterminada.
settings-theme-mode-system = Sistema
settings-theme-mode-light = Claro
settings-theme-mode-dark = Oscuro
settings-color-scheme-title = Esquema de color
settings-color-scheme-subtitle = Seguir la preferencia del sistema o forzar claro / oscuro
settings-motion-title = Movimiento
settings-motion-subtitle = Cuánto se anima la interfaz. Los indicadores en directo siguen siendo legibles en todos los niveles.
settings-motion-full = Completo
settings-motion-reduced = Reducido
settings-motion-off = Desactivado
settings-theme-title = Tema
settings-theme-status-title = Estado del tema
settings-theme-status-initial = Tema cargado.
settings-failed-to-save = Error al guardar: { $err }
settings-custom-css-title = CSS personalizado
settings-custom-css-subtitle = Cargar archivos CSS de usuario independientes para el modo claro y el oscuro
settings-custom-light-css-title = Ruta del CSS claro personalizado
settings-custom-dark-css-title = Ruta del CSS oscuro personalizado
settings-reload-css-title = Recargar CSS personalizado
settings-reload-css-subtitle = Reaplicar el tema seleccionado y el archivo CSS personalizado claro/oscuro correspondiente.
settings-reload-button = Recargar
settings-language-title = Idioma
settings-language-description = Los cambios surten efecto después de reiniciar SceneDeck.
settings-display-language-title = Idioma de la interfaz
settings-display-language-subtitle = Elija un idioma o siga la configuración regional del sistema.
language-system-default = Predeterminado del sistema
settings-language-status-title = Estado del idioma
settings-language-status-initial = Reinicie para aplicar un cambio de idioma.
settings-language-saved = Idioma guardado. Reinicie SceneDeck para aplicarlo.
settings-obs-connection-title = Conexión con OBS
settings-host-title = Host
settings-port-title = Puerto
settings-password-title = Contraseña (opcional)
settings-obs-status-title = Estado de OBS
settings-saved = Preferencias guardadas.
settings-password-saved = Contraseña guardada en el llavero.
settings-password-local = No hay un servicio de secretos en ejecución. Las contraseñas guardadas quedan en un archivo local privado, sin cifrar.
settings-keyring-error = Error del llavero: { $err }
settings-output-safety-title = Seguridad de salida
settings-output-safety-description = Confirmaciones opcionales para acciones críticas de transmisión y grabación.
settings-confirm-start-stream-title = Confirmar inicio de transmisión
settings-confirm-start-stream-subtitle = Preguntar antes de iniciar la transmisión en directo.
settings-confirm-stop-stream-title = Confirmar detención de transmisión
settings-confirm-stop-stream-subtitle = Preguntar antes de detener la transmisión en directo.
settings-confirm-start-recording-title = Confirmar inicio de grabación
settings-confirm-start-recording-subtitle = Preguntar antes de iniciar una grabación.
settings-confirm-stop-recording-title = Confirmar detención de grabación
settings-confirm-stop-recording-subtitle = Preguntar antes de detener una grabación.
settings-hotkeys-title = Atajos de escena
settings-hotkeys-description = Cambia de escena en Directo desde el teclado. Las posiciones siguen el orden de escenas definido en Inventario.
settings-hotkeys-enabled-title = Activar atajos de escena
settings-hotkeys-enabled-subtitle = Las teclas numéricas cambian las tarjetas de escena de Directo, en el orden en que aparecen.
settings-hotkeys-style-title = Combinación de teclas
settings-hotkeys-style-subtitle = Qué teclas cambian de escena. Los dígitos sueltos se desactivan mientras un campo de texto tiene el foco.
settings-hotkeys-leader-title = Tecla líder
settings-hotkeys-leader-subtitle = Primera tecla del atajo de dos pulsaciones, al estilo de vim.
settings-hotkeys-timeout-title = Tiempo de espera del líder
settings-hotkeys-timeout-subtitle = Cuánto espera el líder a su dígito, en milisegundos.
settings-hotkeys-preview-title = Asignaciones actuales
settings-hotkeys-preview-subtitle = { $count ->
    [one] { $first } cambia la primera escena de Directo.
   *[other] { $first } … { $last } cambian las primeras { $count } escenas de Directo.
}
settings-hotkeys-preview-disabled = Los atajos de escena están desactivados.
settings-obs-not-connected = No conectado a OBS.
settings-obs-connecting = Conectando con OBS…
settings-obs-connected = Conectado — OBS { $version }
settings-obs-error = Error: { $err }
settings-theme-loaded = { $theme } cargado ({ $variant }).
settings-theme-loaded-with-warnings = Tema cargado con advertencias.
theme-variant-light = Claro
theme-variant-dark = Oscuro

## theme.rs

theme-adwaita-default-name = Adwaita predeterminado
theme-adwaita-default-desc = Estilo neutro que sigue los valores predeterminados de GNOME.
theme-scenedeck-dark-name = SceneDeck Oscuro
theme-scenedeck-dark-desc = Un tema de consola oscuro reservado para la operación en directo.
theme-scenedeck-light-name = SceneDeck Claro
theme-scenedeck-light-desc = Un tema de consola claro y nítido con contraste moderado.
theme-obs-name = OBS
theme-obs-desc = El aspecto predeterminado de OBS Studio, interpretado con libadwaita.
theme-obsidian-name = Obsidiana
theme-obsidian-desc = Superficies de grafito de alta legibilidad con acentos fríos.
theme-nord-name = Nord
theme-nord-desc = Superficies frías azul-grisáceas con acentos de tono escarcha.
theme-dracula-inspired-name = Inspirado en Dracula
theme-dracula-inspired-desc = Una paleta oscura y expresiva que usa CSS original.
theme-solarized-dark-name = Solarized Oscuro
theme-solarized-dark-desc = Contraste de bajo resplandor con acentos turquesa y ámbar.
theme-high-contrast-name = Alto contraste
theme-high-contrast-desc = Contornos y contraste más marcados para controles críticos.
theme-stream-red-name = Rojo transmisión
theme-stream-red-desc = Acentos rojos orientados a la retransmisión para los estados en directo.
theme-studio-purple-name = Púrpura estudio
theme-studio-purple-desc = Acentos púrpura controlados sin dominar las superficies.
theme-ubuntu-violet-name = Violeta Ubuntu
theme-ubuntu-violet-desc = Superficies violeta inspiradas en Ubuntu con un acento cálido en directo.
theme-custom-css-read-failed = No se pudo leer el CSS personalizado desde { $path }: { $err }
theme-custom-css-no-matching-file = El CSS personalizado está activado, pero no hay ningún archivo claro/oscuro correspondiente configurado.
theme-custom-css-path-not-absolute = Las rutas del CSS personalizado deben ser absolutas. Escribe la ruta completa, empezando por /, en Preferencias.
theme-css-no-display = { $label } no se cargó porque no hay ninguna pantalla de GTK disponible.
theme-css-parse-error = Error al analizar el CSS de { $label }: { $message }
## stats.rs — live streaming telemetry
stats-page-title = Estadísticas de emisión
stats-page-subtitle = Telemetría en directo consultada a OBS una vez por segundo mientras hay conexión.
stats-gauge-fps = FPS
stats-gauge-frame-time = Tiempo por fotograma (ms)
stats-gauge-dropped = Fotogramas perdidos
stats-gauge-congestion = Congestión
stats-chart-fps = Fotogramas por segundo
stats-chart-frame-time = Tiempo medio de renderizado por fotograma (ms)
stats-chart-output-skipped = Fotogramas de salida omitidos por muestra
stats-chart-render-skipped = Fotogramas de renderizado perdidos por muestra
stats-card-render-frames = Fotogramas de renderizado perdidos
stats-card-output-frames = Fotogramas de salida omitidos
stats-card-stream-frames = Fotogramas perdidos en la emisión
stats-card-frame-time = Tiempo medio de renderizado por fotograma
stats-card-cpu = Uso de CPU de OBS
stats-card-memory = Uso de memoria de OBS
stats-card-bitrate = Tasa de bits de la emisión
stats-value-placeholder = —
stats-value-frames = { $skipped } de { $total } ({ $percent } %)
stats-value-ms = { $value } ms
stats-value-percent = { $value } %
stats-value-mb = { $value } MB
stats-value-kbps = { $value } kb/s

## Ayuda, incorporación y mensajes añadidos en la versión 0.4.
page-help = Ayuda
config-parse-failed-backed-up = No se pudieron analizar los ajustes: { $detail } — el archivo se conservó en { $path } y se cargaron los valores predeterminados.
config-newer-version = Los ajustes se guardaron con una versión más reciente de SceneDeck (versión de ajustes { $version }). Se cargaron, pero los cambios no se guardarán, para que los ajustes más recientes queden intactos.
config-symlinked = config.json es un enlace simbólico. SceneDeck no sigue enlaces simbólicos, así que se cargaron los valores predeterminados y los cambios no se guardarán. Sustituye el enlace por un archivo normal para conservar tus ajustes.
registry-startup-failed = No se pudo leer la organización de escenas guardada: { $detail } — se muestran los valores predeterminados y el archivo no se modifica.
app-startup-reader-failed = la lectura de los archivos guardados se detuvo de forma inesperada
stats-popout-button = Abrir las estadísticas en una ventana aparte

## ui/pages/help.rs — guía de incorporación. Los cuerpos tienen varias líneas
## a propósito: cada línea se muestra por separado dentro de un tema desplegable.
help-page-title = Ayuda e introducción
help-hero-title = Bienvenido a SceneDeck
help-hero-description = Una superficie de control nativa para Linux destinada a OBS Studio. Esta guía explica la primera conexión, cómo limitar la página Directo a las escenas que realmente usa y para qué sirve cada página de la barra lateral. Despliegue un tema para leerlo.
help-expand-hint = Pulse un tema para desplegarlo.

help-open-settings = Abrir Preferencias
help-open-inventory = Abrir Inventario
help-open-doctor = Abrir Diagnóstico
help-open-live = Abrir Directo
help-open-mixer = Abrir Mezclador
help-open-graph = Abrir Grafo
help-open-stats = Abrir Estadísticas

help-group-start-title = Primeros pasos
help-group-start-description = El camino más corto desde una instalación nueva hasta el primer cambio de escena.

help-quickstart-title = Cinco pasos para cambiar de escena por primera vez
help-quickstart-subtitle = Sígalos en orden la primera vez
help-quickstart-body =
    1. En OBS Studio, abra Herramientas → Ajustes del servidor WebSocket y marque «Activar servidor WebSocket». Deje OBS abierto.
    2. En ese mismo diálogo de OBS, pulse «Mostrar información de conexión» y anote el puerto del servidor (4455 de forma predeterminada) y la contraseña del servidor.
    3. En SceneDeck, abra Preferencias e introduzca el anfitrión, el puerto y la contraseña. Mantenga 127.0.0.1 como anfitrión cuando OBS se ejecute en este mismo equipo.
    4. Pulse Conectar en la parte inferior de la barra lateral. La línea de estado situada encima del botón se volverá verde y mostrará «Conectado».
    5. Abra Inventario y asigne el rol «Principal» a las escenas que quiera usar durante una emisión. Esas escenas —y solo esas— se convertirán en tarjetas de la página Directo.

help-concepts-title = Cómo entiende SceneDeck su configuración
help-concepts-subtitle = Los roles, la organización guardada y lo que nunca modifica OBS
help-concepts-body =
    Las conexiones guardadas tienen credenciales separadas. Cada conexión, dirección y colección de escenas tiene su propio espacio de trabajo.
    Los roles, etiquetas, favoritos, orden, colores, iconos y vistas de baraja son organización local; no modifican las escenas de OBS. La búsqueda y las vistas guardadas no cambian las acciones asignadas.
    Los UUID conocidos conservan los metadatos al renombrar. Un reemplazo con otro UUID no hereda esa identidad.

help-group-connect-title = Conexión con OBS
help-group-connect-description = En este equipo o al otro lado de la sala.

help-connect-local-title = Conexión con OBS en este equipo
help-connect-local-subtitle = El caso predeterminado: anfitrión 127.0.0.1, puerto 4455
help-connect-local-body =
    127.0.0.1 es la dirección que usa un equipo para comunicarse consigo mismo, por lo que es el anfitrión correcto cuando OBS y SceneDeck se ejecutan en el mismo equipo.
    El puerto debe coincidir con el puerto del servidor de los ajustes del servidor WebSocket de OBS. OBS usa 4455 salvo que lo haya cambiado.
    Si «Activar autenticación» está marcado en OBS, pegue la contraseña en Preferencias → Contraseña. SceneDeck la guarda en el servicio de secretos del escritorio (GNOME Keyring o KWallet) cuando ese servicio está en ejecución, nunca en config.json. Si ningún servicio de secretos puede arrancar, la contraseña sigue siendo opcional y una copia queda en un archivo local privado. Ese archivo no está cifrado.
    Pulse Conectar en la barra lateral o pulse Ctrl+R en cualquier momento para volver a conectarse.

help-connect-remote-title = Conexión con OBS en otro equipo
help-connect-remote-subtitle = El PC de emisión en una esquina y el control desde su portátil
help-connect-remote-body =
    Esta es la configuración con dos equipos: OBS se ejecuta en el equipo que captura y codifica, y SceneDeck en el equipo que tiene delante. Ambos deben estar en la misma red.
    En el equipo con OBS, vaya a Herramientas → Ajustes del servidor WebSocket, marque «Activar servidor WebSocket» y «Activar autenticación», y establezca una contraseña que pueda escribir. No desactive la autenticación: de lo contrario, cualquiera en la red que pueda acceder al puerto podría iniciar y detener la emisión.
    Busque la dirección del equipo con OBS en ese mismo equipo. En Linux, ejecute `ip addr` y busque una dirección como 192.168.1.42; en Windows, ejecute `ipconfig` y consulte la dirección IPv4; en macOS, aparece en Ajustes del Sistema → Red. Es la dirección del equipo, no la de OBS.
    Permita el puerto en el cortafuegos del equipo con OBS. En Linux con ufw, use `sudo ufw allow 4455/tcp`; en Windows, permita OBS en el Firewall de Windows Defender para redes privadas.
    En las Preferencias de SceneDeck, introduzca esa dirección como anfitrión (por ejemplo, 192.168.1.42), mantenga el puerto 4455 y pegue la contraseña. Pulse Conectar.
    Es preferible conectar por cable el equipo con OBS. Los cambios de escena por Wi-Fi funcionan, pero un paquete perdido retrasa el corte.
    Un consejo que puede salvar una emisión: reserve una dirección fija para el equipo con OBS en los ajustes DHCP del enrutador, para que el anfitrión guardado siga funcionando después de reiniciar.

help-connect-share-title = Permitir que un copresentador o moderador controle el panel
help-connect-share-subtitle = Un segundo SceneDeck conectado al mismo equipo
help-connect-share-body =
    El servidor WebSocket de OBS admite varios clientes a la vez, por lo que otra persona en un segundo equipo puede ejecutar su propia copia de SceneDeck contra la misma configuración: es el mismo proceso del tema anterior, realizado dos veces.
    No hay inicios de sesión por persona: quien tenga el anfitrión, el puerto y la contraseña en sus Preferencias tendrá exactamente el mismo control que usted, incluido iniciar y detener la emisión. Entrégueselos solo a alguien a quien confiaría su sesión de OBS.
    Limite primero lo que verá. Los roles y las escenas ocultas se guardan en el Inventario local, no en OBS; configúrelos en su equipo, exporte el archivo de configuración de escenas desde Inventario y pida a su colaborador que lo importe, en lugar de empezar con una lista completa sin filtrar.
    No redirija el puerto WebSocket a Internet para dar acceso a un colaborador remoto. Conecten ambos equipos a la misma VPN o red de Tailscale, o encaminen la conexión mediante SSH y establezca como anfitrión la dirección del túnel.
    Todas las personas conectadas ven el mismo estado en directo: un cambio de escena o un movimiento de regulador desde cualquiera de los equipos aparece de inmediato en ambos, igual que si compartieran el mismo teclado.

help-connect-trouble-title = Cuando Conectar no funciona
help-connect-trouble-subtitle = Lea el error y revise esta lista en orden
help-connect-trouble-body =
    «Conexión rechazada» casi siempre significa que el servidor WebSocket no está activado en OBS o que el puerto no coincide. Compruebe ambos en Herramientas → Ajustes del servidor WebSocket.
    Si la conexión se queda esperando y después agota el tiempo, normalmente un cortafuegos está descartando el tráfico o la dirección del anfitrión pertenece a otro equipo.
    «Error de autenticación» significa que la contraseña es incorrecta. Vuelva a introducirla en Preferencias; el campo es de solo escritura, por lo que parece vacío aunque haya una contraseña guardada.
    ¿No aparece nada en el estado de la barra lateral? Confirme que OBS se está ejecutando y que no está bloqueado por uno de sus propios diálogos modales.
    SceneDeck se vuelve a conectar automáticamente tras perder el enlace, y Ctrl+R fuerza un intento inmediato.

help-group-scenes-title = Organización de las escenas
help-group-scenes-description = La página Directo debe mostrar lo que usa y nada más.

help-scenes-hide-title = Ocultar escenas que nunca muestra en directo
help-scenes-hide-subtitle = La opción más útil para configurar primero
help-scenes-hide-body =
    Una configuración de OBS en uso acumula escenas que solo existen para anidarse en otras, o que se crearon para una prueba y nunca se eliminaron. Mostrarlas en una superficie de control en directo facilita un corte equivocado.
    SceneDeck solo muestra una tarjeta en Directo para las escenas cuyo rol es Principal. Los demás roles se ocultan, así que «ocultar una escena» consiste simplemente en asignarle cualquier rol distinto de Principal.
    Abra Inventario. Cada escena de OBS tiene una fila con un selector de rol a la derecha.
    Asigne Principal al pequeño grupo de escenas que realmente muestra durante una emisión. Para el resto, elija: Secundaria (una escena real que puede necesitar, pero no quiere en Directo), Módulo (una superposición o rótulo que solo se anida en otra escena), Sin procesar (una cámara o captura básica), Depuración (una escena de prueba) o Archivada (guardada para más adelante y apartada).
    Las escenas sin rol tampoco aparecen en Directo, por lo que dejarlas Sin asignar también las oculta. Aun así, es mejor asignar un rol a propósito: la página Diagnóstico marca las escenas Sin asignar para que detecte las nuevas.
    El cambio se aplica de inmediato: vuelva a Directo y la tarjeta habrá desaparecido. Nada ha cambiado en OBS.

help-scenes-order-title = Orden, colores e iconos
help-scenes-order-subtitle = Haga que la tarjeta correcta sea la más evidente
help-scenes-order-body =
    Arrastre una escena desde el tirador situado a la izquierda de su fila en Inventario para definir el orden. Las tarjetas de Directo y los atajos numéricos siguen ese orden, por lo que la tarjeta que activa con 1 es la primera.
    El selector de color de acento tiñe la tarjeta de esa escena en Directo. Reserve un color intenso para las escenas importantes —la escena «estamos en directo» o la lectura del patrocinador— para encontrarlas de un vistazo.
    El selector de iconos situado a la izquierda de cada fila añade un símbolo a la tarjeta de Directo. Hay treinta iconos disponibles, además de una opción «sin icono» para quitarlo.
    El orden, los colores y los iconos se guardan en SceneDeck, no en OBS.

help-scenes-registry-title = Copia de seguridad y traslado de la configuración
help-scenes-registry-subtitle = La fila del archivo de configuración de escenas en Inventario
help-scenes-registry-body =
    Inventario exporta el espacio de trabajo del programa seleccionado a un archivo de configuración de escenas (YAML), incluidas vistas, acciones, reglas de comprobación y preajustes de audio. Importar sustituye la organización de este espacio, no otros espacios ni las credenciales de OBS.
    Los atajos y acciones rápidas importados empiezan desactivados. Revisa las identidades antes de activarlos. Los UUID siguen los cambios de nombre; el mismo nombre con otro UUID es otro destino. Puedes eliminar en Inventario los ajustes de escenas que ya no están en OBS.

help-group-operate-title = Durante una emisión
help-group-operate-description = Las páginas que realmente usa mientras emite.

help-live-title = La página Directo
help-live-subtitle = Muro de escenas, Studio, audio y salidas
help-live-body =
    Live es un muro de escenas. Miniaturas de escenas en Ajustes añade imágenes sombreadas y tarjetas más grandes; al desactivarlo vuelven los mosaicos compactos.
    En modo directo, las tarjetas y los atajos cambian Programa. El interruptor Studio de la barra superior sigue a OBS: las tarjetas preparan Vista previa y Transición la pasa a Programa. La transición y la duración admitida solo aparecen en modo Studio.
    Expanda la franja de audio bajo las escenas para ver más controles o abra Mezclador. Emisión, grabación, búfer de repetición y cámara virtual comparten una barra de salida.
    Fuentes en la barra superior abre la visibilidad y los ajustes detallados. Inspeccionar una escena allí nunca cambia Programa.
    ¿No aparecen tarjetas al conectar? Asigne el rol Principal en Inventario a las escenas que quiera en Live.

help-hotkeys-title = Cambiar de escena con el teclado
help-hotkeys-subtitle = Ctrl+1 … Ctrl+0 de forma predeterminada y configurable
help-hotkeys-body =
    Las diez primeras escenas conmutables en el orden guardado del Inventario reciben los dígitos 1–9 y luego 0. Cada tarjeta visible muestra su dígito asignado; la indicación de escena muestra la combinación configurada.
    La búsqueda, las vistas guardadas y mostrar favoritas primero no cambian los números. Un atajo puede activar una escena oculta por el filtro. Reordenar el Inventario sin filtros cambia las asignaciones.
    Preferencias → Atajos de escena permite elegir cómo se pulsa el dígito. Un modificador más el dígito (Ctrl de forma predeterminada) evita activaciones accidentales al escribir. El dígito solo es la opción más rápida. El estilo de tecla líder funciona como en vim: pulse la tecla líder, suéltela y pulse el dígito; el texto mostrará «Líder activo» mientras espera.
    Los atajos de escenas solo funcionan en Live y se suspenden cuando un campo de texto tiene el foco. Un dígito sin escena asignada indica un espacio vacío sin cambiar de escena.

help-audio-title = Audio: la página Mezclador y los medidores
help-audio-subtitle = Qué indican las barras de colores
help-audio-body =
    La franja compacta de audio de Live se expande para ajustes rápidos; Mezclador ofrece los faders completos. Primero aparecen los dispositivos globales de OBS y después las fuentes de audio de la escena actual, incluidas escenas anidadas y grupos.
    Los modos del Mezclador determinan el audio de qué escena está viendo. Activo sigue la escena de programa de OBS. Seleccionado carga una escena y permanece en ella. Fijado mantiene una escena elegida como objetivo permanente mientras OBS avanza.
    El medidor junto a cada regulador va de -60 dB abajo a 0 dB arriba y usa los umbrales de OBS: verde por debajo de -20 dB para música y fondo, amarillo de -20 a -9 dB para voz y rojo por encima de -9 dB, donde empieza la saturación. Nada debe permanecer en rojo.
    Una columna indica una fuente mono; dos indican estéreo, izquierda y después derecha. Si solo se mueve la columna izquierda, la mitad de sus espectadores no oirá esa fuente.
    La línea sobre el relleno muestra el pico más alto de los últimos veinte segundos, la forma más rápida de detectar una saturación que se le haya escapado. El cuadrado de la parte inferior muestra el nivel que llega del dispositivo antes del regulador; si es demasiado alto, mover el regulador no lo corregirá.
    El botón de bloqueo de una tarjeta solo inmoviliza el control deslizante de SceneDeck. No bloquea nada en OBS.

help-outputs-title = Emisión, grabación, repetición y cámara virtual
help-outputs-subtitle = Y las confirmaciones que evitan accidentes
help-outputs-body =
    La barra de salida de Live reúne emisión, grabación, búfer de repetición y cámara virtual. Más controles de salida abre pausa/reanudación, división de archivo/capítulos y resultados recientes.
    Ajustes → Seguridad de salida controla las confirmaciones al iniciar y detener emisiones y grabaciones. Detener requiere confirmación de forma predeterminada.
    Los eventos y las observaciones actualizadas de OBS determinan el estado mostrado. Una solicitud aceptada no demuestra por sí sola que una salida se haya iniciado o que se haya guardado un archivo. Las rutas pertenecen al equipo de OBS.

help-group-inspect-title = Comprobación de la configuración
help-group-inspect-description = Detecte la sorpresa antes de que ocurra en directo.

help-doctor-title = Diagnóstico
help-doctor-subtitle = Problemas estructurales ordenados por gravedad
help-doctor-body =
    Diagnóstico lee la lista de escenas, las asignaciones de roles y el anidamiento, y clasifica lo que parece incorrecto como Errores, Advertencias e Información.
    Entre los hallazgos habituales están las escenas sin rol, las escenas recordadas que ya no existen en OBS, los anidamientos circulares y las escenas anidadas en una dirección que sus roles no permiten.
    Se vuelve a ejecutar cada vez que abre la página, y el botón Volver a ejecutar lo fuerza.
    Conviene revisarlo después de cualquier cambio en la configuración de OBS y una vez más antes de emitir.

help-graph-title = Grafo
help-graph-subtitle = Qué escenas contiene cada escena
help-graph-body =
    Anidar una escena dentro de otra permite crear superposiciones y diseños compartidos en OBS, pero también puede hacer que una escena dependa de algo que había olvidado.
    Grafo enumera cada escena principal y su contenido, y compara cada relación con las reglas de sus roles: correcta, dudosa o prohibida.
    Úselo para responder «¿qué se romperá si cambio esta escena?» antes de modificarla.

help-stats-title = Estadísticas
help-stats-subtitle = Si el equipo mantiene el ritmo
help-stats-body =
    Los indicadores de FPS, tiempo de renderizado por fotograma, fotogramas perdidos y congestión de red se vuelven ámbar y después rojos a medida que empeora cada valor: los fotogramas perdidos avisan al 1 % y la congestión al 30 %.
    Los gráficos de tendencias conservan aproximadamente los últimos dos minutos y los gráficos de barras muestran cuándo se perdieron fotogramas, no un total acumulado, para distinguir un mal momento aislado de una tendencia.
    Las muestras se recogen durante todo el tiempo que permanece conectado, por lo que abrir Estadísticas a mitad de una emisión muestra los minutos anteriores en vez de empezar vacío.
    Los contadores de fotogramas proceden de OBS y se restablecen cuando se reinicia OBS o la salida de emisión.

help-group-personalise-title = Personalización
help-group-personalise-description = Apariencia, idioma y ubicación de sus archivos.

help-appearance-title = Temas y apariencia
help-appearance-subtitle = Incluido un aspecto acorde con el propio OBS
help-appearance-body =
    El esquema de color sigue de forma predeterminada la preferencia clara u oscura del escritorio, aunque puede forzar una de ellas.
    Los temas son familias adaptadas a los modos claro y oscuro: elija una y se aplicará la variante correspondiente al esquema de color actual. La familia OBS imita el aspecto de OBS Studio para que la superficie de control no desentone con la aplicación que controla.
    El CSS personalizado admite archivos claros y oscuros separados, por lo que también sigue el esquema de color. Recargar CSS personalizado aplica los cambios sin reiniciar.
    Movimiento controla cuánto se anima la interfaz; establézcalo en Reducido o Desactivado si el movimiento distrae o el equipo está ocupado.

help-files-title = Dónde guarda SceneDeck sus datos
help-files-subtitle = Ajustes, organización guardada y contraseña de OBS
help-files-body =
    config.json guarda ajustes y conexiones en $XDG_CONFIG_HOME/scenedeck (normalmente ~/.config/scenedeck). show-workspaces.json guarda la organización por espacio; registry.json se conserva y se adopta una sola vez.
    bookmarks.json guarda notas. El historial opcional session-history.json está en $XDG_STATE_HOME/scenedeck (normalmente ~/.local/state/scenedeck).
    Las contraseñas permanecen en el servicio de secretos del escritorio cuando está en ejecución, separadas por conexión. Si no puede arrancar, quedan en un archivo local privado sin cifrar, junto a config.json. Las exportaciones JSON/YAML no incluyen credenciales. Copia los archivos necesarios y transfiere las contraseñas por separado.

help-shortcuts-title = Atajos de teclado
help-shortcuts-subtitle = La lista completa
help-shortcuts-body =
    F1 — abrir esta guía.
    Ctrl+R — volver a conectarse a OBS.
    Ctrl+, — abrir Preferencias.
    Ctrl+Q — salir de SceneDeck.
    Ctrl+1 … Ctrl+0 en Live — activar la escena asignada a esa posición del Inventario, aunque esté filtrada. Configura la combinación en Ajustes → Atajos de escenas.
    { palette-title }

## ui/window.rs — diálogo de bienvenida del primer inicio
welcome-dialog-heading = Bienvenido a SceneDeck
welcome-dialog-body = Parece que esta es la primera vez que inicia la aplicación. La página Ayuda explica cómo conectarse a OBS —también si OBS está en otro equipo— y cómo limitar la página Directo a las escenas que realmente usa. Solo lleva un par de minutos y evita algunos errores.
welcome-dialog-later = Ahora no
welcome-dialog-open = Leer la guía
window-help-tooltip = Guía de ayuda e introducción

# OBS controls and accessible alternatives
window-stop-disconnect-label = Detener emisión/grabación y desconectar
window-stop-stream-disconnect-label = Detener emisión y desconectar
window-stop-record-disconnect-label = Detener grabación y desconectar
disconnect-confirm-heading = ¿Detener la emisión y la grabación antes de desconectar?
disconnect-confirm-body = Emisión: { $stream }. Grabación: { $recording }. Las emisiones y grabaciones activas se detendrán antes de que SceneDeck se desconecte. Esta acción no detiene el búfer de repetición ni la cámara virtual.
live-scenes-obs-empty = OBS no tiene escenas en esta colección. Crea una escena en OBS y actualiza SceneDeck.
live-organize-scenes = Organizar escenas
mixer-secondary-options = Agrupación y búsqueda
inventory-move-up = Subir { $scene }
inventory-move-down = Bajar { $scene }
graph-relationship-list = Relaciones entre escenas — lista legible
graph-no-dependencies = No hay dependencias de escenas anidadas
audio-source-mute = Silenciar { $source }
audio-source-lock = Bloquear el control local de { $source }
audio-source-volume = Volumen de { $source }
audio-source-meter = Medidor de picos de audio de { $source }
audio-meter-no-level = Sin nivel visible
audio-meter-no-observation = No se ha registrado ningún nivel de audio

# Session activity

workflow-check-item = Visibilidad de la fuente
workflow-activity-requested = Solicitado
workflow-activity-observed = Observado
workflow-activity-failed = Fallido
workflow-activity-connection = Conexión


# Native OBS inspector
control-refresh = Actualizar las observaciones de OBS
control-inspection-note = Inspecciona cualquier escena sin cambiar Programa. Los cambios de visibilidad afectan a la escena o al grupo que contiene el elemento.
control-disconnected = Conéctese a OBS para inspeccionar fuentes.
control-loading = Consultando el estado de OBS…
control-observed = Última observación: hace { $seconds ->
    [one] { $seconds } segundo
   *[other] { $seconds } segundos
    }. Actualiza antes de confiar en este estado.
control-scene-selector = Escena que inspeccionar — no cambia Programa
control-request-hint = Actualiza para cargar los controles nativos de OBS y la visibilidad de las fuentes.
control-resume = Reanudar grabación
control-pause = Pausar grabación
control-split = Dividir archivo de grabación
control-replay-stop = Detener búfer de repetición
control-replay-start = Iniciar búfer de repetición
control-replay-save = Guardar repetición
control-camera-stop = Detener cámara virtual
control-camera-start = Iniciar cámara virtual
control-chapter-name = Nombre del capítulo de la grabación
control-chapter = Crear capítulo
control-source-search = Buscar fuentes o rutas de escenas contenedoras
control-inspect-source = Inspeccionar ajustes y uso de la fuente
control-hidden-parent = Un elemento superior está oculto. Activar solo este elemento puede no hacerlo visible.
control-sources-empty = No se han encontrado elementos de escena en esta observación.
control-shared-source = El audio, los filtros, los medios y el texto afectan a esta fuente en todos sus usos. La visibilidad corresponde a la escena o al grupo que la contiene.
control-used-in = Se usa en — rutas estructurales
control-program = Programa: { $scene }
control-preview = Vista previa: { $scene }
control-take = Transición
control-transition = Transición de escena actual
control-duration = Duración de la transición en milisegundos
control-apply = Aplicar
control-studio = Estudio y transición
control-scene-mode-changed = El modo Estudio ha cambiado; actualiza antes de activar la escena. La acción no se ha reintentado.
control-filters = Filtros de la fuente
control-text-file = Esta fuente de texto lee un archivo. Edita el archivo en el equipo de OBS.
control-text-save = Guardar texto en OBS
control-text = Fuente de texto integrada
control-media-play = Reproducir
control-media-pause = Pausar
control-media-stop = Detener
control-media-restart = Reiniciar
control-media-previous = Anterior
control-media-next = Siguiente
control-media-seconds = Posición del medio en segundos
control-media-seek = Ir a la posición
control-media = Reproducción multimedia
control-monitor-host = La monitorización de audio se reproduce en el equipo de OBS, no a través de SceneDeck.
control-monitor-off = Monitorización desactivada
control-monitor-only = Solo monitorización — silenciar salida
control-monitor-output = Monitorización y salida
control-audio-sync = Desfase de sincronización de audio (milisegundos)
control-audio-balance = Balance (0 = izquierda, 0,5 = centro, 1 = derecha)
control-audio-track = Pista de audio { $track }
control-audio-tracks = Asignación de pistas de audio
control-advanced-audio = Audio avanzado de la fuente
activity-named = { $action } · { $name }
activity-duration = { $action } · { $milliseconds }
activity-volume = { $action } · { $decibels } dB
activity-filter = { $action } · { $input } / { $filter }
activity-item = { $action } · { $owner } #{ $item }


# Operating workspace
workspace-action-acknowledged = Solicitud confirmada; estado actualizado desde OBS
workspace-replay-observed = OBS ha comunicado una repetición guardada: { $path }
control-stale = Último estado conocido. Actualiza las observaciones de OBS para permitir cambios.
control-no-matches = Ninguna fuente coincide con esta búsqueda. Vacía la búsqueda para mostrar todos los elementos.


# OBS recording volume and session activity
stats-recording-disk = Espacio libre en el volumen de grabación de OBS
stats-recording-disk-value = { $value } MiB
stats-activity-title = Actividad reciente y contexto de los gráficos
stats-activity-detail = Las 15 entradas más recientes de la sesión. Selecciona una entrada para marcar su momento en los gráficos de muestras. Las interrupciones de conexión, las muestras ausentes y los reinicios de contadores limitan la interpretación. La proximidad temporal no demuestra causalidad.
stats-activity-clear-marker = Borrar marcador del gráfico
stats-activity-marker-visible = Las líneas discontinuas marcan el evento seleccionado entre las muestras observadas. Los gráficos usan el espaciado de las muestras.
stats-activity-marker-unavailable = Sin marcador en el gráfico: este evento está fuera de las muestras conservadas, en una laguna de muestreo o afectado por un cambio de hora.
stats-activity-empty = Todavía no se han observado operaciones en esta sesión.
stats-activity-entry = { $time } · { $origin } · { $description }
scene-card-stage-hint = Prepara esta escena en Vista previa. Usa «Pasar» para cambiar Programa.
scene-card-preview-label = Vista previa
scene-card-tally = { $program } · { $preview }
hotkey-hint-stage-take = { $binding } · Prepara en Vista previa; usa «Pasar» para cambiar Programa.


header-obs-setup = Configuración de OBS
header-obs-unknown = Desconocido
header-obs-context = Perfil: { $profile } · Colección de escenas: { $collection }

status-bar-connection-detail = { $state } · OBS { $version }


doctor-structural-title = Estructura y roles de las escenas


output-results-title = Resultados de salida

output-results-detail = Las solicitudes y las observaciones de OBS se mantienen separadas. Un evento de guardado puede proceder de otro controlador. Las rutas pertenecen al equipo de OBS. Se conservan los 24 resultados más recientes de esta sesión.

output-results-copy-path = Copiar ruta del equipo de OBS

output-results-record-stop = Detener grabación

output-results-acknowledged = Confirmado

output-results-unconfirmed = Sin confirmar

output-results-host-path = Ruta del equipo de OBS: { $path }

record-elapsed-tooltip = Tiempo transcurrido desde que OBS notificó el inicio de la grabación, incluidas las pausas. No es la duración del archivo grabado.

window-open-navigation = Abrir navegación
sources-title = Fuentes
sources-back = Volver a las fuentes
sources-select-hint = Seleccione una fuente para ver sus ajustes.
sources-text-conflict = Este texto cambió en OBS. Cancele para cargar el texto actual antes de guardar.
inventory-role-column = Rol
inventory-scene-options = Opciones de { $scene }
settings-scene-previews = Miniaturas de escenas
settings-scene-previews-description = Mostrar miniaturas sombreadas en tarjetas de Live más grandes.
live-audio-expand = Expandir audio
live-audio-collapse = Contraer audio
studio-mode-label = Studio
scene-card-image-pending = Miniatura no disponible
scene-card-program-label = Programa
output-options = Más controles de salida
output-replay-label = Replay · { $state }
output-camera-label = Cámara virtual · { $state }

output-camera-name = Cám. virtual
output-replay-name = Replay

# Hardening: save completion and safe custom-theme dependencies.
app-persistence-drain-timeout = Hay guardados pendientes que aún no han terminado. «Reintentar» vuelve a esperar; «Cancelar» mantiene la aplicación abierta.
app-persistence-drain-worker-failed = Falló una operación en segundo plano. Es posible que los cambios no se hayan escrito en el disco. «Cancelar» mantiene la aplicación abierta para que puedas comprobar y volver a guardar. «Reintentar» espera a los guardados posteriores, pero no puede recuperar la operación fallida. «Cerrar de todos modos» acepta que sus cambios pueden perderse; los demás guardados pendientes se completarán igualmente.
app-persistence-close-anyway = Cerrar de todos modos (pueden perderse cambios)
theme-custom-css-dependencies-forbidden = El CSS personalizado debe ser autónomo: no se permiten @import, dependencias de imágenes con url() ni reglas mal formadas o con anidamiento excesivo. Incluye los estilos en línea y usa degradados o colores en lugar de imágenes externas.
theme-custom-css-color-loop = No se aplicó el CSS personalizado: sus colores con nombre forman un bucle ({ $colors }) que GTK mostraría como blanco o negro puro. Define los colores de la paleta de SceneDeck con valores literales u otros colores @scenedeck_*, no con nombres de libadwaita como @window_bg_color.

# Topology readiness: no structural verdict before a complete observation.
topology-missing-title = Topología de escenas no observada
topology-missing-description = Conéctate a OBS y actualiza las observaciones antes de confiar en las relaciones entre escenas o en las comprobaciones estructurales.
topology-loading-title = Leyendo la topología de escenas…
topology-loading-description = Esperando una observación completa de OBS. Las comprobaciones estructurales aún no están disponibles.
topology-failed-title = No se pudo leer la topología de escenas
topology-failed-description = Las comprobaciones estructurales no están disponibles. Actualiza para reintentarlo. OBS informó: { $error }
topology-empty-title = No se observaron escenas
topology-empty-description = OBS informó correctamente de que no hay escenas en esta colección. Crea una escena en OBS y luego actualiza.
doctor-refresh-topology-tooltip = Actualizar la topología de escenas desde OBS y volver a ejecutar las comprobaciones estructurales.
media-state-none = Sin medios
media-state-playing = Reproduciendo
media-state-opening = Abriendo
media-state-buffering = Almacenando en búfer
media-state-paused = En pausa
media-state-stopped = Detenido
media-state-ended = Finalizado
media-state-error = Error
media-state-unknown = Desconocido
workspace-warning-truncated = Inventario de fuentes truncado: presupuesto de inspección agotado
workspace-warning-container = { $path }: { $detail }
workspace-warning-visibility = Visibilidad de { $owner } / { $item } no disponible: { $detail }
workspace-warning-recursion = Exploración de escenas anidadas detenida en { $path }
workspace-warning-usage-partial = Búsqueda de usos parcial: limitada a { $scenes ->
    [one] { $scenes } escena
   *[other] { $scenes } escenas
    } y { $items ->
    [one] { $items } elemento inspeccionado
   *[other] { $items } elementos inspeccionados
}
workspace-warning-omitted = { $count ->
    [one] Se omitió 1 aviso más sobre fuentes
   *[other] Se omitieron { $count } avisos más sobre fuentes
}
controller-workspace-superseded = Un cambio o una actualización más reciente sustituyó este cambio de fuente antes de que llegara a OBS. Revisa la fuente y vuelve a intentarlo si hace falta.
controller-workspace-admission-full = Hay demasiados cambios de fuentes esperando a OBS. Espera un momento y vuelve a intentarlo.
controller-workspace-text-changed = El texto cambió en OBS. Actualiza antes de guardar
controller-workspace-action-cancelled = SceneDeck detuvo este cambio porque cambió la conexión o la colección de escenas. Actualiza, revisa el resultado y vuelve a intentarlo si hace falta.
controller-endpoint-changed = El endpoint de OBS cambió; vuelve a conectar y actualiza
controller-collection-changed = La colección de OBS cambió; actualiza antes de continuar
controller-collection-changed-during-read = La colección de escenas de OBS cambió durante la lectura. Actualiza para leer la nueva colección.
controller-audio-changed = El audio cambió en OBS durante la lectura. Vuelve a intentarlo para ver los valores actuales.
controller-outputs-still-active = La transmisión o la grabación seguía activa tras la solicitud de detención
controller-shutdown-unconfirmed = Desconectado, pero SceneDeck no pudo confirmar que la transmisión y la grabación se detuvieran ({ $detail }). No se reintentó nada; revisa OBS y detén allí cualquier salida que siga activa.
controller-stop-deadline = OBS no respondió a tiempo
controller-connection-deadline = OBS no respondió a tiempo. Comprueba que OBS está en marcha y que el host y el puerto de Preferencias son correctos, y vuelve a conectar.
controller-endpoint-invalid = El servidor o el puerto de OBS guardado no es válido; corrígelo en Preferencias
controller-publication-backlog = SceneDeck se quedó atrás con las notificaciones de OBS. Vuelve a conectar y actualiza; el historial de salidas puede estar incompleto.
controller-event-connection-ended = OBS dejó de enviar actualizaciones. Vuelve a conectar para ver el estado actual.

# Scene identity changes
registry-scene-rename-conflict = La escena «{ $old }» cambió de nombre a «{ $new }», pero ese nombre ya tiene metadatos locales. Se conservaron ambas entradas; revisa el Inventario.
registry-scene-rename-backlog = Llegaron demasiados cambios de escenas durante la importación. Cuando termine, revisa los roles de las escenas en Inventario.

# Collection-specific curation
workspace-curation-title = Espacio de trabajo del programa
workspace-curation-loading = Cargando la organización de esta colección…
workspace-curation-unavailable = Conéctate a OBS y espera a que se cargue la colección de escenas.
workspace-curation-failed = No se pudo cargar el espacio de trabajo del programa para esta colección. Actualiza para volver a intentarlo o vuelve a conectar con OBS. Detalles: { $error }
workspace-queue-full = demasiados cambios de espacio de trabajo pendientes
workspace-curation-retry = Reintentar
workspace-evicted = Se guardan como máximo { $limit } espacios de trabajo. Se eliminaron los usados hace más tiempo: { $collections }

# Saved OBS connections
settings-connections-description = Guarda una configuración por conexión OBS. Seleccionarla no vuelve a conectar; usa Conectar configuración guardada cuando estés listo.
settings-connections-picker = Conexión guardada
settings-connection-name = Nombre de la conexión
settings-connection-add = Añadir conexión
settings-connection-connect = Conectar configuración guardada
settings-connection-new-name = Nueva conexión { $number }
settings-connection-name-empty = Introduce un nombre para esta conexión.
settings-connection-host-empty = Introduce el host de OBS.
settings-connection-host-invalid = Introduce una dirección IP o un nombre de host formado por las letras a–z, dígitos, guiones (-), guiones bajos (_) y puntos.
settings-connection-port-invalid = Introduce un puerto entre 1 y 65535.
settings-connection-unencrypted-remote = Sin cifrar: OBS WebSocket envía cada orden como texto sin cifrar, y su inicio de sesión puede capturarse y descifrarse. Para un servidor remoto, usa un túnel SSH o una VPN.
settings-obs-connected-profile = Conectado a { $name } ({ $endpoint }), OBS { $version }

inventory-retained-identity = { $role } · Conservado tras un conflicto de nombre o identidad; no se aplica a ninguna escena.

inventory-scene-favorite = Favorita
inventory-curation-summary = { $favorite } · { $tags }
inventory-scene-tags = Etiquetas (separadas por comas)
inventory-apply-tags = Aplicar etiquetas

deck-search-placeholder = Buscar escenas y etiquetas
deck-favorites-only = Solo favoritas
deck-reset = Mostrar todas
deck-no-results = Ninguna escena coincide con esta vista. Borra los filtros para mostrar todas las escenas.
deck-reorder-hint = Borra los filtros para reordenar las escenas.

deck-menu = Vistas
deck-none = Aún no hay vistas guardadas.
deck-remove = Eliminar la vista «{ $name }»
deck-save-title = Guardar vista
deck-save-help = Elige un nombre único. La búsqueda actual y el filtro de favoritas se guardarán para este espacio de trabajo.
deck-cancel = Cancelar
deck-save = Guardar
deck-name = Nombre de la vista

## Command palette
palette-title = Paleta de comandos (Ctrl+K)
palette-search = Buscar escenas y acciones…
palette-open-page = Abrir { $page }
palette-stage-scene = Preparar { $name }
palette-switch-scene = Cambiar a { $name }
palette-open-source = Abrir fuente { $name }
palette-unmute = Activar sonido de { $name }
palette-restart = Reiniciar { $name }
palette-disable-filter = Desactivar { $filter } · { $name }
palette-enable-filter = Activar { $filter } · { $name }
palette-scope-changed = Las acciones de OBS no están disponibles en esta paleta. Vuelve a abrirla después de conectar o cambiar de espacio de trabajo.
palette-empty = No hay acciones coincidentes.
palette-hint = Usa ↑ / ↓ para seleccionar, Intro para ejecutar y Esc para cerrar. Las acciones guardadas de medios y filtros funcionan en todas las páginas.
palette-unavailable = No disponible: comprueba la conexión, actualiza el estado de OBS o revisa la fuente de la acción.

## Custom action shortcuts
binding-title = Atajos de acciones
binding-description = Los atajos pertenecen a este espacio y funcionan en todas las páginas salvo al escribir. Los atajos en conflicto quedan inactivos. Los importados empiezan desactivados.
binding-manage = Gestionar atajos de acciones
binding-invalid = Usa Ctrl, Alt o Super con un carácter, o una tecla de función F2–F24.
binding-reserved = Este atajo está reservado por la aplicación.
binding-slots-conflict = Este atajo entra en conflicto con los ajustes de posiciones de escenas.
binding-duplicate = Otra acción activada ya utiliza este atajo.
binding-empty = Todavía no hay atajos de acciones.
binding-enabled = Activado
binding-edit = Editar atajo
binding-remove = Eliminar atajo
binding-add = Añadir atajo
binding-record-help = Elige una acción y registra una combinación de teclas. Escape cancela la captura. Las entradas compartidas afectan a todas las escenas que las usan.
binding-action = Acción
binding-record = Registrar atajo
binding-recording = Pulsa una combinación de teclas…
binding-unavailable = Acción no disponible. Se está actualizando el estado de OBS; compruébalo y vuelve a pulsar el atajo.

action-inspect-input = Consultar medios y filtros de una fuente
action-inspect-none = Elige una fuente…
action-inspect-help = Las acciones disponibles aparecen abajo. Se mantiene tu selección en Fuentes.

quick-title = Acciones rápidas
quick-manage = Personalizar acciones rápidas
quick-add = Fijar acción
quick-edit = Cambiar acción
quick-remove = Quitar acción fijada
quick-up = Subir acción
quick-down = Bajar acción
quick-empty = Fija los controles frecuentes junto a tus escenas.
quick-description = Los controles fijados pertenecen a este espacio de trabajo. Las fuentes compartidas afectan a todas las escenas que las usan.
quick-disabled = Desactivada: revísala y actívala en Personalizar.
quick-observed = Estado observado: { $state }
quick-ready = Lista
quick-muted = Silenciado
quick-unmuted = Con sonido
quick-filter-enabled = Filtro activado
quick-filter-disabled = Filtro desactivado

quick-toggle-mute = Alternar silencio · { $name }
quick-toggle-filter = Alternar filtro · { $name } / { $filter }

# Readiness review
preflight-title = Comprobación previa
preflight-description = Comprueba la preparación antes de empezar. Habla por el micrófono seleccionado: la señal posterior al fader superior a −50 dBFS se recuerda durante 10 segundos mientras haya niveles recientes. Las lecturas ausentes o antiguas siguen siendo desconocidas.
preflight-close = Cerrar
preflight-passed = Correcto
preflight-failed = Requiere atención
preflight-unknown = Desconocido
preflight-skipped = Omitido
preflight-refresh = Actualizar observaciones de OBS
preflight-reset = Reiniciar lista
preflight-ready = Listo: todas las comprobaciones configuradas son correctas.
preflight-attention = Revisa las comprobaciones siguientes.
preflight-collection-result = Colección: { $status } — esperada «{ $expected }», observada «{ $actual }»
preflight-scene-result = Escena «{ $name }»: { $status }
preflight-no-scenes = Escenas necesarias: ninguna configurada.
preflight-mic-result = Micrófono «{ $name }»: presente { $presence }; sin silenciar { $unmuted }; señal reciente { $signal }
preflight-disk-result = Espacio de grabación (mínimo { $minimum } MiB): { $status }

preflight-configure = Configurar comprobación previa
preflight-expected = Colección de escenas esperada
preflight-targets-description = Cambiar la expectativa reinicia la selección de escenas y micrófono. Las opciones disponibles proceden de la colección observada; los elementos guardados ausentes siguen visibles. Para elegir otra colección, cámbiala en OBS y vuelve a abrir Configurar.
preflight-scenes = Escenas necesarias
preflight-check-mic = Comprobar presencia, silencio y señal del micrófono
preflight-no-scene-choices = No hay escenas disponibles para esta expectativa.
preflight-no-microphone = Ningún micrófono seleccionado
preflight-check-disk = Comprobar espacio de grabación
preflight-minimum-disk = Espacio libre mínimo (MiB)
preflight-manual-items = Lista manual (un elemento único por línea)
preflight-invalid-plan = Introduce una colección esperada, un umbral de espacio entero positivo y elementos únicos.
preflight-saving = Guardando…
preflight-save-failed = No se pudo guardar: { $error }. Los cambios permanecen aquí; intenta guardar de nuevo.
preflight-editor-retired = La conexión, colección o configuración guardada ha cambiado. Cierra este editor y vuelve a abrirlo.

preflight-continue = Continuar para iniciar { $output }…
preflight-continue-description = Puedes continuar con comprobaciones pendientes. Se mantienen tus ajustes habituales de confirmación. Nada se inicia automáticamente.
preflight-review-before-output = Revisar comprobaciones antes de iniciar emisión o grabación

preflight-free-space = Espacio libre de grabación observado: { $space } MiB

# Sustained live health
health-title = Alertas de estado en directo
health-network = Pérdida de fotogramas en la red
health-render = Sobrecarga de renderizado
health-encoder = Sobrecarga de codificación
health-disk = Poco espacio de grabación
health-network-help = OBS está perdiendo fotogramas de emisión. Comprueba la conexión de red o reduce el bitrate.
health-render-help = OBS omite fotogramas de renderizado. Reduce la complejidad de las escenas o los ajustes de vídeo.
health-encoder-help = OBS omite fotogramas de codificación. Reduce la carga del codificador o los ajustes de emisión y grabación.
health-disk-help = El volumen de grabación tiene menos de 1 GiB libre durante la grabación. Libera espacio o termina de grabar antes de que se agote.
health-active = Requiere atención
health-recovering = Recuperación: las lecturas recientes son normales
health-unobserved = Lecturas recientes no disponibles
health-caption = { $title } — { $phase }
health-more = { $summary } · { $count } más
health-policy = Las alertas de fotogramas requieren al menos un 1% de pérdidas en intervalos recientes durante 5 segundos. La falta de espacio también debe durar 5 segundos. Las advertencias de rendimiento desaparecen tras 10 segundos de lecturas normales; los datos ausentes o antiguos no indican recuperación.
health-open-stats = Abrir estadísticas
health-no-alerts = No hay alertas de estado actuales.

health-connection-lost = Conexión con OBS perdida
health-stream-stopped = Emisión detenida
health-record-stopped = Grabación detenida
health-connection-help = SceneDeck perdió la conexión con OBS. Comprueba OBS y la red y vuelve a conectar. El estado de las salidas no está confirmado hasta que vuelvan las observaciones.
health-stream-stopped-help = OBS informó que la emisión se detuvo sin una orden reciente de parada desde SceneDeck. Comprueba OBS y el destino antes de reiniciar.
health-record-stopped-help = OBS informó que la grabación se detuvo sin una orden reciente de parada desde SceneDeck. Comprueba el espacio y OBS. Esta alerta no confirma que se haya guardado un archivo.
health-acknowledge = Reconocer

health-event-policy = Las alertas de eventos pertenecen a la conexión actual. La recuperación observada o una nueva conexión las elimina. El reconocimiento solo elimina el aviso.

# Selected-input audio health
health-audio-silence = { $input }: silencio
health-audio-clipping = { $input }: saturación
health-audio-silence-help = Silenciado o a −50 dBFS o menos después del fader durante 15 segundos. Comprueba el micrófono, el silencio y el enrutamiento. Desactiva esta regla durante el silencio previsto.
health-audio-clipping-help = Al menos un canal ha permanecido a escala completa antes del fader durante un segundo. Comprueba la ganancia de entrada.
health-audio-disabled = Supervisión desactivada
health-audio-missing = La entrada seleccionada falta o es ambigua
health-audio-monitoring = Supervisando lecturas recientes
health-audio-muted = Supervisión — entrada silenciada
health-audio-settings = Supervisión de audio
health-audio-select = Conservar una regla para esta entrada
health-audio-check-silence = Avisar de silencio sostenido
health-audio-check-clipping = Avisar de saturación sostenida
health-audio-policy = Selecciona entradas para añadir reglas; desmarca para eliminarlas. Activa la supervisión explícitamente. Las reglas funcionan mientras hay conexión, incluso antes de iniciar las salidas. Silencio: 15 segundos a −50 dBFS o menos después del fader, o silenciado. Saturación: un segundo a escala completa antes del fader. La recuperación requiere diez segundos de lecturas normales. Las lecturas ausentes o antiguas no indican silencio, sino falta de datos. Actualiza para buscar entradas.
health-audio-invalid = Elige al menos un aviso por regla activada y conserva solo una regla por entrada.
health-audio-saved = Reglas guardadas.
health-audio-unsaved = Cambios sin guardar.
health-audio-retired = El espacio de trabajo o las reglas guardadas han cambiado. Cierra y vuelve a abrir este editor.

# Observed media timing
media-progress-label = Progreso del medio
media-position-observed = Posición observada: { $time }
media-duration-observed = Duración: { $time }
media-time-remaining = Restante: { $time }
media-time-unavailable = No disponible
media-duration-unavailable = No disponible o indefinida
media-progress-hint = Los tiempos reflejan la última observación de OBS. Usa el campo de posición inferior para desplazarte.

# Local timestamp bookmarks
bookmarks-title = Marcadores
bookmark-policy = Se guardan localmente. El tiempo de sesión incluye las pausas. El tiempo de OBS es una muestra reciente de la salida, no una posición del archivo ni un capítulo.
bookmark-name = Nombre del marcador
bookmark-add = Añadir marcador
bookmark-retry = Reintentar
bookmark-saving = Guardando…
bookmark-save-error = Marcadores no disponibles o sin guardar: { $error }
bookmark-scope-changed = Conecta con OBS o vuelve a abrir esta ventana tras cambiar la conexión o colección. Las notas existentes siguen disponibles.
bookmark-saved = { $count ->
    [one] { $count } marcador guardado localmente
   *[other] { $count } marcadores guardados localmente
}
bookmark-default = Marcador { $number }
bookmark-invalid-name = Introduce un nombre de 1–120 caracteres sin caracteres de control.
bookmark-full = Se ha alcanzado el límite de 2000 marcadores. Elimina notas para añadir más.
bookmark-rename = Renombrar
bookmark-remove = Eliminar
bookmark-record-unknown = Tiempo de grabación no disponible
bookmark-record-inactive = La grabación estaba inactiva
bookmark-record-time = Tiempo de salida de OBS: { $time } · { $state } · Antigüedad de la muestra: { $age } s
bookmark-description = { $created }
    Sesión { $session }: { $elapsed } desde la conexión
    { $connection } · { $endpoint }
    Colección: { $collection } · Escena observada: { $scene }
    { $recording }

# Session reports and explicit export
reports-title = Informes de sesión
reports-previous = Sesión anterior
reports-next = Sesión siguiente
reports-refresh = Actualizar instantánea
reports-export-json = Exportar JSON
reports-export-csv = Exportar CSV
reports-include-endpoint = Incluir la dirección de OBS y el nombre de la conexión en las exportaciones
reports-include-paths = Incluir las rutas de archivos de OBS en las exportaciones
reports-empty = Aún no hay sesiones registradas. Conecta con OBS para iniciar un informe.
reports-current = Sesión actual
reports-scene = Escena observada: { $scene }
reports-ended = Sesión de observación finalizada: { $reason }
reports-activity = { $origin } · { $description }
reports-output-acknowledged = { $status } · { $kind }
reports-health = { $title } · { $phase }
reports-event-heading = { $time } · { $collection }
reports-output = { $has_path ->
    [1] { $has_detail ->
        [1] { $status } · { $kind } · { $path } { $detail }
       *[other] { $status } · { $kind } · { $path }
    }
   *[other] { $has_detail ->
        [1] { $status } · { $kind } · { $detail }
       *[other] { $status } · { $kind }
    }
}
reports-alert-cleared = Alerta retirada; no implica recuperación
reports-exporting = Exportando…
reports-exported = Exportación guardada: { $path }
reports-export-error = Error al exportar: { $error }
reports-policy = Las últimas ocho sesiones de conexión permanecen en memoria. El historial guardado también está disponible aquí. Actualiza para incluir nuevas evidencias o cambios de marcadores. La exportación conserva la instantánea seleccionada. Las confirmaciones no prueban que se guardara un archivo; las rutas pertenecen al equipo de OBS.
reports-view-limit = Esta vista muestra los últimos 150 eventos y 50 marcadores. Las exportaciones incluyen todos los registros conservados. Las muestras ausentes y los reinicios de contadores limitan la interpretación; los contadores de fotogramas son acumulativos.
reports-summary = { $start } → { $end }
    { $connection } · { $endpoint }
    Eventos conservados: { $events } · Omitidos: { $omitted } · Lagunas de actividad: { $gaps }
    Muestras observadas: { $samples } · Conservadas: { $kept }
    CPU máxima medida: { $cpu } · FPS mínimos medidos: { $fps }
    Marcadores: { $bookmarks }

# Optional session history
history-title = Historial de sesiones
history-enable = Guardar el historial automáticamente
history-retain = Sesiones que conservar (1–32)
history-apply = Aplicar ajustes del historial
history-retry = Recargar y reintentar
history-clear = Borrar historial guardado
history-saving = Guardando o cargando historial…
history-error = Historial no disponible o sin guardar: { $error }
history-writer-failed = No se pudo escribir el historial de la sesión
history-status = { $mode } · Sesiones guardadas: { $count }
history-on = Historial automático activado
history-off = Historial automático desactivado
history-settings-changed = Los ajustes cambiaron en otra ventana. Vuelve a abrir esta ventana.
history-app-closed = SceneDeck cerrado
reports-interrupted = Ejecución anterior; hora de finalización desconocida
history-settings-description = El guardado automático está desactivado por defecto. Gestiona aquí la retención, la recarga y los errores de guardado.
history-policy = Al activar el historial se guarda el informe actual, incluidos los eventos anteriores conservados, y las sesiones futuras. Se guarda aproximadamente cada diez segundos y al cambiar de sesión. Desactivar detiene los próximos guardados y conserva los informes existentes. Aplicar un límite menor elimina las sesiones guardadas más antiguas. Los marcadores se guardan por separado.
history-clear-confirm = ¿Eliminar todo el historial guardado y pendiente? Los informes recientes en memoria y los marcadores seguirán disponibles. La conexión actual no volverá a guardarse; el historial automático se reanuda en la próxima conexión si está activado.

history-exit-requested = Se solicitó salir de SceneDeck
history-exit-resumed = Salida cancelada o aplazada; registro del informe reanudado

# Selected-input audio presets
preset-title = Preajustes de audio
preset-open = Abrir
preset-shared = Selecciona entradas para guardar su silencio y ganancia actuales. Los cambios en una entrada afectan a todas las escenas que la utilizan. Los preajustes pertenecen a esta conexión y colección de escenas.
preset-name = Nombre del preajuste
preset-new = Nuevo preajuste
preset-save = Guardar entradas seleccionadas
preset-replace = Reemplazar preajuste seleccionado
preset-rename = Renombrar preajuste seleccionado
preset-delete = Eliminar preajuste seleccionado
preset-preview = Vista previa de valores guardados
preset-missing = Ausente o no disponible
preset-invalid = Elige entre 1 y 64 entradas disponibles y un nombre único de hasta 80 caracteres. Se pueden guardar hasta 64 preajustes.
preset-current = Actual: { $value }
preset-saved = Guardado: { $value }
preset-none = Selecciona un preajuste guardado para revisar sus valores.
preset-refresh-needed = Actualiza los datos de audio antes de capturar un preajuste o revisar los cambios.
preset-retired = El espacio de trabajo o los preajustes guardados han cambiado. Cierra este editor y vuelve a abrirlo.
preset-pending = En espera
preset-running = Comprobando y aplicando
preset-observed = Valores confirmados por OBS
preset-unchanged = Ya coincide
preset-changed = Los valores cambiaron; revisa de nuevo
preset-failed = Solicitud fallida
preset-unconfirmed = Resultado sin confirmar por completo
preset-cancelled = Cambios restantes cancelados
preset-acknowledgements = Confirmaciones de OBS: ganancia { $gain }, silencio { $mute }
preset-outcome = { $phase } · { $acknowledgements }
preset-outcome-with-detail = { $phase } · { $acknowledgements } · { $detail }
preset-activity = { $preset } · { $input }: { $outcome }
preset-unavailable = No se puede aplicar: conexión no disponible, otro preajuste en curso o revisión caducada.
preset-review = Revisar cambios
preset-apply = Aplicar a entradas disponibles
preset-cancel = Detener cambios restantes
preset-apply-policy = Revisa antes de aplicar. Se omiten las entradas ausentes; las demás pueden completarse de forma independiente. Una confirmación de solicitud no confirma los valores leídos. La ganancia se comprueba antes de activar el sonido. Detener impide cambios posteriores, pero no deshace los completados. Actualiza y revisa si cambian los valores.
preset-unsupported = Esta conexión de OBS no anuncia todas las solicitudes necesarias para aplicar preajustes de audio.
preset-reviewed = La instantánea de revisión se conserva durante un máximo de 30 segundos.

# Desktop portal shortcuts
global-title = Atajos del escritorio
global-description = Registra hasta 64 acciones habilitadas para este espacio de trabajo conectado. El escritorio elige las teclas y puede pedir permiso. Las teclas confirmadas sustituyen a las de la aplicación hasta detenerlas. El registro termina al desconectarse, cambiar el espacio o los atajos, o cerrar la ventana principal; vuelve a activarlo cuando estés listo.
global-enable = Activar atajos del escritorio
global-stop = Detener atajos del escritorio
global-off = Los atajos del escritorio están desactivados.
global-pending = Esperando al escritorio…
global-active = Los atajos del escritorio están activos. Teclas asignadas:
global-none = El escritorio no asignó ningún atajo.
global-unavailable = No se pudieron activar los atajos del escritorio. Comprueba que el escritorio ofrece el portal GlobalShortcuts e inténtalo de nuevo.
portal-bus-address = No se pudo obtener la dirección del bus de sesión
portal-connect-failed = Falló la conexión con el portal de escritorio
portal-request-failed = Falló la solicitud al portal de escritorio
portal-unavailable = El portal GlobalShortcuts no está disponible
portal-no-owner = El portal no tiene propietario
portal-no-unique-name = El bus no tiene un nombre único
portal-invalid-request-handle = Identificador de solicitud no válido
portal-unexpected-request-path = Ruta de solicitud del portal inesperada
portal-request-timed-out = La solicitud al portal agotó el tiempo de espera
portal-request-closed = La solicitud al portal se cerró
portal-invalid-response = Respuesta del portal no válida
portal-request-cancelled = La solicitud al portal se canceló
portal-request-refused = La solicitud al portal se rechazó
portal-unexpected-session-path = Ruta de sesión del portal inesperada
portal-invalid-bound-shortcuts = Atajos vinculados no válidos
portal-invalid-path = Ruta de objeto del portal no válida
portal-connection-timed-out = La conexión con el portal agotó el tiempo de espera

help-controls-subtitle =
    Atajos, acciones rápidas y preajustes de audio

help-controls-body =
    Ctrl+K busca escenas y acciones compatibles. Ajustes → Atajos de acciones asigna teclas estables; las acciones rápidas de Live fijan controles individuales. Las entradas compartidas afectan a todas las escenas que las usan.
    Los atajos del escritorio se activan expresamente en el gestor y requieren un portal compatible. El escritorio elige las teclas; el registro termina al cambiar conexión, espacio o atajos, o al cerrar la ventana principal.
    Mixer → Preajustes de audio captura ganancia y silencio de entradas seleccionadas. Revisa cambios y entradas ausentes antes de aplicar. Los resultados separan confirmaciones de valores observados; puede haber éxito parcial. Detener cancela cambios no enviados y reconectar nunca los repite.

help-readiness-subtitle =
    Preparación y avisos persistentes en directo

help-readiness-body =
    La comprobación previa revisa colección esperada, escenas necesarias, silencio/señal del micrófono elegido, espacio de grabación y una lista manual. Nunca inicia una salida. Los datos desconocidos o antiguos no cuentan como aprobados.
    Los avisos permanecen visibles entre páginas. Detectan pérdidas recientes sostenidas de fotogramas, sobrecarga de renderizado/codificación, poco espacio, desconexión y paradas inesperadas. Las reglas de silencio/saturación requieren entradas elegidas explícitamente; los medidores no prueban qué oye el público.

help-session-subtitle =
    Marcadores, medios e informes de sesión

help-session-body =
    Fuentes muestra progreso y tiempo restante cuando OBS proporciona duración, además de búsqueda compatible. Los controles de salida incluyen pausa y reanudación de grabación.
    Los marcadores guardan tiempo local de sesión y una muestra reciente del tiempo de grabación de OBS. Por pausas y reconexiones, no son posiciones exactas del archivo ni capítulos.
    Los informes conservan eventos, incidencias y pruebas de salida limitados, con exportación CSV/JSON. El historial automático está desactivado por defecto; actívalo y elige retención en Historial de sesiones. Solicitudes y confirmaciones siguen separadas de resultados observados. Las rutas de grabación pertenecen al equipo OBS.
