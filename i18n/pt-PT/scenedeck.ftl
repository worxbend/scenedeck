## Cadeias de texto da interface do SceneDeck (Português Europeu).
##
## Agrupadas pelo módulo em que cada mensagem é utilizada. Os identificadores
## das mensagens têm o prefixo do nome do módulo para se manterem inequívocos
## neste ficheiro único partilhado.

## Interno — utilizado apenas pelo teste de regressão do carregador de i18n,
## não é apresentado na interface. Cada idioma tem de definir esta mensagem
## para que o teste de verificação confirme que o pacote do idioma foi
## carregado (e não apenas o valor de recurso `en`).
i18n-loader-smoke-test = Idioma carregado.

## presentation/error.rs — representações destinadas ao utilizador de AppError.
## `detail` é texto original vindo do OBS ou do sistema operativo e nunca é
## traduzido.
error-connection = Falha na ligação ao OBS: { $detail }
error-auth = Falha na autenticação no OBS: { $detail }
error-request = Falha no pedido ao OBS: { $detail }
error-storage = Erro de armazenamento: { $detail }
error-credential = Erro no cofre de credenciais: { $detail }
obs-error-thumbnail-cancelled = Miniatura cancelada
obs-error-source-budget = Orçamento de inspeção de fontes esgotado
obs-error-container-budget = Orçamento de inspeção de contentores esgotado
obs-error-input-budget = O inventário de entradas excede o orçamento de inspeção
obs-error-audio-budget = O inventário de áudio excede o orçamento de inspeção
obs-error-text-builtin = Só as fontes de texto integradas podem ser editadas
obs-error-text-file = As fontes de texto baseadas em ficheiro não podem ser editadas
obs-error-seek-duration = Duração do conteúdo indisponível; procura desativada
obs-error-seek-outside = A posição do conteúdo está fora da duração atual
obs-error-mute = Silêncio de { $subject } indisponível: { $detail }
obs-error-volume = Volume de { $subject } indisponível: { $detail }
obs-error-invalid-volume = { $subject } devolveu um volume de áudio inválido
obs-error-visibility = Visibilidade de { $subject } indisponível: { $detail }
obs-error-named = { $subject }: { $detail }
obs-error-text-defaults = Predefinições de texto indisponíveis; edição desativada: { $detail }
obs-error-input-settings = Definições da entrada: { $detail }
obs-error-filters = Filtros: { $detail }
obs-error-media = Multimédia: { $detail }
obs-error-audio-mute = Silêncio de áudio indisponível: { $detail }
obs-error-audio-volume = Volume de áudio indisponível: { $detail }
obs-error-advanced-audio = Áudio avançado: { $detail }
obs-error-invalid-scene-item = Visibilidade de { $owner } / { $item } indisponível: o OBS comunicou um id de elemento de cena inválido { $id }
obs-error-stale = pedido ignorado porque já não corresponde ao estado atual do OBS; não foi enviado
obs-error-gate-timeout = O OBS não respondeu antes do prazo do pedido; o resultado é desconhecido e o pedido não foi repetido
obs-error-connection-retired = esta ligação ao OBS foi retirada; o pedido foi abandonado e não foi repetido
obs-error-retired-cancelled = Pedido ao OBS cancelado; os resultados pendentes e a releitura são desconhecidos; os comandos não foram repetidos
obs-error-retired-deadline = Prazo do pedido ao OBS excedido; os resultados pendentes e a releitura são desconhecidos; os comandos não foram repetidos
error-notification-title = Erro do SceneDeck: { $message }
# ui/presenters/save_error.rs: shown in place of the detail when another process holds the store lock.
storage-busy = outra instância do SceneDeck em execução está a guardar o mesmo ficheiro; nada foi escrito, tente novamente
events-resync-warning = Foram perdidas notificações do OBS. O SceneDeck está a ressincronizar; o histórico de saídas pode estar incompleto.

## domain/audio.rs — AudioSourceScope::label()
audio-scope-global = Global
audio-scope-active = Cena
audio-scope-nested = Aninhado
audio-scope-group = Grupo

## domain/graph.rs — EdgeStatus summary label/tooltip
edge-status-ok-label = OK
edge-status-warning-label = Aviso
edge-status-forbidden-label = Proibido
edge-status-ok-tooltip = Ligações que cumprem a política do grafo
edge-status-warning-tooltip = Ligações fora de uma lista de permissões
edge-status-forbidden-tooltip = Ligações proibidas pela política do grafo

## domain/output.rs — OutputRunState::label(), OutputStatus::summary()
output-state-inactive = Inativo
output-state-starting = A iniciar
output-state-active = Ativo
output-state-stopping = A parar
output-state-reconnecting = A religar
output-state-paused = Em pausa
output-state-unknown = Desconhecido

## domain/role.rs — SceneRole::label()/description()
role-primary = Principal
role-secondary = Secundária
role-module = Módulo
role-raw = Bruta
role-debug = Depuração
role-archive = Arquivo
role-unassigned = Sem atribuição
role-primary-desc = Cena comutável em direto
role-secondary-desc = Cena válida, oculta do Direto por predefinição
role-module-desc = Cena aninhada reutilizável, não comutável diretamente
role-raw-desc = Cena invólucro de hardware ou de fonte
role-debug-desc = Cena de teste temporária
role-archive-desc = Guardada para mais tarde, oculta do Direto

## domain/mixer.rs — MixerMode / MixerGrouping labels
mixer-mode-active = Ativo
mixer-mode-selected = Selecionado
mixer-mode-pinned = Fixado
mixer-mode-active-desc = Seguir a cena de emissão do OBS.
mixer-mode-selected-desc = Inspecionar a cena selecionada sem seguir o OBS.
mixer-mode-pinned-desc = Manter a cena selecionada estável durante a operação.
mixer-grouping-scope = Âmbito
mixer-grouping-scene-path = Caminho da cena
mixer-grouping-none = Nenhum

## domain/diagnostic.rs — DiagnosticSeverity label/count
diag-label-info = Informação
diag-label-warning = Avisos
diag-label-error = Erros
diag-count-info = { $count ->
    [one] { $count } item de informação
   *[other] { $count } itens de informação
}
diag-count-warning = { $count ->
    [one] { $count } aviso
   *[other] { $count } avisos
}
diag-count-error = { $count ->
    [one] { $count } erro
   *[other] { $count } erros
}

## ui/pages/inventory.rs
inventory-no-role-assigned = Sem função atribuída

## ui/presenters/diagnostics.rs — diagnostic message/suggestion templates
doctor-no-role = Esta cena ainda não tem função.
doctor-no-role-suggestion = Abra o Inventário e atribua uma função.
doctor-stale-entry = O SceneDeck tem definições guardadas para uma cena que já não está no OBS.
doctor-stale-entry-suggestion = Remova-as no Inventário, em «Cenas que já não estão no OBS».
doctor-protected-switchable = A cena protegida está na função comutável '{ $role }'.
doctor-protected-switchable-suggestion = As cenas protegidas são normalmente blocos de construção; considere Módulo ou Bruta.
doctor-cycle = Referência circular de cenas envolvendo '{ $parent }' e '{ $child }'.
doctor-cycle-suggestion = Remova o ciclo de cenas aninhadas; o OBS não consegue processar ciclos.
doctor-edge-primary-debug = A cena Principal depende de uma cena de Depuração. (→ '{ $child }')
doctor-edge-primary-debug-suggestion = Remova a cena de Depuração do caminho em direto antes de entrar em direto.
doctor-edge-primary-raw = A cena Principal envolve diretamente uma fonte Bruta. (→ '{ $child }')
doctor-edge-primary-raw-suggestion = Envolva a fonte Bruta numa cena Módulo para reutilização e clareza.
doctor-edge-module-primary = O Módulo depende de uma cena Principal, invertendo a hierarquia. (→ '{ $child }')
doctor-edge-module-primary-suggestion = Os módulos devem ser blocos de construção, não consumidores de cenas Principais.
doctor-edge-raw-nests = A cena Bruta aninha outra cena. (→ '{ $child }')
doctor-edge-raw-nests-suggestion = As cenas Brutas devem ser invólucros de fonte finais, sem cenas aninhadas.
doctor-edge-forbidden = A dependência de cena é proibida pela política do grafo. (→ '{ $child }')
doctor-edge-outside-policy = A dependência de cena está fora da política do grafo configurada. (→ '{ $child }')
doctor-edge-adjust-suggestion = Altere a forma como estas cenas estão aninhadas, ou altere as regras do grafo no ficheiro de configuração de cenas e volte a importá-lo.

## controller/app_controller.rs
controller-not-connected = Sem ligação ao OBS
controller-output-journal-full = Demasiados comandos do OBS ainda aguardam resposta; este comando não foi enviado
controller-command-capacity-full = Demasiados comandos do OBS ainda estão em curso; este comando não foi enviado

## controller/state.rs — Page titles and ObsStatus labels
page-live = Direto
page-stats = Estatísticas
page-mixer = Mesa de Mistura
page-graph = Grafo
page-inventory = Inventário
page-doctor = Diagnóstico
page-settings = Definições
obs-status-disconnected = Desligado
obs-status-connecting = A ligar…
obs-status-connected = Ligado
obs-status-error = Erro

## presentation/config_notice.rs — config startup notices
config-first-launch = Ainda não existem definições guardadas. Foram carregadas as predefinições.
config-read-failed = Não foi possível ler as definições: { $detail }
config-parse-failed = Não foi possível processar as definições: { $detail }

## graph.rs

graph-page-title = Dependências de cenas
graph-reset-tooltip = Repor disposição do grafo
graph-edge-summary-count = { $label } { $count }

## mixer.rs

## Page chrome / empty state
mixer-empty-title = Sem dados da mesa de mistura
mixer-empty-description = Ligue-se ao OBS para carregar cenas e fontes de áudio.
mixer-scenes-loading-title = A carregar cenas
mixer-scenes-loading-description = A aguardar que o OBS indique as cenas desta coleção.
mixer-no-scenes-title = Sem cenas
mixer-no-scenes-description = Esta coleção do OBS não tem cenas. Crie uma cena no OBS para misturar o seu áudio.
mixer-page-title = Mesa de Mistura
mixer-controls-title = Controlos da mesa de mistura
mixer-summary-title = Fonte atual da mesa de mistura

## Control rows (ComboRow / EntryRow titles+subtitles)
mixer-mode-row-title = Modo
mixer-mode-row-subtitle = Ativo segue o OBS; Selecionado e Fixado mantêm a cena escolhida estável.
mixer-scene-row-title = Cena
mixer-scene-row-subtitle = Utilizado pelos modos Selecionado e Fixado.
mixer-scene-row-unset = Cena ativa do OBS
mixer-grouping-row-title = Agrupar por
mixer-grouping-row-subtitle = Controla a forma como as fontes de áudio são organizadas abaixo.
mixer-search-row-title = Pesquisar

## Scene-loading / no-scene placeholders
mixer-no-scene-title = Nenhuma cena selecionada
mixer-no-scene-description = Escolha uma cena para carregar o respetivo áudio da mesa de mistura.
mixer-loading-title = A carregar áudio da mesa de mistura
mixer-loading-description = A carregar fontes de áudio para { $scene }.

## Audio-source empty states
mixer-current-scene-fallback = A cena atual
mixer-no-audio-sources-title = Sem fontes de áudio
mixer-no-audio-sources-description = { $scene } não tem fontes de áudio configuradas no OBS correspondentes.
mixer-no-matching-title = Sem fontes de áudio correspondentes
mixer-no-matching-description = Ajuste o filtro de pesquisa para mostrar as fontes de áudio disponíveis.

## Group titles
mixer-group-all-sources = Todas as fontes
mixer-group-global-fallback = Global

## Error placeholder + retry
mixer-error-title = Áudio da mesa de mistura indisponível
mixer-error-description = Não foi possível carregar as fontes de áudio para { $scene }: { $message }
mixer-retry-button-label = Repetir
mixer-retry-button-tooltip = Repetir o carregamento do áudio da mesa de mistura

## Current-source summary row (source_summary / scene_target_summary)
mixer-summary-following-active = A seguir a cena ativa do OBS: { $scene }
mixer-summary-no-scene-selected = Nenhuma cena selecionada
mixer-summary-selected-scene = Cena selecionada: { $scene }
mixer-summary-pinned-scene = Cena fixada: { $scene }
mixer-summary-selected-fallback = Cena selecionada não definida; a utilizar a cena ativa do OBS: { $scene }
mixer-summary-pinned-selected-fallback = Cena fixada não definida; a utilizar a cena selecionada: { $scene }
mixer-summary-pinned-active-fallback = Cenas fixada e selecionada não definidas; a utilizar a cena ativa do OBS: { $scene }

## doctor.rs — page chrome, summary row, and all-clear text for the Doctor
## page. Diagnostic finding messages themselves (`doctor-no-role`,
## `doctor-cycle*`, `doctor-edge-*`, etc.) already exist in
## src/ui/presenters/diagnostics.rs and are NOT redefined here.
doctor-page-title = Diagnóstico
doctor-summary-row-title = Diagnósticos
doctor-all-clear-title = Nenhum problema encontrado
doctor-all-clear-detail = A sua configuração de cenas passa em todas as verificações.

## inventory.rs — page chrome, group titles, YAML import/export UI, and
## status messages. Role names/descriptions themselves are NOT redefined
## here — they already exist in src/domain/role.rs (`role-*`,
## `role-*-desc`, `role-unassigned`) and are reused directly via
## SceneRole::label()/description()/unassigned_label(). The already-present
## `inventory-no-role-assigned` message is also left untouched.
inventory-empty-state-title = Sem cenas
inventory-empty-state-description = Ligue-se ao OBS para carregar a lista de cenas.
inventory-scenes-group-title = Cenas do OBS
inventory-scenes-group-description = Atribua funções para controlar quais as cenas apresentadas na página Direto.
inventory-stale-group-title = Cenas que já não estão no OBS
inventory-stale-group-description = O SceneDeck tem definições guardadas para estas cenas, mas o OBS já não as tem, ou uma cena renomeada já usa o nome delas. As definições não são aplicadas. Remova as que já não precisa.
inventory-remove-stale-tooltip = Remover definições guardadas
inventory-yaml-row-title = Ficheiro de configuração de cenas (YAML)
inventory-yaml-row-subtitle = Exporte ou importe funções de cenas, etiquetas, sinalizadores de proteção e regras do grafo.
inventory-yaml-filter-name = Ficheiros YAML
inventory-accent-clear-tooltip = Limpar a cor de destaque da cena
inventory-drag-tooltip = Arraste para reordenar a cena
inventory-accent-dialog-title = Cor de destaque da cena
inventory-accent-choose-tooltip = Escolha a cor de destaque da cena

# Shared between the row's Export button, the export FileChooserNative's
# accept label, and (for Cancel) both the export and import dialogs.
inventory-export-button-label = Exportar
inventory-export-tooltip = Exportar a configuração de cenas para um ficheiro YAML
inventory-import-button-label = Importar
inventory-import-tooltip = Importar a configuração de cenas de um ficheiro YAML
inventory-dialog-cancel-label = Cancelar

inventory-export-dialog-title = Exportar configuração de cenas
inventory-export-success = Configuração de cenas exportada para { $path }.
inventory-export-error = Falha na exportação. Verifique se pode escrever na pasta escolhida e tente novamente. Detalhes: { $error }
inventory-export-no-file = Falha na exportação: nenhum ficheiro foi selecionado.

inventory-import-dialog-title = Importar configuração de cenas
inventory-import-error = Falha na importação. Verifique se o ficheiro é uma exportação da configuração de cenas do SceneDeck e tente novamente. Detalhes: { $error }
inventory-import-no-file = Falha na importação: nenhum ficheiro foi selecionado.

## window.rs

window-stream-live-tooltip = Emissão em direto
window-about-tooltip = Acerca do SceneDeck
window-refresh-tooltip = Atualizar página atual

window-status-connecting = A ligar ao OBS…
window-connect-btn-connecting = A ligar…
window-status-connected = Ligado — OBS { $version }
window-connect-btn-disconnect = Desligar
window-status-disconnected = Desligado
window-connect-btn-connect = Ligar ao OBS
window-live-disconnected-hint = Ligue-se ao OBS para utilizar os controlos de Direto
window-current-scene = Cena atual: { $scene }
window-status-error = Erro: { $error }
window-connect-btn-retry = Repetir
window-obs-connection-failed = Falha na ligação ao OBS
window-toast-obs-error = Erro do OBS: { $error }

window-output-kind-stream = Emissão
window-output-kind-record = Gravação

window-sidebar-start-stream = Iniciar emissão
window-sidebar-stop-stream = Parar emissão
window-sidebar-start-recording = Iniciar gravação
window-sidebar-stop-recording = Parar gravação

window-selector-profile-label = Perfil
window-selector-profile-tooltip = Mudar de perfil do OBS
window-selector-collection-label = Coleção
window-selector-collection-tooltip = Mudar de coleção de cenas do OBS

## live.rs

live-start-stream-label = Iniciar emissão
live-stop-stream-label = Parar emissão
live-audio-section-label = Áudio
live-disconnected-title = Ligue-se ao OBS para utilizar os controlos de Direto
live-disconnected-detail = Utilize o controlo de ligação na parte inferior da barra lateral.
live-button-working = A processar…
live-output-label = { $kind }: { $state }
live-output-label-with-elapsed = { $kind }: { $state } · { $elapsed }
live-scenes-no-primary-hint = Não foram encontradas cenas com função Principal. Atribua funções no Inventário.
live-audio-empty-hint = Nenhuma entrada de áudio configurada.
live-cancel-button-label = Cancelar
live-start-stream-confirm-heading = Iniciar emissão?
live-start-stream-confirm-body = O OBS irá começar a enviar a emissão em direto.
live-stop-stream-confirm-heading = Parar emissão?
live-stop-stream-confirm-body = O OBS irá parar de enviar a emissão em direto.
live-start-recording-confirm-heading = Iniciar gravação?
live-start-recording-confirm-body = O OBS irá iniciar uma nova gravação.
live-start-recording-confirm-label = Iniciar gravação
live-stop-recording-confirm-heading = Parar gravação?
live-stop-recording-confirm-body = O OBS irá parar a gravação atual.
live-stop-recording-confirm-label = Parar gravação

## audio_card.rs
audio-card-mute-tooltip = Silenciar entrada
audio-card-source-path-tooltip = { $scope }: { $path }
audio-card-fader-tooltip = Regulador de volume
audio-card-lock-tooltip = Bloquear regulador de volume
audio-card-fine-plus-tooltip = +1 dB
audio-card-fine-reset-tooltip = Repor a 0,0 dB
audio-card-fine-minus-tooltip = -1 dB
audio-card-meter-tooltip-title = Medidor de volume: { $channels }
audio-card-meter-tooltip-zones = Verde abaixo de -20 dB · Amarelo até -9 dB · Vermelho acima, perto do corte
audio-card-meter-tooltip-indicators = Barra: nível de pico com queda · Linha: pico mais alto em 20 s · Ponto: intensidade sonora · Base: nível que chega do dispositivo
audio-card-meter-tooltip-waiting = Medidor de volume: à espera dos níveis do OBS

## icon.rs
icon-none = Sem ícone
icon-camera = Câmara
icon-desktop = Ambiente de trabalho
icon-game = Jogo
icon-film = Filme
icon-images = Imagens
icon-television = Televisão
icon-browser = Navegador
icon-terminal = Terminal
icon-code = Código
icon-chat = Conversa
icon-guests = Convidados
icon-star = Estrela
icon-alert = Aviso
icon-break = Pausa
icon-countdown = Contagem decrescente
icon-start = Início
icon-pause = Pausar
icon-stop = Paragem
icon-settings = Definições
icon-layers = Camadas
icon-microphone = Microfone
icon-headset = Auscultadores com microfone
icon-headphones = Auscultadores
icon-speaker = Altifalante
icon-volume = Volume
icon-music = Música
icon-instrument = Instrumento
icon-radio = Rádio
icon-call = Chamada
icon-waveform = Forma de onda
inventory-scene-icon-tooltip = Escolher um ícone para esta cena
mixer-input-icon-tooltip = Escolher um ícone para esta fonte de áudio

## meter.rs
audio-meter-channel-mono = Mono
audio-meter-channel-left = Esquerdo
audio-meter-channel-right = Direito
audio-meter-channel-front-left = Frontal esquerdo
audio-meter-channel-front-right = Frontal direito
audio-meter-channel-front-center = Frontal central
audio-meter-channel-lfe = LFE
audio-meter-channel-rear-left = Traseiro esquerdo
audio-meter-channel-rear-right = Traseiro direito
audio-meter-channel-side-left = Lateral esquerdo
audio-meter-channel-side-right = Lateral direito
audio-meter-channel-numbered = Canal { $index }

## hotkey.rs
hotkey-modifier-ctrl = Ctrl+
hotkey-modifier-alt = Alt+
hotkey-modifier-shift = Shift+
hotkey-modifier-super = Super+
hotkey-modifier-ctrl-alt = Ctrl+Alt+
hotkey-modifier-ctrl-shift = Ctrl+Shift+
hotkey-style-plain = Apenas o dígito
hotkey-style-ctrl = Ctrl + dígito
hotkey-style-alt = Alt + dígito
hotkey-style-shift = Shift + dígito
hotkey-style-super = Super + dígito
hotkey-style-ctrl-alt = Ctrl+Alt + dígito
hotkey-style-ctrl-shift = Ctrl+Shift + dígito
hotkey-style-leader = Tecla líder e depois dígito
hotkey-leader-space = Espaço
hotkey-leader-comma = Vírgula
hotkey-leader-semicolon = Ponto e vírgula
hotkey-leader-backslash = Barra invertida
hotkey-leader-grave = Acento grave
hotkey-shortcut-leader = { $leader } e depois { $digit }
hotkey-hint-plain = Prima 1 … 0
hotkey-hint-modifier = Prima { $modifier }1 … 0
hotkey-hint-leader = Prima { $leader } e depois 1 … 0
hotkey-hint-leader-armed = Líder ativo — prima 1 … 0
hotkey-hint-empty-slot = Sem cena na posição { $slot }

## scene_card.rs
scene-card-tooltip = { $status } ({ $role })
scene-card-tooltip-with-hotkey = { $status } ({ $role }) · { $hotkey }
scene-card-role-suffix = Cena { $role }
scene-card-tooltip-ready = Mudar para esta cena

## status_bar.rs
status-bar-stream-inactive = Emissão: Inativa
status-bar-record-inactive = Gravação: Inativa
status-bar-fps-placeholder = FPS —
status-bar-cpu-placeholder = CPU —
status-bar-bitrate-placeholder = Débito —
status-bar-fps = FPS { $value }
status-bar-cpu = CPU { $value }%
status-bar-bitrate = Débito { $value } kbps
status-bar-dropped = { $count ->
    [one] { $count } perdida
   *[other] { $count } perdidas
}
status-bar-dropped-placeholder = Perdidas —

## settings.rs

settings-page-title = Definições
settings-appearance-title = Aparência
settings-appearance-description = As aplicações GNOME devem seguir o estilo do sistema por predefinição.
settings-theme-mode-system = Sistema
settings-theme-mode-light = Claro
settings-theme-mode-dark = Escuro
settings-color-scheme-title = Esquema de cores
settings-color-scheme-subtitle = Seguir a preferência do sistema ou forçar claro / escuro
settings-motion-title = Movimento
settings-motion-subtitle = Quanto a interface anima. Os indicadores em direto continuam legíveis em todos os níveis.
settings-motion-full = Completo
settings-motion-reduced = Reduzido
settings-motion-off = Desligado
settings-theme-title = Tema
settings-theme-status-title = Estado do tema
settings-theme-status-initial = Tema carregado.
settings-failed-to-save = Falha ao guardar: { $err }
settings-custom-css-title = CSS personalizado
settings-custom-css-subtitle = Carregar ficheiros CSS separados para os modos claro e escuro
settings-custom-light-css-title = Caminho do CSS claro personalizado
settings-custom-dark-css-title = Caminho do CSS escuro personalizado
settings-reload-css-title = Recarregar CSS personalizado
settings-reload-css-subtitle = Reaplicar o tema selecionado e o ficheiro CSS personalizado claro/escuro correspondente.
settings-reload-button = Recarregar
settings-language-title = Idioma
settings-language-description = As alterações têm efeito após reiniciar o SceneDeck.
settings-display-language-title = Idioma de apresentação
settings-display-language-subtitle = Escolha um idioma, ou siga a definição regional do sistema.
language-system-default = Predefinição do sistema
settings-language-status-title = Estado do idioma
settings-language-status-initial = Reinicie para aplicar uma alteração de idioma.
settings-language-saved = Idioma guardado. Reinicie o SceneDeck para o aplicar.
settings-obs-connection-title = Ligação ao OBS
settings-host-title = Anfitrião
settings-port-title = Porta
settings-password-title = Palavra-passe (opcional)
settings-obs-status-title = Estado do OBS
settings-saved = Definições guardadas.
settings-password-saved = Palavra-passe guardada no chaveiro.
settings-password-local = Não há um serviço de segredos em execução. As palavras-passe guardadas ficam num ficheiro local privado, sem encriptação.
settings-keyring-error = Erro no chaveiro: { $err }
settings-output-safety-title = Segurança de saída
settings-output-safety-description = Confirmações opcionais para ações críticas de emissão e gravação.
settings-confirm-start-stream-title = Confirmar início de emissão
settings-confirm-start-stream-subtitle = Perguntar antes de iniciar a emissão em direto.
settings-confirm-stop-stream-title = Confirmar paragem de emissão
settings-confirm-stop-stream-subtitle = Perguntar antes de parar a emissão em direto.
settings-confirm-start-recording-title = Confirmar início de gravação
settings-confirm-start-recording-subtitle = Perguntar antes de iniciar uma gravação.
settings-confirm-stop-recording-title = Confirmar paragem de gravação
settings-confirm-stop-recording-subtitle = Perguntar antes de parar uma gravação.
settings-hotkeys-title = Atalhos de cena
settings-hotkeys-description = Mude as cenas do Direto pelo teclado. As posições seguem a ordem de cenas definida no Inventário.
settings-hotkeys-enabled-title = Ativar atalhos de cena
settings-hotkeys-enabled-subtitle = As teclas numéricas mudam os cartões de cena da página Direto, pela ordem dos cartões.
settings-hotkeys-style-title = Combinação de teclas
settings-hotkeys-style-subtitle = Que teclas mudam de cena. Os dígitos isolados ficam inativos enquanto um campo de texto tem o foco.
settings-hotkeys-leader-title = Tecla líder
settings-hotkeys-leader-subtitle = Primeira tecla do atalho de duas etapas, ao estilo do vim.
settings-hotkeys-timeout-title = Tempo limite do líder
settings-hotkeys-timeout-subtitle = Quanto tempo o líder espera pelo dígito, em milissegundos.
settings-hotkeys-preview-title = Atribuições atuais
settings-hotkeys-preview-subtitle = { $count ->
    [one] { $first } muda a primeira cena do Direto.
   *[other] { $first } … { $last } mudam as primeiras { $count } cenas do Direto.
}
settings-hotkeys-preview-disabled = Os atalhos de cena estão desativados.
settings-obs-not-connected = Sem ligação ao OBS.
settings-obs-connecting = A ligar ao OBS…
settings-obs-connected = Ligado — OBS { $version }
settings-obs-error = Erro: { $err }
settings-theme-loaded = { $theme } carregado ({ $variant }).
settings-theme-loaded-with-warnings = Tema carregado com avisos.
theme-variant-light = Claro
theme-variant-dark = Escuro

## theme.rs

theme-adwaita-default-name = Adwaita Predefinido
theme-adwaita-default-desc = Estilo neutro que segue as predefinições do GNOME.
theme-scenedeck-dark-name = SceneDeck Escuro
theme-scenedeck-dark-desc = Um tema de consola escuro reservado para operação em direto.
theme-scenedeck-light-name = SceneDeck Claro
theme-scenedeck-light-desc = Um tema de consola claro e nítido com contraste contido.
theme-obs-name = OBS
theme-obs-desc = O aspeto predefinido do OBS Studio, interpretado com libadwaita.
theme-obsidian-name = Obsidiana
theme-obsidian-desc = Superfícies de grafite de alta legibilidade com acentos frios.
theme-nord-name = Nord
theme-nord-desc = Superfícies azul-acinzentadas frias com acentos em tons gelados.
theme-dracula-inspired-name = Inspirado em Dracula
theme-dracula-inspired-desc = Uma paleta escura e expressiva com CSS original.
theme-solarized-dark-name = Solarized Escuro
theme-solarized-dark-desc = Contraste de baixo brilho com acentos turquesa e âmbar.
theme-high-contrast-name = Alto Contraste
theme-high-contrast-desc = Contornos e contraste mais fortes para controlos críticos.
theme-stream-red-name = Vermelho Emissão
theme-stream-red-desc = Acentos vermelhos orientados para transmissão em estados de direto.
theme-studio-purple-name = Roxo Estúdio
theme-studio-purple-desc = Acentos roxos controlados sem sobrecarregar as superfícies.
theme-ubuntu-violet-name = Violeta Ubuntu
theme-ubuntu-violet-desc = Superfícies violeta inspiradas no Ubuntu com um acento quente para o direto.
theme-custom-css-read-failed = Não foi possível ler o CSS personalizado a partir de { $path }: { $err }
theme-custom-css-no-matching-file = O CSS personalizado está ativado mas não existe ficheiro claro/escuro correspondente definido.
theme-custom-css-path-not-absolute = Os caminhos do CSS personalizado têm de ser absolutos. Introduza o caminho completo, a começar por /, nas Definições.
theme-css-no-display = { $label } não foi carregado porque não existe nenhum ecrã GTK disponível.
theme-css-parse-error = Erro ao processar CSS de { $label }: { $message }
## stats.rs — live streaming telemetry
stats-page-title = Estatísticas da transmissão
stats-page-subtitle = Telemetria em direto consultada ao OBS uma vez por segundo enquanto há ligação.
stats-gauge-fps = FPS
stats-gauge-frame-time = Tempo por fotograma (ms)
stats-gauge-dropped = Fotogramas perdidos
stats-gauge-congestion = Congestão
stats-chart-fps = Fotogramas por segundo
stats-chart-frame-time = Tempo médio de renderização por fotograma (ms)
stats-chart-output-skipped = Fotogramas de saída ignorados por amostra
stats-chart-render-skipped = Fotogramas de renderização perdidos por amostra
stats-card-render-frames = Fotogramas de renderização perdidos
stats-card-output-frames = Fotogramas de saída ignorados
stats-card-stream-frames = Fotogramas perdidos na transmissão
stats-card-frame-time = Tempo médio de renderização por fotograma
stats-card-cpu = Utilização de CPU do OBS
stats-card-memory = Utilização de memória do OBS
stats-card-bitrate = Taxa de bits da transmissão
stats-value-placeholder = —
stats-value-frames = { $skipped } de { $total } ({ $percent } %)
stats-value-ms = { $value } ms
stats-value-percent = { $value } %
stats-value-mb = { $value } MB
stats-value-kbps = { $value } kb/s

## Ajuda, integração inicial e mensagens adicionadas na versão 0.4.
page-help = Ajuda
config-parse-failed-backed-up = Não foi possível processar as definições: { $detail } — o ficheiro foi mantido em { $path } e foram carregadas as predefinições.
config-newer-version = As definições foram guardadas por uma versão mais recente do SceneDeck (versão das definições { $version }). Foram carregadas, mas as alterações não serão guardadas, para que as definições mais recentes fiquem intactas.
config-symlinked = config.json é uma ligação simbólica. O SceneDeck não segue ligações simbólicas, por isso foram carregadas as predefinições e as alterações não serão guardadas. Substitua a ligação por um ficheiro normal para manter as definições.
registry-startup-failed = Não foi possível ler a organização de cenas guardada: { $detail } — são mostradas as predefinições e o ficheiro não é alterado.
app-startup-reader-failed = a leitura dos ficheiros guardados parou inesperadamente
stats-popout-button = Abrir as estatísticas numa janela separada

## ui/pages/help.rs — guia de integração inicial. Os corpos têm várias linhas
## de propósito: cada linha é apresentada separadamente num tópico expansível.
help-page-title = Ajuda e introdução
help-hero-title = Bem-vindo ao SceneDeck
help-hero-description = Uma superfície de controlo nativa para Linux destinada ao OBS Studio. Este guia explica a primeira ligação, mostra como limitar a página Direto às cenas que realmente utiliza e descreve todas as páginas da barra lateral. Expanda um tópico para o ler.
help-expand-hint = Selecione um tópico para o expandir.

help-open-settings = Abrir Definições
help-open-inventory = Abrir Inventário
help-open-doctor = Abrir Diagnóstico
help-open-live = Abrir Direto
help-open-mixer = Abrir Mesa de Mistura
help-open-graph = Abrir Grafo
help-open-stats = Abrir Estatísticas

help-group-start-title = Primeiros passos
help-group-start-description = O caminho mais curto desde uma instalação nova até à primeira mudança de cena.

help-quickstart-title = Cinco passos para a primeira mudança de cena
help-quickstart-subtitle = Siga-os por ordem na primeira vez
help-quickstart-body =
    1. No OBS Studio, abra Ferramentas → Definições do servidor WebSocket e selecione «Ativar servidor WebSocket». Deixe o OBS em execução.
    2. Na mesma janela do OBS, prima «Mostrar informações de ligação» e anote a porta do servidor (4455 por predefinição) e a palavra-passe do servidor.
    3. No SceneDeck, abra Definições e preencha Anfitrião, Porta e Palavra-passe. Mantenha 127.0.0.1 como Anfitrião quando o OBS for executado neste mesmo computador.
    4. Prima Ligar na parte inferior da barra lateral. A linha de estado acima do botão fica verde e apresenta «Ligado».
    5. Abra o Inventário e atribua a função «Principal» às cenas que pretende utilizar durante uma transmissão. Essas cenas —e apenas essas— tornam-se cartões na página Direto.

help-concepts-title = Como o SceneDeck interpreta a sua configuração
help-concepts-subtitle = Funções, a organização guardada e aquilo em que nunca toca no OBS
help-concepts-body =
    As ligações guardadas têm credenciais separadas. Cada ligação, endereço e coleção de cenas tem o seu espaço de trabalho.
    Funções, etiquetas, favoritos, ordem, cores, ícones e vistas nomeadas são organização local; não alteram cenas OBS. A pesquisa e as vistas guardadas não mudam as ações atribuídas.
    Os UUID conhecidos preservam metadados após mudar o nome. Um substituto com outro UUID não herda essa identidade.

help-group-connect-title = Ligação ao OBS
help-group-connect-description = Neste computador ou do outro lado da sala.

help-connect-local-title = Ligação ao OBS neste computador
help-connect-local-subtitle = O caso predefinido: anfitrião 127.0.0.1, porta 4455
help-connect-local-body =
    127.0.0.1 é o endereço que um computador utiliza para comunicar consigo próprio, pelo que é o Anfitrião correto quando o OBS e o SceneDeck são executados lado a lado.
    A porta tem de corresponder à porta do servidor nas Definições do servidor WebSocket do OBS. O OBS utiliza 4455, a menos que a tenha alterado.
    Se «Ativar autenticação» estiver selecionado no OBS, cole a palavra-passe em Definições → Palavra-passe. O SceneDeck guarda-a no serviço de segredos do ambiente de trabalho (GNOME Keyring ou KWallet) quando esse serviço está em execução, nunca no config.json. Quando nenhum serviço de segredos pode arrancar, a palavra-passe continua opcional e uma cópia fica num ficheiro local privado. Esse ficheiro não está encriptado.
    Prima Ligar na barra lateral ou prima Ctrl+R em qualquer momento para voltar a ligar.

help-connect-remote-title = Ligação ao OBS noutro computador
help-connect-remote-subtitle = PC de transmissão num canto, controlo a partir do portátil
help-connect-remote-body =
    Esta é a configuração com dois computadores: o OBS é executado no computador que captura e codifica, e o SceneDeck no computador à sua frente. Ambos têm de estar na mesma rede.
    No computador com o OBS, em Ferramentas → Definições do servidor WebSocket, selecione «Ativar servidor WebSocket» e «Ativar autenticação» e defina uma palavra-passe que possa escrever. Não desative a autenticação: caso contrário, qualquer pessoa na rede que consiga aceder à porta poderá iniciar e parar a transmissão.
    Encontre o endereço do computador com o OBS nesse mesmo computador. No Linux, execute `ip addr` e procure um endereço como 192.168.1.42; no Windows, execute `ipconfig` e leia o Endereço IPv4; no macOS, encontra-se em Definições do Sistema → Rede. É o endereço do computador, não do OBS.
    Permita a porta na firewall do computador com o OBS. No Linux com ufw, utilize `sudo ufw allow 4455/tcp`; no Windows, permita o OBS na Firewall do Windows Defender para redes privadas.
    Nas Definições do SceneDeck, introduza esse endereço como Anfitrião (por exemplo, 192.168.1.42), mantenha a Porta em 4455 e cole a palavra-passe. Prima Ligar.
    É preferível uma ligação com fios para o computador com o OBS. As mudanças de cena por Wi-Fi funcionam, mas um pacote perdido atrasa a mudança.
    Uma sugestão que pode salvar uma transmissão: reserve um endereço fixo para o computador com o OBS nas definições de DHCP do router, para que o Anfitrião guardado continue a funcionar depois de reiniciar.

help-connect-share-title = Permitir que um coapresentador ou moderador controle o painel
help-connect-share-subtitle = Um segundo SceneDeck ligado à mesma régie
help-connect-share-body =
    O servidor WebSocket do OBS aceita vários clientes em simultâneo, pelo que uma segunda pessoa noutro computador pode executar a sua própria cópia do SceneDeck com a mesma régie: é a configuração do tópico anterior feita duas vezes.
    Não existem inícios de sessão individuais: quem tiver o Anfitrião, a Porta e a palavra-passe nas suas Definições tem exatamente o mesmo controlo que o utilizador, incluindo iniciar e parar a transmissão. Partilhe-os apenas com alguém a quem confiaria a sua sessão do OBS.
    Limite primeiro aquilo que a outra pessoa verá. As funções e as cenas ocultas ficam no Inventário local, não no OBS; configure-as no seu computador, exporte o ficheiro de configuração de cenas no Inventário e peça ao colaborador que o importe em vez de começar com uma lista completa e não filtrada.
    Não encaminhe a porta WebSocket para a Internet para dar acesso a um colaborador remoto. Coloquem ambos os computadores na mesma VPN ou rede Tailscale, ou criem um túnel SSH e indiquem como Anfitrião o endereço do túnel.
    Todas as pessoas ligadas veem o mesmo estado em direto: uma mudança de cena ou de regulador feita de qualquer lado aparece imediatamente em ambos, tal como se estivessem ao mesmo teclado.

help-connect-trouble-title = Quando Ligar não funciona
help-connect-trouble-subtitle = Leia o erro e percorra esta lista
help-connect-trouble-body =
    «Ligação recusada» significa quase sempre que o servidor WebSocket não está ativado no OBS ou que a porta não corresponde. Verifique ambos em Ferramentas → Definições do servidor WebSocket.
    Uma ligação que fica pendente e depois excede o tempo limite indica normalmente que uma firewall está a bloquear o tráfego ou que o endereço do Anfitrião pertence a outro computador.
    «Falha na autenticação» significa que a palavra-passe está errada. Introduza-a novamente nas Definições; o campo é apenas de escrita, pelo que parece vazio mesmo quando existe uma palavra-passe guardada.
    Não aparece nada no estado da barra lateral? Confirme que o OBS está realmente em execução e que não está bloqueado por uma janela de diálogo modal própria.
    O SceneDeck volta a ligar automaticamente depois de perder a ligação, e Ctrl+R força uma tentativa imediata.

help-group-scenes-title = Organização das cenas
help-group-scenes-description = A página Direto deve mostrar aquilo para que muda, e nada mais.

help-scenes-hide-title = Ocultar cenas que nunca coloca no ar
help-scenes-hide-subtitle = A definição mais útil para configurar primeiro
help-scenes-hide-body =
    Uma configuração do OBS em utilização acumula cenas que existem apenas para serem aninhadas noutras ou que foram criadas para um teste e nunca eliminadas. Apresentá-las numa superfície de controlo em direto facilita uma mudança errada.
    O SceneDeck só apresenta um cartão em Direto para cenas com a função Principal. Todas as outras funções ficam ocultas, pelo que «ocultar uma cena» significa simplesmente atribuir-lhe qualquer função diferente de Principal.
    Abra o Inventário. Cada cena do OBS tem uma linha com um seletor de função à direita.
    Defina Principal para as poucas cenas que realmente coloca no ar. Para as restantes, escolha: Secundária (uma cena real de que por vezes precisa, mas que não quer em Direto), Módulo (uma sobreposição ou rodapé apenas aninhado noutra cena), Bruta (uma câmara ou captura básica), Depuração (uma cena de teste) ou Arquivo (guardada para mais tarde e afastada).
    As cenas sem função também ficam fora de Direto, pelo que deixá-las Sem atribuição também as oculta. Ainda assim, é melhor atribuir uma função de propósito: a página Diagnóstico assinala as cenas Sem atribuição para que repare nas novas.
    A alteração tem efeito imediato: volte a Direto e o cartão terá desaparecido. Nada mudou no OBS.

help-scenes-order-title = Ordem, cores e ícones
help-scenes-order-subtitle = Torne evidente o cartão certo
help-scenes-order-body =
    Arraste uma cena pela pega à esquerda da respetiva linha no Inventário para definir a ordem. Os cartões de Direto e os atalhos numéricos seguem essa ordem, pelo que o cartão ativado com 1 é o primeiro.
    O seletor da cor de destaque tinge o cartão da cena em Direto. Reserve uma cor forte para as cenas importantes —a cena «estamos em direto» ou a leitura do patrocinador— para que sejam imediatamente visíveis.
    O seletor de ícones à esquerda de cada linha coloca um símbolo no cartão da cena em Direto. Estão disponíveis trinta ícones, além de uma opção «sem ícone» para o remover.
    A ordem, as cores e os ícones são guardados no SceneDeck, não no OBS.

help-scenes-registry-title = Cópia de segurança e transferência da configuração
help-scenes-registry-subtitle = A linha do ficheiro de configuração de cenas no Inventário
help-scenes-registry-body =
    O Inventário exporta o espaço de trabalho do programa selecionado para um ficheiro de configuração de cenas (YAML), incluindo vistas, ações, regras de verificação e predefinições de áudio. Importar substitui a organização deste espaço, não de outros nem as credenciais OBS.
    Atalhos e ações rápidas importados começam desativados. Reveja as identidades antes de os ativar. Os UUID acompanham mudanças de nome; o mesmo nome com outro UUID é outro alvo. Pode remover no Inventário as definições de cenas que já não estão no OBS.

help-group-operate-title = Durante uma transmissão
help-group-operate-description = As páginas que realmente utiliza enquanto está no ar.

help-live-title = A página Direto
help-live-subtitle = Parede de cenas, Studio, áudio e saídas
help-live-body =
    Live é uma parede de cenas. Miniaturas das cenas nas Definições adiciona imagens escurecidas e cartões maiores; ao desativar, regressam os mosaicos compactos.
    No modo direto, os cartões e atalhos mudam Programa. O interruptor Studio na barra superior acompanha o OBS: os cartões preparam Pré-visualização e Transição envia-a para Programa. A transição e a duração suportada só aparecem no modo Studio.
    Expanda a barra de áudio abaixo das cenas para mais controlos ou abra Misturador. Transmissão, gravação, buffer de replay e câmara virtual partilham uma barra de saída.
    Fontes na barra superior abre a visibilidade e as definições detalhadas. Inspecionar uma cena aí nunca muda Programa.
    Sem cartões após ligar? Atribua a função Principal no Inventário às cenas que pretende em Live.

help-hotkeys-title = Mudar de cena com o teclado
help-hotkeys-subtitle = Ctrl+1 … Ctrl+0 por predefinição e configurável
help-hotkeys-body =
    As primeiras dez cenas selecionáveis na ordem guardada do Inventário recebem os dígitos 1–9, seguidos de 0. Cada cartão visível mostra o dígito atribuído; a indicação da cena apresenta a combinação configurada.
    A pesquisa, as vistas guardadas e as favoritas no início não alteram os números. Um atalho pode ativar uma cena ocultada pelo filtro. Reordenar o Inventário sem filtros altera as atribuições.
    Definições → Atalhos de cena permite escolher como premir o algarismo. Um modificador mais o algarismo (Ctrl por predefinição) evita ativações acidentais enquanto escreve. O algarismo isolado é a opção mais rápida. O estilo de tecla líder funciona como no vim: prima a tecla líder, liberte-a e depois prima o algarismo; enquanto aguarda, a legenda apresenta «Líder ativo».
    Os atalhos de cenas funcionam apenas em Live e ficam suspensos quando um campo de texto tem o foco. Um dígito sem cena atribuída indica uma posição vazia sem mudar de cena.

help-audio-title = Áudio: a página Mesa de Mistura e os medidores
help-audio-subtitle = O que indicam as barras coloridas
help-audio-body =
    A barra compacta de áudio de Live expande-se para ajustes rápidos; Misturador oferece os faders completos. Primeiro surgem os dispositivos globais de áudio do OBS e depois as fontes da cena atual, incluindo cenas aninhadas e grupos.
    Os modos da Mesa de Mistura determinam o áudio da cena que está a observar. Ativo segue a cena de emissão do OBS. Selecionado carrega uma cena e permanece nela. Fixado mantém uma cena escolhida como destino permanente enquanto o OBS avança.
    O medidor junto de cada regulador vai de -60 dB em baixo a 0 dB em cima e utiliza os limiares do OBS: verde abaixo de -20 dB para música e fundo, amarelo de -20 a -9 dB para a voz e vermelho acima de -9 dB, onde começa a distorção. Nenhum sinal deve permanecer no vermelho.
    Uma coluna indica uma fonte mono; duas indicam estéreo, esquerda e depois direita. Se apenas a coluna esquerda se mover, metade dos espectadores não ouvirá essa fonte.
    A linha acima do preenchimento mostra o pico mais alto dos últimos vinte segundos, a forma mais rápida de detetar uma distorção que lhe tenha escapado. O quadrado no fundo mostra o nível que chega do dispositivo antes do regulador; se for demasiado alto, mover o regulador não o corrigirá.
    O botão de bloqueio de um cartão apenas imobiliza o controlo deslizante do SceneDeck. Não bloqueia nada no OBS.

help-outputs-title = Transmissão, gravação, replay e câmara virtual
help-outputs-subtitle = E as confirmações que evitam um acidente
help-outputs-body =
    A barra de saída de Live reúne transmissão, gravação, buffer de replay e câmara virtual. Mais controlos de saída abre pausa/retoma, divisão do ficheiro/capítulos e resultados recentes.
    Definições → Segurança de saída controla as confirmações para iniciar e parar transmissões e gravações. Parar exige confirmação por predefinição.
    Os eventos e as observações atualizadas do OBS determinam o estado apresentado. Um pedido aceite não prova, por si só, que uma saída arrancou ou que um ficheiro foi guardado. Os caminhos pertencem ao computador do OBS.

help-group-inspect-title = Verificação da configuração
help-group-inspect-description = Encontre a surpresa antes de ela acontecer no ar.

help-doctor-title = Diagnóstico
help-doctor-subtitle = Problemas estruturais ordenados por gravidade
help-doctor-body =
    O Diagnóstico lê a lista de cenas, as atribuições de funções e os aninhamentos, e comunica o que parece errado como Erros, Avisos e Informação.
    Entre os problemas típicos estão cenas sem função, cenas memorizadas que já não existem no OBS, aninhamentos circulares e cenas aninhadas numa direção que as respetivas funções não permitem.
    É executado novamente sempre que abre a página, e o botão Executar novamente força-o de imediato.
    Vale a pena consultá-lo depois de qualquer alteração à configuração do OBS e mais uma vez antes de entrar em direto.

help-graph-title = Grafo
help-graph-subtitle = Que cenas estão dentro de quais
help-graph-body =
    Aninhar uma cena noutra permite criar sobreposições e disposições partilhadas no OBS, mas também pode fazer com que uma cena dependa de algo de que se esqueceu.
    O Grafo apresenta cada cena principal e o que contém, e compara cada relação com as regras das suas funções: correta, questionável ou proibida.
    Utilize-o para responder a «o que deixa de funcionar se eu alterar esta cena?» antes de a modificar.

help-stats-title = Estatísticas
help-stats-subtitle = Se o computador está a acompanhar
help-stats-body =
    Os indicadores de FPS, tempo de renderização dos fotogramas, fotogramas perdidos e congestionamento da rede ficam primeiro âmbar e depois vermelhos à medida que cada valor piora: os fotogramas perdidos avisam a 1% e o congestionamento a 30%.
    Os gráficos de tendências guardam aproximadamente os últimos dois minutos e os gráficos de barras mostram quando se perderam fotogramas, em vez de um total acumulado, para distinguir um único mau momento de uma tendência.
    As amostras são recolhidas durante todo o tempo em que permanece ligado, pelo que abrir Estatísticas a meio de uma transmissão mostra os minutos anteriores em vez de começar vazio.
    Os contadores de fotogramas vêm do OBS e são repostos quando o OBS ou a saída de transmissão reinicia.

help-group-personalise-title = Personalização
help-group-personalise-description = Aspeto, idioma e localização dos ficheiros.

help-appearance-title = Temas e aspeto
help-appearance-subtitle = Incluindo um visual que combina com o próprio OBS
help-appearance-body =
    O esquema de cores segue por predefinição a preferência clara ou escura do ambiente de trabalho, mas pode forçar uma das opções.
    Os temas são famílias adaptadas aos modos claro e escuro: escolha uma e será aplicada a variante correspondente ao esquema de cores atual. A família OBS reproduz o aspeto do OBS Studio, para que a superfície de controlo não destoe da aplicação que controla.
    O CSS personalizado utiliza ficheiros claros e escuros separados, pelo que um visual personalizado também segue o esquema de cores. Recarregar CSS personalizado aplica as alterações sem reiniciar.
    Movimento controla quanto a interface é animada; defina-o como Reduzido ou Desligado se o movimento distrair ou o computador estiver ocupado.

help-files-title = Onde o SceneDeck guarda os dados
help-files-subtitle = Configuração, organização guardada e palavra-passe do OBS
help-files-body =
    config.json guarda definições e ligações em $XDG_CONFIG_HOME/scenedeck (normalmente ~/.config/scenedeck). show-workspaces.json guarda os espaços; o antigo registry.json é preservado e adotado uma vez.
    bookmarks.json guarda notas. O histórico opcional session-history.json fica em $XDG_STATE_HOME/scenedeck (normalmente ~/.local/state/scenedeck).
    As palavras-passe ficam no serviço de segredos do ambiente de trabalho quando está em execução, separadas por ligação. Quando não pode arrancar, ficam num ficheiro local privado sem encriptação, ao lado de config.json. Exportações JSON/YAML não incluem credenciais. Copie os ficheiros necessários e transfira as palavras-passe separadamente.

help-shortcuts-title = Atalhos de teclado
help-shortcuts-subtitle = A lista completa
help-shortcuts-body =
    F1 — abrir este guia.
    Ctrl+R — voltar a ligar ao OBS.
    Ctrl+, — abrir Definições.
    Ctrl+Q — sair do SceneDeck.
    Ctrl+1 … Ctrl+0 em Live — ativar a cena atribuída a essa posição do Inventário, mesmo que esteja filtrada. Configure a combinação em Definições → Atalhos de cena.
    { palette-title }

## ui/window.rs — janela de boas-vindas da primeira execução
welcome-dialog-heading = Bem-vindo ao SceneDeck
welcome-dialog-body = Parece ser a primeira vez que executa a aplicação. A página Ajuda explica como ligar ao OBS —incluindo quando o OBS está noutro computador— e como limitar a página Direto às cenas que realmente utiliza. Demora apenas alguns minutos e evita alguns erros.
welcome-dialog-later = Agora não
welcome-dialog-open = Ler o guia
window-help-tooltip = Guia de ajuda e introdução

# OBS controls and accessible alternatives
window-stop-disconnect-label = Parar transmissão/gravação e desligar
window-stop-stream-disconnect-label = Parar transmissão e desligar
window-stop-record-disconnect-label = Parar gravação e desligar
disconnect-confirm-heading = Parar a transmissão e a gravação antes de desligar?
disconnect-confirm-body = Transmissão: { $stream }. Gravação: { $recording }. A transmissão e a gravação ativas serão paradas antes de desligar o SceneDeck. Esta ação não para o buffer de repetição nem a câmara virtual.
live-scenes-obs-empty = Esta coleção do OBS não tem cenas. Crie uma cena no OBS e atualize o SceneDeck.
live-organize-scenes = Organizar cenas
mixer-secondary-options = Agrupamento e pesquisa
inventory-move-up = Mover { $scene } para cima
inventory-move-down = Mover { $scene } para baixo
graph-relationship-list = Relações entre cenas — lista de texto
graph-no-dependencies = Sem dependências de cenas aninhadas
audio-source-mute = Silenciar { $source }
audio-source-lock = Bloquear o regulador local de { $source }
audio-source-volume = Volume de { $source }
audio-source-meter = Medidor de pico de áudio de { $source }
audio-meter-no-level = Sem nível visível
audio-meter-no-observation = Sem leitura do nível de áudio

# Session activity

workflow-check-item = Visibilidade da fonte
workflow-activity-requested = Solicitado
workflow-activity-observed = Observado
workflow-activity-failed = Falhou
workflow-activity-connection = Ligação


# Native OBS inspector
control-refresh = Atualizar observações do OBS
control-inspection-note = Inspecione qualquer cena sem alterar o Programa. As alterações de visibilidade afetam a cena ou o grupo que contém o elemento.
control-disconnected = Ligue ao OBS para inspecionar fontes.
control-loading = A ler o estado do OBS…
control-observed = Última observação: há { $seconds } s. Atualize antes de confiar neste estado.
control-scene-selector = Cena a inspecionar — não altera o Programa
control-request-hint = Atualize para carregar os controlos nativos do OBS e a visibilidade das fontes.
control-resume = Retomar gravação
control-pause = Pausar gravação
control-split = Dividir ficheiro de gravação
control-replay-stop = Parar buffer de repetição
control-replay-start = Iniciar buffer de repetição
control-replay-save = Guardar repetição
control-camera-stop = Parar câmara virtual
control-camera-start = Iniciar câmara virtual
control-chapter-name = Nome do capítulo da gravação
control-chapter = Criar capítulo
control-source-search = Pesquisar fontes ou caminhos de origem
control-inspect-source = Inspecionar definições e utilização da fonte
control-hidden-parent = Um elemento ascendente está oculto. Ativar apenas este elemento pode não o tornar visível.
control-sources-empty = Não há elementos de cena nesta observação.
control-shared-source = Áudio, filtros, multimédia e texto afetam esta fonte em todos os locais onde é utilizada. A visibilidade é local ao seu contentor.
control-used-in = Utilizada em — caminhos estruturais
control-program = Programa: { $scene }
control-preview = Pré-visualização: { $scene }
control-take = Transição
control-transition = Transição de cena atual
control-duration = Duração da transição em milissegundos
control-apply = Aplicar
control-studio = Estúdio e transição
control-scene-mode-changed = O modo de estúdio mudou; atualize antes de ativar a cena. A ação não foi repetida.
control-filters = Filtros da fonte
control-text-file = Esta fonte de texto lê um ficheiro. Edite o ficheiro no computador do OBS.
control-text-save = Guardar texto no OBS
control-text = Fonte de texto integrada
control-media-play = Reproduzir
control-media-pause = Pausar
control-media-stop = Parar
control-media-restart = Reiniciar
control-media-previous = Anterior
control-media-next = Seguinte
control-media-seconds = Posição do conteúdo em segundos
control-media-seek = Ir para a posição
control-media = Reprodução de multimédia
control-monitor-host = A monitorização de áudio é reproduzida no computador do OBS, não através do SceneDeck.
control-monitor-off = Monitorização desligada
control-monitor-only = Apenas monitorização — silenciar saída
control-monitor-output = Monitorização e saída
control-audio-sync = Desfasamento de sincronização de áudio (milissegundos)
control-audio-balance = Balanço (0 = esquerda, 0,5 = centro, 1 = direita)
control-audio-track = Faixa de áudio { $track }
control-audio-tracks = Encaminhamento de faixas de áudio
control-advanced-audio = Áudio avançado da fonte
activity-named = { $action } · { $name }
activity-duration = { $action } · { $milliseconds }
activity-volume = { $action } · { $decibels } dB
activity-filter = { $action } · { $input } / { $filter }
activity-item = { $action } · { $owner } #{ $item }


# Operating workspace
workspace-action-acknowledged = Pedido confirmado; estado atualizado a partir do OBS
workspace-replay-observed = O OBS indicou uma repetição guardada: { $path }
control-stale = Último estado conhecido. Atualize as observações do OBS para permitir alterações.
control-no-matches = Nenhuma fonte corresponde à pesquisa. Limpe a pesquisa para mostrar todos os elementos.


# OBS recording volume and session activity
stats-recording-disk = Espaço livre no volume de gravação do OBS
stats-recording-disk-value = { $value } MiB
stats-activity-title = Atividade recente e contexto dos gráficos
stats-activity-detail = As 15 entradas mais recentes da sessão. Selecione uma entrada para marcar o seu instante nos gráficos. Falhas de ligação, amostras em falta e reposições de contadores limitam a interpretação. A proximidade temporal não prova causalidade.
stats-activity-clear-marker = Limpar marcador do gráfico
stats-activity-marker-visible = As linhas tracejadas assinalam o evento selecionado entre as amostras observadas. Os gráficos usam o espaçamento entre amostras.
stats-activity-marker-unavailable = Sem marcador: este evento está fora das amostras retidas, numa lacuna de amostragem ou foi afetado por uma alteração do relógio.
stats-activity-empty = Ainda não foram observadas operações nesta sessão.
stats-activity-entry = { $time } · { $origin } · { $description }
scene-card-stage-hint = Prepare esta cena na Pré-visualização. Use a transição para alterar o Programa.
scene-card-preview-label = Pré-visualização
scene-card-tally = { $program } · { $preview }
hotkey-hint-stage-take = { $binding } · Preparar na Pré-visualização; usar a transição para alterar o Programa.


header-obs-setup = Configuração do OBS
header-obs-unknown = Desconhecido
header-obs-context = Perfil: { $profile } · Coleção de cenas: { $collection }

status-bar-connection-detail = { $state } · OBS { $version }


doctor-structural-title = Estrutura e funções das cenas


output-results-acknowledged = Confirmado

output-results-copy-path = Copiar caminho no computador do OBS

output-results-host-path = Caminho no computador do OBS: { $path }

output-results-record-stop = Parar gravação

output-results-unconfirmed = Não confirmado

output-results-title = Resultados das saídas

output-results-detail = Os pedidos e as observações do OBS estão separados. Um evento de gravação pode vir de outro controlador. Os caminhos pertencem ao computador do OBS. São mantidos os 24 resultados mais recentes desta sessão.

record-elapsed-tooltip = Tempo decorrido desde que o OBS comunicou o início da gravação, incluindo pausas. Não é a duração do ficheiro gravado.

window-open-navigation = Abrir navegação
sources-title = Fontes
sources-back = Voltar às fontes
sources-select-hint = Selecione uma fonte para consultar as definições.
sources-text-conflict = Este texto foi alterado no OBS. Cancele para carregar o texto atual antes de guardar.
inventory-role-column = Função
inventory-scene-options = Opções de { $scene }
settings-scene-previews = Miniaturas das cenas
settings-scene-previews-description = Mostrar miniaturas escurecidas em cartões Live maiores.
live-audio-expand = Expandir áudio
live-audio-collapse = Recolher áudio
studio-mode-label = Studio
scene-card-image-pending = Miniatura indisponível
scene-card-program-label = Programa
output-options = Mais controlos de saída
output-replay-label = Replay · { $state }
output-camera-label = Câmara virtual · { $state }

output-camera-name = Câm. virtual
output-replay-name = Replay

# Hardening: save completion and safe custom-theme dependencies.
app-persistence-drain-timeout = Ainda há operações de guardar pendentes. «Repetir» volta a aguardar; «Cancelar» mantém a aplicação aberta.
app-persistence-drain-worker-failed = Uma operação em segundo plano falhou. As alterações podem não ter sido escritas no disco. «Cancelar» mantém a aplicação aberta para que possa verificar e guardar novamente. «Repetir» aguarda as operações de guardar seguintes, mas não consegue recuperar a operação que falhou. «Fechar mesmo assim» aceita que as respetivas alterações podem perder-se; as restantes operações de guardar pendentes serão concluídas na mesma.
app-persistence-close-anyway = Fechar mesmo assim (podem perder-se alterações)
theme-custom-css-dependencies-forbidden = O CSS personalizado tem de ser autónomo: não são permitidos @import, dependências de imagens através de url() nem regras malformadas ou com aninhamento excessivo. Incorpore os estilos diretamente e utilize gradientes ou cores em vez de imagens externas.
theme-custom-css-color-loop = O CSS personalizado não foi aplicado: as suas cores com nome formam um ciclo ({ $colors }) que o GTK apresentaria como branco ou preto puro. Defina as cores da paleta do SceneDeck com valores literais ou outras cores @scenedeck_*, e não com nomes do libadwaita como @window_bg_color.

# Topology readiness: no structural verdict before a complete observation.
topology-missing-title = Topologia das cenas não observada
topology-missing-description = Ligue-se ao OBS e atualize as observações antes de confiar nas relações entre cenas ou nas verificações estruturais.
topology-loading-title = A ler a topologia das cenas…
topology-loading-description = A aguardar uma observação completa do OBS. As verificações estruturais ainda não estão disponíveis.
topology-failed-title = Não foi possível ler a topologia das cenas
topology-failed-description = As verificações estruturais não estão disponíveis. Atualize para tentar novamente. O OBS reportou: { $error }
topology-empty-title = Nenhuma cena observada
topology-empty-description = O OBS reportou com êxito que não existem cenas nesta coleção. Crie uma cena no OBS e depois atualize.
doctor-refresh-topology-tooltip = Atualizar a topologia das cenas a partir do OBS e executar novamente as verificações estruturais.
media-state-none = Sem multimédia
media-state-playing = A reproduzir
media-state-opening = A abrir
media-state-buffering = A carregar
media-state-paused = Em pausa
media-state-stopped = Parado
media-state-ended = Terminado
media-state-error = Erro
media-state-unknown = Desconhecido
workspace-warning-truncated = Inventário de fontes truncado: orçamento de inspeção esgotado
workspace-warning-container = { $path }: { $detail }
workspace-warning-visibility = Visibilidade de { $owner } / { $item } indisponível: { $detail }
workspace-warning-recursion = Análise de cenas aninhadas parada em { $path }
workspace-warning-usage-partial = Pesquisa de utilizações parcial: limitada a { $scenes ->
    [one] { $scenes } cena
   *[other] { $scenes } cenas
    } e { $items ->
    [one] { $items } elemento inspecionado
   *[other] { $items } elementos inspecionados
}
workspace-warning-omitted = { $count ->
    [one] Foi omitido mais 1 aviso sobre fontes
   *[other] Foram omitidos mais { $count } avisos sobre fontes
}
controller-workspace-superseded = Uma alteração ou atualização mais recente substituiu esta alteração da fonte antes de chegar ao OBS. Verifique a fonte e tente novamente, se necessário.
controller-workspace-admission-full = Há demasiadas alterações de fontes à espera do OBS. Aguarde um momento e tente novamente.
controller-workspace-text-changed = O texto mudou no OBS. Atualize antes de guardar
controller-workspace-action-cancelled = O SceneDeck parou esta alteração porque a ligação ou a coleção de cenas mudou. Atualize, verifique o resultado e tente novamente, se necessário.
controller-endpoint-changed = O endpoint do OBS mudou; volte a ligar e atualize
controller-collection-changed = A coleção do OBS mudou; atualize antes de continuar
controller-collection-changed-during-read = A coleção de cenas do OBS mudou durante a leitura. Atualize para ler a nova coleção.
controller-audio-changed = O áudio mudou no OBS durante a leitura. Tente novamente para ver os valores atuais.
controller-outputs-still-active = A transmissão ou a gravação continuava ativa após o pedido de paragem
controller-shutdown-unconfirmed = Desligado, mas o SceneDeck não conseguiu confirmar que a transmissão e a gravação pararam ({ $detail }). Nada foi repetido; verifique o OBS e pare lá as saídas que continuem ativas.
controller-stop-deadline = o OBS não respondeu a tempo
controller-connection-deadline = O OBS não respondeu a tempo. Verifique se o OBS está em execução e se o anfitrião e a porta nas Definições estão corretos e volte a ligar.
controller-endpoint-invalid = O endereço ou a porta do OBS guardados não são válidos; corrija-os nas Definições
controller-publication-backlog = O SceneDeck ficou para trás nas notificações do OBS. Volte a ligar e atualize; o histórico de saídas pode estar incompleto.
controller-event-connection-ended = O OBS deixou de enviar atualizações. Volte a ligar para ver o estado atual.

# Scene identity changes
registry-scene-rename-conflict = A cena «{ $old }» foi renomeada para «{ $new }», mas esse nome já tem metadados locais. Ambas as entradas foram mantidas; consulte o Inventário.
registry-scene-rename-backlog = Chegaram demasiadas alterações de cenas durante a importação. Quando terminar, verifique as funções das cenas no Inventário.

# Collection-specific curation
workspace-curation-title = Espaço de trabalho do programa
workspace-curation-loading = A carregar a organização desta coleção…
workspace-curation-unavailable = Ligue-se ao OBS e aguarde pela coleção de cenas.
workspace-curation-failed = Não foi possível carregar o espaço de trabalho do programa para esta coleção. Atualize para tentar novamente ou volte a ligar ao OBS. Detalhes: { $error }
workspace-queue-full = demasiadas alterações pendentes do espaço de trabalho
workspace-curation-retry = Tentar novamente
workspace-evicted = São guardados no máximo { $limit } espaços de trabalho. Foram removidos os usados há mais tempo: { $collections }

# Saved OBS connections
settings-connections-description = Guarde uma configuração para cada ligação OBS. Selecionar não volta a ligar; use Ligar configuração guardada quando estiver pronto.
settings-connections-picker = Ligação guardada
settings-connection-name = Nome da ligação
settings-connection-add = Adicionar ligação
settings-connection-connect = Ligar configuração guardada
settings-connection-new-name = Nova ligação { $number }
settings-connection-name-empty = Introduza um nome para esta ligação.
settings-connection-host-empty = Introduza o anfitrião do OBS.
settings-connection-host-invalid = Introduza um endereço IP ou um nome de anfitrião formado pelas letras a–z, algarismos, hífenes (-), sublinhados (_) e pontos.
settings-connection-port-invalid = Introduza uma porta entre 1 e 65535.
settings-connection-unencrypted-remote = Sem encriptação: o OBS WebSocket envia cada comando em texto simples, e o início de sessão pode ser intercetado e quebrado. Para um endereço remoto, use um túnel SSH ou uma VPN.
settings-obs-connected-profile = Ligado a { $name } ({ $endpoint }), OBS { $version }

inventory-retained-identity = { $role } · Guardado após um conflito de nome ou identidade; não aplicado a uma cena.

inventory-scene-favorite = Favorita
inventory-curation-summary = { $favorite } · { $tags }
inventory-scene-tags = Etiquetas (separadas por vírgulas)
inventory-apply-tags = Aplicar etiquetas

deck-search-placeholder = Pesquisar cenas e etiquetas
deck-favorites-only = Só favoritas
deck-reset = Mostrar todas
deck-no-results = Nenhuma cena corresponde a esta vista. Limpe os filtros para mostrar todas as cenas.
deck-reorder-hint = Limpe os filtros para reordenar as cenas.

deck-menu = Vistas
deck-none = Ainda não há vistas guardadas.
deck-remove = Remover a vista «{ $name }»
deck-save-title = Guardar vista
deck-save-help = Escolha um nome único. A pesquisa atual e o filtro de favoritas serão guardados para este espaço de trabalho.
deck-cancel = Cancelar
deck-save = Guardar
deck-name = Nome da vista

## Command palette
palette-title = Paleta de comandos (Ctrl+K)
palette-search = Pesquisar cenas e ações…
palette-open-page = Abrir { $page }
palette-stage-scene = Preparar { $name }
palette-switch-scene = Mudar para { $name }
palette-open-source = Abrir fonte { $name }
palette-unmute = Ativar som de { $name }
palette-restart = Reiniciar { $name }
palette-disable-filter = Desativar { $filter } · { $name }
palette-enable-filter = Ativar { $filter } · { $name }
palette-scope-changed = As ações OBS não estão disponíveis nesta paleta. Volte a abri-la após ligar ou mudar de espaço de trabalho.
palette-empty = Nenhuma ação correspondente.
palette-hint = Use ↑ / ↓ para selecionar, Enter para executar e Esc para fechar. As ações guardadas de multimédia e filtros funcionam em todas as páginas.
palette-unavailable = Indisponível: verifique a ligação, atualize o estado do OBS ou reveja a fonte da ação.

## Custom action shortcuts
binding-title = Atalhos de ações
binding-description = Os atalhos pertencem a este espaço e funcionam em todas as páginas, exceto durante a escrita. Os atalhos em conflito ficam inativos. Os importados começam desativados.
binding-manage = Gerir atalhos de ações
binding-invalid = Use Ctrl, Alt ou Super com um carácter, ou uma tecla de função F2–F24.
binding-reserved = Este atalho está reservado pela aplicação.
binding-slots-conflict = Este atalho entra em conflito com as definições de posições das cenas.
binding-duplicate = Outra ação ativada já utiliza este atalho.
binding-empty = Ainda não existem atalhos de ações.
binding-enabled = Ativado
binding-edit = Editar atalho
binding-remove = Remover atalho
binding-add = Adicionar atalho
binding-record-help = Escolha uma ação e registe uma combinação de teclas. Escape cancela o registo. As entradas partilhadas afetam todas as cenas que as utilizam.
binding-action = Ação
binding-record = Registar atalho
binding-recording = Prima uma combinação de teclas…
binding-unavailable = Ação indisponível. O estado OBS está a ser atualizado; verifique-o e prima o atalho novamente.

action-inspect-input = Consultar multimédia e filtros de uma fonte
action-inspect-none = Escolha uma fonte…
action-inspect-help = As ações disponíveis aparecem abaixo. A seleção em Fontes é mantida.

quick-title = Ações rápidas
quick-manage = Personalizar ações rápidas
quick-add = Fixar ação
quick-edit = Alterar ação
quick-remove = Remover ação fixada
quick-up = Mover ação para cima
quick-down = Mover ação para baixo
quick-empty = Fixe os controlos frequentes junto das cenas.
quick-description = Os controlos fixados pertencem a este espaço de trabalho. As fontes partilhadas afetam todas as cenas que as utilizam.
quick-disabled = Desativada — reveja e ative em Personalizar.
quick-observed = Estado observado: { $state }
quick-ready = Pronta
quick-muted = Silenciado
quick-unmuted = Com som
quick-filter-enabled = Filtro ativado
quick-filter-disabled = Filtro desativado

quick-toggle-mute = Alternar silêncio · { $name }
quick-toggle-filter = Alternar filtro · { $name } / { $filter }

# Readiness review
preflight-title = Verificação prévia
preflight-description = Verifique a preparação antes de começar. Fale para o microfone selecionado: o sinal após o fader acima de −50 dBFS é recordado durante 10 segundos enquanto existirem níveis recentes. Leituras indisponíveis ou antigas continuam desconhecidas.
preflight-close = Fechar
preflight-passed = Aprovado
preflight-failed = Requer atenção
preflight-unknown = Desconhecido
preflight-skipped = Ignorado
preflight-refresh = Atualizar observações do OBS
preflight-reset = Reiniciar lista
preflight-ready = Pronto: todas as verificações configuradas foram aprovadas.
preflight-attention = Reveja as verificações abaixo.
preflight-collection-result = Coleção: { $status } — esperada «{ $expected }», observada «{ $actual }»
preflight-scene-result = Cena «{ $name }»: { $status }
preflight-no-scenes = Cenas necessárias: nenhuma configurada.
preflight-mic-result = Microfone «{ $name }»: presente { $presence }; sem silêncio { $unmuted }; sinal recente { $signal }
preflight-disk-result = Espaço de gravação (mínimo { $minimum } MiB): { $status }

preflight-configure = Configurar verificação prévia
preflight-expected = Coleção de cenas esperada
preflight-targets-description = Alterar a expectativa reinicia as escolhas de cenas e microfone. As opções disponíveis vêm da coleção observada; os elementos guardados ausentes continuam visíveis. Para escolher outra coleção, mude para ela no OBS e reabra Configurar.
preflight-scenes = Cenas necessárias
preflight-check-mic = Verificar presença, silêncio e sinal do microfone
preflight-no-scene-choices = Sem cenas disponíveis para esta expectativa.
preflight-no-microphone = Nenhum microfone selecionado
preflight-check-disk = Verificar espaço de gravação
preflight-minimum-disk = Espaço livre mínimo (MiB)
preflight-manual-items = Lista manual (um item único por linha)
preflight-invalid-plan = Introduza uma coleção esperada, um limite de espaço inteiro positivo e itens únicos.
preflight-saving = A guardar…
preflight-save-failed = Não foi possível guardar: { $error }. As alterações continuam aqui; tente guardar novamente.
preflight-editor-retired = A ligação, coleção ou plano guardado mudou. Feche este editor e volte a abri-lo.

preflight-continue = Continuar para iniciar { $output }…
preflight-continue-description = Pode continuar com verificações pendentes. Mantêm-se as definições habituais de confirmação. Nada começa automaticamente.
preflight-review-before-output = Rever verificações antes de iniciar transmissão ou gravação

preflight-free-space = Espaço livre de gravação observado: { $space } MiB

# Sustained live health
health-title = Alertas de estado em direto
health-network = Perda de fotogramas na rede
health-render = Sobrecarga de renderização
health-encoder = Sobrecarga de codificação
health-disk = Pouco espaço de gravação
health-network-help = O OBS está a perder fotogramas da transmissão. Verifique a rede ou reduza o bitrate.
health-render-help = O OBS está a saltar fotogramas de renderização. Reduza a complexidade das cenas ou as definições de vídeo.
health-encoder-help = O OBS está a saltar fotogramas de codificação. Reduza a carga do codificador ou as definições de gravação e transmissão.
health-disk-help = Durante a gravação, o volume tem menos de 1 GiB livre. Liberte espaço ou termine a gravação antes de o esgotar.
health-active = Requer atenção
health-recovering = Recuperação — as leituras recentes são normais
health-unobserved = Leituras recentes indisponíveis
health-caption = { $title } — { $phase }
health-more = { $summary } · mais { $count }
health-policy = Os alertas requerem pelo menos 1% de fotogramas perdidos em intervalos recentes durante 5 segundos. O espaço reduzido também deve persistir 5 segundos. Os avisos de desempenho desaparecem após 10 segundos de leituras normais; dados ausentes ou antigos não indicam recuperação.
health-open-stats = Abrir estatísticas
health-no-alerts = Sem alertas de estado atuais.

health-connection-lost = Ligação ao OBS perdida
health-stream-stopped = Transmissão parada
health-record-stopped = Gravação parada
health-connection-help = O SceneDeck perdeu a ligação ao OBS. Verifique o OBS e a rede e volte a ligar. O estado das saídas fica por confirmar até as observações regressarem.
health-stream-stopped-help = O OBS comunicou que a transmissão parou sem um comando recente de paragem pelo SceneDeck. Verifique o OBS e o destino antes de reiniciar.
health-record-stopped-help = O OBS comunicou que a gravação parou sem um comando recente de paragem pelo SceneDeck. Verifique o espaço e o OBS. Este alerta não confirma que um ficheiro foi guardado.
health-acknowledge = Reconhecer

health-event-policy = Os alertas de eventos pertencem à ligação atual. A recuperação observada ou uma nova ligação remove-os. O reconhecimento apenas remove o aviso.

# Selected-input audio health
health-audio-silence = { $input }: silêncio
health-audio-clipping = { $input }: saturação
health-audio-silence-help = Silenciado ou a −50 dBFS ou menos após o fader durante 15 segundos. Verifique o microfone, o silêncio e o encaminhamento. Desative esta regra para silêncio planeado.
health-audio-clipping-help = Pelo menos um canal manteve-se no máximo da escala antes do fader durante um segundo. Verifique o ganho de entrada.
health-audio-disabled = Monitorização desativada
health-audio-missing = A entrada selecionada está ausente ou é ambígua
health-audio-monitoring = A monitorizar leituras recentes
health-audio-muted = Monitorização — entrada silenciada
health-audio-settings = Monitorização de áudio
health-audio-select = Manter uma regra para esta entrada
health-audio-check-silence = Avisar sobre silêncio prolongado
health-audio-check-clipping = Avisar sobre saturação prolongada
health-audio-policy = Selecione entradas para adicionar regras; desmarque para remover a regra. Ative a monitorização explicitamente. As regras funcionam durante a ligação, mesmo antes de iniciar as saídas. Silêncio: 15 segundos a −50 dBFS ou menos após o fader, ou silenciado. Saturação: um segundo no máximo da escala antes do fader. A recuperação exige dez segundos de leituras normais. Leituras ausentes ou antigas indicam indisponibilidade, não silêncio. Atualize para encontrar entradas.
health-audio-invalid = Escolha pelo menos um aviso por regra ativada e mantenha apenas uma regra por entrada.
health-audio-saved = Regras guardadas.
health-audio-unsaved = Alterações por guardar.
health-audio-retired = O espaço de trabalho ou as regras guardadas mudaram. Feche e reabra este editor.

# Observed media timing
media-progress-label = Progresso do conteúdo
media-position-observed = Posição observada: { $time }
media-duration-observed = Duração: { $time }
media-time-remaining = Tempo restante: { $time }
media-time-unavailable = Indisponível
media-duration-unavailable = Indisponível ou indefinida
media-progress-hint = Os tempos refletem a última observação do OBS. Usa o campo de posição abaixo para avançar ou recuar.

# Local timestamp bookmarks
bookmarks-title = Marcadores
bookmark-policy = Guardados localmente. O tempo de sessão inclui pausas. O tempo do OBS é uma amostra recente da saída, não uma posição no ficheiro nem um capítulo.
bookmark-name = Nome do marcador
bookmark-add = Adicionar marcador
bookmark-retry = Tentar novamente
bookmark-saving = A guardar…
bookmark-save-error = Marcadores indisponíveis ou por guardar: { $error }
bookmark-scope-changed = Liga ao OBS ou volta a abrir esta janela após mudar a ligação ou coleção. As notas existentes continuam disponíveis.
bookmark-saved = { $count ->
    [one] { $count } marcador guardado localmente
   *[other] { $count } marcadores guardados localmente
}
bookmark-default = Marcador { $number }
bookmark-invalid-name = Introduz um nome de 1–120 caracteres sem caracteres de controlo.
bookmark-full = Foi atingido o limite de 2000 marcadores. Remove notas para adicionar mais.
bookmark-rename = Mudar nome
bookmark-remove = Remover
bookmark-record-unknown = Tempo de gravação indisponível
bookmark-record-inactive = A gravação estava inativa
bookmark-record-time = Tempo de saída do OBS: { $time } · { $state } · Idade da amostra: { $age } s
bookmark-description = { $created }
    Sessão { $session }: { $elapsed } desde a ligação
    { $connection } · { $endpoint }
    Coleção: { $collection } · Cena observada: { $scene }
    { $recording }

# Session reports and explicit export
reports-title = Relatórios de sessão
reports-previous = Sessão anterior
reports-next = Sessão seguinte
reports-refresh = Atualizar instantâneo
reports-export-json = Exportar JSON
reports-export-csv = Exportar CSV
reports-include-endpoint = Incluir nas exportações o endereço do OBS e o nome da ligação
reports-include-paths = Incluir nas exportações os caminhos de ficheiros do OBS
reports-empty = Ainda não foram registadas sessões. Ligue ao OBS para iniciar um relatório.
reports-current = Sessão atual
reports-scene = Cena observada: { $scene }
reports-ended = Sessão de observação terminada: { $reason }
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
reports-alert-cleared = Alerta removido; não confirma recuperação
reports-exporting = A exportar…
reports-exported = Exportação guardada: { $path }
reports-export-error = Falha na exportação: { $error }
reports-policy = As últimas oito sessões de ligação permanecem na memória. O histórico guardado também está disponível aqui. Atualize para incluir novas observações ou alterações aos marcadores. A exportação conserva o instantâneo selecionado. As confirmações não comprovam que foi guardado um ficheiro; os caminhos pertencem ao computador do OBS.
reports-view-limit = Esta vista mostra os últimos 150 eventos e 50 marcadores. As exportações incluem todos os registos conservados. Amostras em falta e reposições dos contadores limitam a interpretação; os contadores de fotogramas são cumulativos.
reports-summary = { $start } → { $end }
    { $connection } · { $endpoint }
    Eventos conservados: { $events } · Omitidos: { $omitted } · Lacunas de atividade: { $gaps }
    Amostras observadas: { $samples } · Conservadas: { $kept }
    CPU máxima medida: { $cpu } · FPS mínimos medidos: { $fps }
    Marcadores: { $bookmarks }

# Optional session history
history-title = Histórico de sessões
history-enable = Guardar automaticamente o histórico
history-retain = Sessões a conservar (1–32)
history-apply = Aplicar definições do histórico
history-retry = Recarregar e tentar novamente
history-clear = Limpar histórico guardado
history-saving = A guardar ou carregar histórico…
history-error = Histórico indisponível ou por guardar: { $error }
history-writer-failed = Não foi possível escrever o histórico da sessão
history-status = { $mode } · Sessões guardadas: { $count }
history-on = Histórico automático ativado
history-off = Histórico automático desativado
history-settings-changed = As definições foram alteradas noutro local. Volte a abrir esta janela.
history-app-closed = SceneDeck fechado
reports-interrupted = Execução anterior; hora de fim desconhecida
history-settings-description = O registo automático está desativado por predefinição. Gira aqui a retenção, o recarregamento e as falhas ao guardar.
history-policy = Ativar o histórico guarda o relatório atual, incluindo eventos anteriores conservados, e as sessões futuras. Os dados são guardados aproximadamente a cada dez segundos e nas mudanças de sessão. Desativar interrompe novos registos e mantém os relatórios existentes. Aplicar um limite menor remove as sessões guardadas mais antigas. Os marcadores são guardados separadamente.
history-clear-confirm = Remover todo o histórico guardado e por guardar? Os relatórios recentes na memória e os marcadores continuam disponíveis. A ligação atual não voltará a ser guardada; o histórico automático retoma na próxima ligação, se estiver ativado.

history-exit-requested = Foi pedida a saída do SceneDeck
history-exit-resumed = Saída cancelada ou adiada; registo do relatório retomado

# Selected-input audio presets
preset-title = Predefinições de áudio
preset-open = Abrir
preset-shared = Seleciona entradas para guardar os seus valores atuais de silêncio e ganho. As alterações a uma entrada afetam todas as cenas que a utilizam. As predefinições pertencem a esta ligação e coleção de cenas.
preset-name = Nome da predefinição
preset-new = Nova predefinição
preset-save = Guardar entradas selecionadas
preset-replace = Substituir predefinição selecionada
preset-rename = Mudar o nome da predefinição
preset-delete = Eliminar predefinição selecionada
preset-preview = Pré-visualizar valores guardados
preset-missing = Em falta ou indisponível
preset-invalid = Escolhe entre 1 e 64 entradas disponíveis e um nome único até 80 caracteres. Podes guardar até 64 predefinições.
preset-current = Atual: { $value }
preset-saved = Guardado: { $value }
preset-none = Seleciona uma predefinição guardada para consultar os valores.
preset-refresh-needed = Atualiza os dados de áudio antes de guardar uma predefinição ou rever alterações.
preset-retired = O espaço de trabalho ou as predefinições guardadas mudaram. Fecha este editor e volta a abri-lo.
preset-pending = Em espera
preset-running = A verificar e aplicar
preset-observed = Valores confirmados pelo OBS
preset-unchanged = Já corresponde
preset-changed = Os valores mudaram; revê novamente
preset-failed = Pedido falhou
preset-unconfirmed = Resultado não totalmente confirmado
preset-cancelled = Alterações restantes canceladas
preset-acknowledgements = Confirmações do OBS: ganho { $gain }, silêncio { $mute }
preset-outcome = { $phase } · { $acknowledgements }
preset-outcome-with-detail = { $phase } · { $acknowledgements } · { $detail }
preset-activity = { $preset } · { $input }: { $outcome }
preset-unavailable = Não é possível aplicar: ligação indisponível, outra predefinição em curso ou revisão expirada.
preset-review = Rever alterações
preset-apply = Aplicar às entradas disponíveis
preset-cancel = Parar alterações restantes
preset-apply-policy = Revê antes de aplicar. As entradas em falta são ignoradas; as restantes podem concluir independentemente. Uma confirmação do pedido não confirma a leitura dos valores. O ganho é verificado antes de ativar o som. Parar impede novas alterações, mas não desfaz as concluídas. Atualiza e revê se os valores mudarem.
preset-unsupported = Esta ligação ao OBS não anuncia todos os pedidos necessários para aplicar predefinições de áudio.
preset-reviewed = Os valores revistos são mantidos durante até 30 segundos.

# Desktop portal shortcuts
global-title = Atalhos do ambiente de trabalho
global-description = Registe até 64 ações ativadas para este espaço de trabalho ligado. O ambiente de trabalho escolhe as teclas e pode pedir permissão. As teclas confirmadas substituem as da aplicação até serem paradas. O registo termina ao desligar, alterar o espaço ou os atalhos, ou fechar a janela principal; volte a ativá-lo quando estiver pronto.
global-enable = Ativar atalhos do ambiente de trabalho
global-stop = Parar atalhos do ambiente de trabalho
global-off = Os atalhos do ambiente de trabalho estão desativados.
global-pending = A aguardar o ambiente de trabalho…
global-active = Os atalhos do ambiente de trabalho estão ativos. Teclas atribuídas:
global-none = O ambiente de trabalho não atribuiu atalhos.
global-unavailable = Não foi possível ativar os atalhos. Verifique se o ambiente de trabalho disponibiliza o portal GlobalShortcuts e tente novamente.
portal-bus-address = Não foi possível obter o endereço do barramento de sessão
portal-connect-failed = A ligação ao portal do ambiente de trabalho falhou
portal-request-failed = O pedido ao portal do ambiente de trabalho falhou
portal-unavailable = O portal GlobalShortcuts não está disponível
portal-no-owner = O portal não tem proprietário
portal-no-unique-name = O barramento não tem um nome único
portal-invalid-request-handle = Identificador do pedido inválido
portal-unexpected-request-path = Caminho inesperado do pedido ao portal
portal-request-timed-out = O pedido ao portal expirou
portal-request-closed = O pedido ao portal foi fechado
portal-invalid-response = Resposta do portal inválida
portal-request-cancelled = O pedido ao portal foi cancelado
portal-request-refused = O pedido ao portal foi recusado
portal-unexpected-session-path = Caminho inesperado da sessão do portal
portal-invalid-bound-shortcuts = Atalhos associados inválidos
portal-invalid-path = Caminho de objeto do portal inválido
portal-connection-timed-out = A ligação ao portal expirou

help-controls-subtitle =
    Atalhos, ações rápidas e predefinições de áudio

help-controls-body =
    Ctrl+K pesquisa cenas e ações suportadas. Definições → Atalhos de ações atribui teclas estáveis; as ações rápidas de Live fixam controlos individuais. Entradas partilhadas afetam todas as cenas que as utilizam.
    Os atalhos do ambiente de trabalho são ativados explicitamente no gestor e exigem um portal compatível. O ambiente de trabalho escolhe as teclas; mudar a ligação, espaço ou atalhos, ou fechar a janela principal, termina o registo.
    Mixer → Predefinições de áudio guarda ganho e silêncio das entradas escolhidas. Reveja alterações e entradas em falta antes de aplicar. Os resultados distinguem confirmações e valores observados; pode haver sucesso parcial. Parar cancela alterações não enviadas; voltar a ligar não as repete.

help-readiness-subtitle =
    Preparação e avisos persistentes em direto

help-readiness-body =
    A verificação prévia revê coleção esperada, cenas necessárias, silêncio/sinal do microfone escolhido, espaço de gravação e uma lista manual. Nunca inicia uma saída. Dados desconhecidos ou antigos não contam como aprovação.
    Os avisos permanecem visíveis entre páginas. Detetam perdas recentes e persistentes de fotogramas, sobrecarga de renderização/codificação, pouco espaço, perda de ligação e paragens inesperadas. Regras de silêncio/saturação exigem entradas escolhidas explicitamente; os medidores não provam o que o público ouve.

help-session-subtitle =
    Marcadores, multimédia e relatórios de sessão

help-session-body =
    Fontes mostra progresso e tempo restante quando OBS fornece duração, além da procura suportada. Os controlos de saída incluem pausa e retoma da gravação.
    Os marcadores guardam tempo local da sessão e uma amostra recente do tempo de gravação OBS. Pausas e novas ligações significam que não são posições exatas do ficheiro nem capítulos.
    Os relatórios guardam eventos, incidentes e evidência de saídas com limites e exportação CSV/JSON. O histórico automático está desativado por predefinição; ative-o e escolha retenção em Histórico de sessões. Pedidos e confirmações permanecem separados dos resultados observados. Os caminhos de gravação pertencem ao computador OBS.
