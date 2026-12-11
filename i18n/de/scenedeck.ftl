## SceneDeck UI strings (German).
##
## Grouped by the module each message is used from. Message ids are prefixed
## with the module name to keep them unambiguous in this single shared file.

## Internal — used only by the i18n loader's own regression test, not shown
## in the UI. Every locale must define this so the smoke test can confirm the
## locale's bundle loaded (not just the `en` fallback).
i18n-loader-smoke-test = Lokalisierung geladen.

## presentation/error.rs — user-facing renderings of AppError. `detail` is raw
## upstream text (often from OBS or the OS) and is never translated.
error-connection = OBS-Verbindung fehlgeschlagen: { $detail }
error-auth = OBS-Authentifizierung fehlgeschlagen: { $detail }
error-request = OBS-Anfrage fehlgeschlagen: { $detail }
error-storage = Speicherfehler: { $detail }
error-credential = Fehler im Anmeldedatenspeicher: { $detail }
obs-error-thumbnail-cancelled = Miniaturansicht abgebrochen
obs-error-source-budget = Budget für die Quellenprüfung ist aufgebraucht
obs-error-container-budget = Budget für die Containerprüfung ist aufgebraucht
obs-error-input-budget = Die Eingabeliste übersteigt das Prüfungsbudget
obs-error-audio-budget = Die Audioliste übersteigt das Prüfungsbudget
obs-error-text-builtin = Nur eingebaute Textquellen können bearbeitet werden
obs-error-text-file = Dateibasierte Textquellen können nicht bearbeitet werden
obs-error-seek-duration = Mediendauer nicht verfügbar; Suchen deaktiviert
obs-error-seek-outside = Medienposition liegt außerhalb der aktuellen Dauer
obs-error-mute = Stummschaltung von { $subject } nicht verfügbar: { $detail }
obs-error-volume = Lautstärke von { $subject } nicht verfügbar: { $detail }
obs-error-invalid-volume = { $subject } hat eine ungültige Audiolautstärke geliefert
obs-error-visibility = Sichtbarkeit von { $subject } nicht verfügbar: { $detail }
obs-error-named = { $subject }: { $detail }
obs-error-text-defaults = Textvorgaben nicht verfügbar; Bearbeitung deaktiviert: { $detail }
obs-error-input-settings = Eingabeeinstellungen: { $detail }
obs-error-filters = Filter: { $detail }
obs-error-media = Medien: { $detail }
obs-error-audio-mute = Audiostummschaltung nicht verfügbar: { $detail }
obs-error-audio-volume = Audiolautstärke nicht verfügbar: { $detail }
obs-error-advanced-audio = Erweitertes Audio: { $detail }
obs-error-invalid-scene-item = Sichtbarkeit von { $owner } / { $item } nicht verfügbar: OBS hat eine ungültige Szenenelement-ID { $id } gemeldet
obs-error-stale = Anfrage übersprungen, weil sie nicht mehr zum aktuellen OBS-Zustand passt; sie wurde nicht gesendet
obs-error-gate-timeout = OBS hat vor der Anfragefrist nicht geantwortet; das Ergebnis ist unbekannt und die Anfrage wurde nicht wiederholt
obs-error-connection-retired = diese OBS-Verbindung wurde stillgelegt; die Anfrage wurde aufgegeben und nicht wiederholt
obs-error-retired-cancelled = OBS-Anfrage abgebrochen; ausstehende Ergebnisse und Rücklesen sind unbekannt; Befehle wurden nicht wiederholt
obs-error-retired-deadline = OBS-Anfragefrist überschritten; ausstehende Ergebnisse und Rücklesen sind unbekannt; Befehle wurden nicht wiederholt
error-notification-title = SceneDeck-Fehler: { $message }
# ui/presenters/save_error.rs: shown in place of the detail when another process holds the store lock.
storage-busy = eine andere laufende SceneDeck-Instanz speichert gerade dieselbe Datei; es wurde nichts geschrieben, versuche es erneut
events-resync-warning = OBS-Benachrichtigungen wurden verpasst. SceneDeck synchronisiert neu; der Ausgabeverlauf ist möglicherweise unvollständig.

## domain/audio.rs — AudioSourceScope::label()
audio-scope-global = Global
audio-scope-active = Szene
audio-scope-nested = Verschachtelt
audio-scope-group = Gruppe

## domain/graph.rs — EdgeStatus summary label/tooltip
edge-status-ok-label = OK
edge-status-warning-label = Warnung
edge-status-forbidden-label = Verboten
edge-status-ok-tooltip = Verbindungen, die der Graph-Richtlinie entsprechen
edge-status-warning-tooltip = Verbindungen außerhalb einer Positivliste
edge-status-forbidden-tooltip = Verbindungen, die durch die Graph-Richtlinie verboten sind

## domain/output.rs — OutputRunState::label(), OutputStatus::summary()
output-state-inactive = Inaktiv
output-state-starting = Wird gestartet
output-state-active = Aktiv
output-state-stopping = Wird gestoppt
output-state-reconnecting = Verbindung wird wiederhergestellt
output-state-paused = Pausiert
output-state-unknown = Unbekannt

## domain/role.rs — SceneRole::label()/description()
role-primary = Primär
role-secondary = Sekundär
role-module = Modul
role-raw = Roh
role-debug = Debug
role-archive = Archiv
role-unassigned = Nicht zugewiesen
role-primary-desc = Live umschaltbare Szene
role-secondary-desc = Gültige Szene, standardmäßig auf der Live-Seite ausgeblendet
role-module-desc = Wiederverwendbare verschachtelte Szene, nicht direkt umschaltbar
role-raw-desc = Szene zur Kapselung von Hardware oder Quellen
role-debug-desc = Temporäre Testszene
role-archive-desc = Für später aufbewahrt, auf der Live-Seite ausgeblendet

## domain/mixer.rs — MixerMode / MixerGrouping labels
mixer-mode-active = Aktiv
mixer-mode-selected = Ausgewählt
mixer-mode-pinned = Angeheftet
mixer-mode-active-desc = Folgt der Programmszene von OBS.
mixer-mode-selected-desc = Ausgewählte Szene prüfen, ohne OBS zu folgen.
mixer-mode-pinned-desc = Hält die ausgewählte Szene während des Betriebs stabil.
mixer-grouping-scope = Bereich
mixer-grouping-scene-path = Szenenpfad
mixer-grouping-none = Keine

## domain/diagnostic.rs — DiagnosticSeverity label/count
diag-label-info = Info
diag-label-warning = Warnungen
diag-label-error = Fehler
diag-count-info = { $count ->
    [one] { $count } Info-Eintrag
   *[other] { $count } Info-Einträge
}
diag-count-warning = { $count ->
    [one] { $count } Warnung
   *[other] { $count } Warnungen
}
diag-count-error = { $count ->
    [one] { $count } Fehler
   *[other] { $count } Fehler
}

## ui/pages/inventory.rs
inventory-no-role-assigned = Keine Rolle zugewiesen

## ui/presenters/diagnostics.rs — diagnostic message/suggestion templates
doctor-no-role = Diese Szene hat noch keine Rolle.
doctor-no-role-suggestion = Öffnen Sie das Inventar und weisen Sie eine Rolle zu.
doctor-stale-entry = SceneDeck hat gespeicherte Einstellungen für eine Szene, die es in OBS nicht mehr gibt.
doctor-stale-entry-suggestion = Entfernen Sie sie im Inventar unter „Szenen, die nicht mehr in OBS sind“.
doctor-protected-switchable = Die geschützte Szene hat die umschaltbare Rolle „{ $role }“.
doctor-protected-switchable-suggestion = Geschützte Szenen sind meist Bausteine; erwägen Sie Modul oder Roh.
doctor-cycle = Zirkulärer Szenenverweis zwischen „{ $parent }“ und „{ $child }“.
doctor-cycle-suggestion = Entfernen Sie die Schleife verschachtelter Szenen; OBS kann keine Zyklen darstellen.
doctor-edge-primary-debug = Eine Primärszene hängt von einer Debug-Szene ab. (→ „{ $child }“)
doctor-edge-primary-debug-suggestion = Entfernen Sie die Debug-Szene aus dem Live-Pfad, bevor Sie live gehen.
doctor-edge-primary-raw = Eine Primärszene kapselt direkt eine Roh-Quelle. (→ „{ $child }“)
doctor-edge-primary-raw-suggestion = Kapseln Sie die Roh-Quelle in einer Modul-Szene für Wiederverwendbarkeit und Übersichtlichkeit.
doctor-edge-module-primary = Ein Modul hängt von einer Primärszene ab und kehrt damit die Hierarchie um. (→ „{ $child }“)
doctor-edge-module-primary-suggestion = Module sollten Bausteine sein, keine Konsumenten von Primärszenen.
doctor-edge-raw-nests = Eine Roh-Szene verschachtelt eine andere Szene. (→ „{ $child }“)
doctor-edge-raw-nests-suggestion = Roh-Szenen sollten reine Quell-Wrapper ohne verschachtelte Szenen sein.
doctor-edge-forbidden = Die Szenenabhängigkeit ist durch die Graph-Richtlinie verboten. (→ „{ $child }“)
doctor-edge-outside-policy = Die Szenenabhängigkeit liegt außerhalb der konfigurierten Graph-Richtlinie. (→ „{ $child }“)
doctor-edge-adjust-suggestion = Ändern Sie die Verschachtelung dieser Szenen, oder ändern Sie die Graph-Regeln in der Szenen-Setup-Datei und importieren Sie sie erneut.

## controller/app_controller.rs
controller-not-connected = Nicht mit OBS verbunden
controller-output-journal-full = Zu viele OBS-Befehle warten noch auf eine Antwort; dieser Befehl wurde nicht gesendet
controller-command-capacity-full = Zu viele OBS-Befehle laufen noch; dieser Befehl wurde nicht gesendet

## controller/state.rs — Page titles and ObsStatus labels
page-live = Live
page-stats = Statistik
page-mixer = Mixer
page-graph = Graph
page-inventory = Inventar
page-doctor = Diagnose
page-settings = Einstellungen
obs-status-disconnected = Getrennt
obs-status-connecting = Verbindung wird hergestellt …
obs-status-connected = Verbunden
obs-status-error = Fehler

## presentation/config_notice.rs — config startup notices
config-first-launch = Noch keine gespeicherten Einstellungen. Standardwerte werden geladen.
config-read-failed = Einstellungen konnten nicht gelesen werden: { $detail }
config-parse-failed = Einstellungen konnten nicht verarbeitet werden: { $detail }

## graph.rs

graph-page-title = Szenenabhängigkeiten
graph-reset-tooltip = Graph-Layout zurücksetzen
graph-edge-summary-count = { $label } { $count }

## mixer.rs

## Page chrome / empty state
mixer-empty-title = Keine Mixer-Daten
mixer-empty-description = Mit OBS verbinden, um Szenen und Audioquellen zu laden.
mixer-scenes-loading-title = Szenen werden geladen
mixer-scenes-loading-description = Warten, bis OBS die Szenen dieser Sammlung meldet.
mixer-no-scenes-title = Keine Szenen
mixer-no-scenes-description = Diese OBS-Szenensammlung enthält keine Szenen. Erstellen Sie eine Szene in OBS, um ihr Audio zu mischen.
mixer-page-title = Mixer
mixer-controls-title = Mixer-Steuerung
mixer-summary-title = Aktuelle Mixer-Quelle

## Control rows (ComboRow / EntryRow titles+subtitles)
mixer-mode-row-title = Modus
mixer-mode-row-subtitle = Aktiv folgt OBS; Ausgewählt und Angeheftet halten die gewählte Szene stabil.
mixer-scene-row-title = Szene
mixer-scene-row-subtitle = Wird von den Modi Ausgewählt und Angeheftet verwendet.
mixer-scene-row-unset = Aktive OBS-Szene
mixer-grouping-row-title = Gruppieren nach
mixer-grouping-row-subtitle = Legt fest, wie die Audioquellen unten angeordnet werden.
mixer-search-row-title = Suche

## Scene-loading / no-scene placeholders
mixer-no-scene-title = Keine Szene ausgewählt
mixer-no-scene-description = Wählen Sie eine Szene aus, um deren Mixer-Audio zu laden.
mixer-loading-title = Mixer-Audio wird geladen
mixer-loading-description = Audioquellen für { $scene } werden geladen.

## Audio-source empty states
mixer-current-scene-fallback = Die aktuelle Szene
mixer-no-audio-sources-title = Keine Audioquellen
mixer-no-audio-sources-description = { $scene } hat keine passenden konfigurierten OBS-Audioquellen.
mixer-no-matching-title = Keine passenden Audioquellen
mixer-no-matching-description = Passen Sie den Suchfilter an, um verfügbare Audioquellen anzuzeigen.

## Group titles
mixer-group-all-sources = Alle Quellen
mixer-group-global-fallback = Global

## Error placeholder + retry
mixer-error-title = Mixer-Audio nicht verfügbar
mixer-error-description = Audioquellen für { $scene } konnten nicht geladen werden: { $message }
mixer-retry-button-label = Erneut versuchen
mixer-retry-button-tooltip = Laden des Mixer-Audios erneut versuchen

## Current-source summary row (source_summary / scene_target_summary)
mixer-summary-following-active = Folgt der aktiven OBS-Szene: { $scene }
mixer-summary-no-scene-selected = Keine Szene ausgewählt
mixer-summary-selected-scene = Ausgewählte Szene: { $scene }
mixer-summary-pinned-scene = Angeheftete Szene: { $scene }
mixer-summary-selected-fallback = Keine Szene ausgewählt; verwende aktive OBS-Szene: { $scene }
mixer-summary-pinned-selected-fallback = Keine Szene angeheftet; verwende ausgewählte Szene: { $scene }
mixer-summary-pinned-active-fallback = Keine angeheftete oder ausgewählte Szene; verwende aktive OBS-Szene: { $scene }

## doctor.rs — page chrome, summary row, and all-clear text for the Doctor
## page. Diagnostic finding messages themselves (`doctor-no-role`,
## `doctor-cycle*`, `doctor-edge-*`, etc.) already exist in
## src/ui/presenters/diagnostics.rs and are NOT redefined here.
doctor-page-title = Diagnose
doctor-summary-row-title = Diagnose
doctor-all-clear-title = Keine Probleme gefunden
doctor-all-clear-detail = Ihr Szenen-Setup besteht alle Prüfungen.

## inventory.rs — page chrome, group titles, YAML import/export UI, and
## status messages. Role names/descriptions themselves are NOT redefined
## here — they already exist in src/domain/role.rs (`role-*`,
## `role-*-desc`, `role-unassigned`) and are reused directly via
## SceneRole::label()/description()/unassigned_label(). The already-present
## `inventory-no-role-assigned` message is also left untouched.
inventory-empty-state-title = Keine Szenen
inventory-empty-state-description = Mit OBS verbinden, um die Szenenliste zu laden.
inventory-scenes-group-title = OBS-Szenen
inventory-scenes-group-description = Weisen Sie Rollen zu, um zu steuern, welche Szenen auf der Live-Seite erscheinen.
inventory-stale-group-title = Szenen, die nicht mehr in OBS sind
inventory-stale-group-description = SceneDeck hat Einstellungen für diese Szenen gespeichert, aber OBS hat sie nicht mehr, oder eine umbenannte Szene verwendet ihren Namen bereits. Die Einstellungen werden nicht angewendet. Entfernen Sie die, die Sie nicht mehr brauchen.
inventory-remove-stale-tooltip = Gespeicherte Einstellungen entfernen
inventory-yaml-row-title = Szenen-Setup-Datei (YAML)
inventory-yaml-row-subtitle = Szenenrollen, Tags, Schutzkennzeichen und Graph-Regeln exportieren oder importieren.
inventory-yaml-filter-name = YAML-Dateien
inventory-accent-clear-tooltip = Akzentfarbe der Szene entfernen
inventory-drag-tooltip = Ziehen, um die Szene neu anzuordnen
inventory-accent-dialog-title = Akzentfarbe der Szene
inventory-accent-choose-tooltip = Akzentfarbe der Szene wählen

# Shared between the row's Export button, the export FileChooserNative's
# accept label, and (for Cancel) both the export and import dialogs.
inventory-export-button-label = Exportieren
inventory-export-tooltip = Szenen-Setup als YAML-Datei exportieren
inventory-import-button-label = Importieren
inventory-import-tooltip = Szenen-Setup aus einer YAML-Datei importieren
inventory-dialog-cancel-label = Abbrechen

inventory-export-dialog-title = Szenen-Setup exportieren
inventory-export-success = Szenen-Setup nach { $path } exportiert.
inventory-export-error = Export fehlgeschlagen. Prüfen Sie, ob Sie in den gewählten Ordner schreiben dürfen, und versuchen Sie es dann erneut. Details: { $error }
inventory-export-no-file = Export fehlgeschlagen: Es wurde keine Datei ausgewählt.

inventory-import-dialog-title = Szenen-Setup importieren
inventory-import-error = Import fehlgeschlagen. Prüfen Sie, ob die Datei ein Szenen-Setup-Export aus SceneDeck ist, und versuchen Sie es dann erneut. Details: { $error }
inventory-import-no-file = Import fehlgeschlagen: Es wurde keine Datei ausgewählt.

## window.rs

window-stream-live-tooltip = Live-Stream aktiv
window-about-tooltip = Über SceneDeck
window-refresh-tooltip = Aktuelle Seite aktualisieren

window-status-connecting = Verbindung zu OBS wird hergestellt …
window-connect-btn-connecting = Verbindung wird hergestellt …
window-status-connected = Verbunden — OBS { $version }
window-connect-btn-disconnect = Trennen
window-status-disconnected = Getrennt
window-connect-btn-connect = Mit OBS verbinden
window-live-disconnected-hint = Mit OBS verbinden, um die Live-Steuerung zu nutzen
window-current-scene = Aktuelle Szene: { $scene }
window-status-error = Fehler: { $error }
window-connect-btn-retry = Erneut versuchen
window-obs-connection-failed = OBS-Verbindung fehlgeschlagen
window-toast-obs-error = OBS-Fehler: { $error }

window-output-kind-stream = Stream
window-output-kind-record = Aufnahme

window-sidebar-start-stream = Stream starten
window-sidebar-stop-stream = Stream stoppen
window-sidebar-start-recording = Aufnahme starten
window-sidebar-stop-recording = Aufnahme stoppen

window-selector-profile-label = Profil
window-selector-profile-tooltip = OBS-Profil wechseln
window-selector-collection-label = Sammlung
window-selector-collection-tooltip = OBS-Szenensammlung wechseln

## live.rs

live-start-stream-label = Stream starten
live-stop-stream-label = Stream stoppen
live-audio-section-label = Audio
live-disconnected-title = Mit OBS verbinden, um die Live-Steuerung zu nutzen
live-disconnected-detail = Verwenden Sie die Verbindungssteuerung am unteren Rand der Seitenleiste.
live-button-working = Wird verarbeitet …
live-output-label = { $kind }: { $state }
live-output-label-with-elapsed = { $kind }: { $state } · { $elapsed }
live-scenes-no-primary-hint = Keine Szenen mit der Rolle Primär gefunden. Weisen Sie Rollen im Inventar zu.
live-audio-empty-hint = Keine Audioeingänge konfiguriert.
live-cancel-button-label = Abbrechen
live-start-stream-confirm-heading = Stream starten?
live-start-stream-confirm-body = OBS beginnt mit dem Senden des Live-Streams.
live-stop-stream-confirm-heading = Stream stoppen?
live-stop-stream-confirm-body = OBS beendet das Senden des Live-Streams.
live-start-recording-confirm-heading = Aufnahme starten?
live-start-recording-confirm-body = OBS startet eine neue Aufnahme.
live-start-recording-confirm-label = Aufnahme starten
live-stop-recording-confirm-heading = Aufnahme stoppen?
live-stop-recording-confirm-body = OBS stoppt die aktuelle Aufnahme.
live-stop-recording-confirm-label = Aufnahme stoppen

## audio_card.rs
audio-card-mute-tooltip = Eingang stummschalten
audio-card-source-path-tooltip = { $scope }: { $path }
audio-card-fader-tooltip = Lautstärkeregler
audio-card-lock-tooltip = Lautstärkeregler sperren
audio-card-fine-plus-tooltip = +1 dB
audio-card-fine-reset-tooltip = Auf 0,0 dB zurücksetzen
audio-card-fine-minus-tooltip = -1 dB
audio-card-meter-tooltip-title = Aussteuerungsanzeige: { $channels }
audio-card-meter-tooltip-zones = Grün unter -20 dB · Gelb bis -9 dB · Rot darüber, nahe der Übersteuerung
audio-card-meter-tooltip-indicators = Balken: Spitzenpegel mit Abfall · Linie: lauteste Spitze in 20 s · Punkt: Lautheit · Fuß: Pegel vom Gerät
audio-card-meter-tooltip-waiting = Aussteuerungsanzeige: warte auf OBS-Pegel

## icon.rs
icon-none = Kein Symbol
icon-camera = Kamera
icon-desktop = Desktop
icon-game = Spiel
icon-film = Film
icon-images = Bilder
icon-television = Fernsehen
icon-browser = Browser
icon-terminal = Terminal
icon-code = Code
icon-chat = Chat
icon-guests = Gäste
icon-star = Stern
icon-alert = Hinweis
icon-break = Pause
icon-countdown = Countdown
icon-start = Start
icon-pause = Anhalten
icon-stop = Stopp
icon-settings = Einstellungen
icon-layers = Ebenen
icon-microphone = Mikrofon
icon-headset = Headset
icon-headphones = Kopfhörer
icon-speaker = Lautsprecher
icon-volume = Lautstärke
icon-music = Musik
icon-instrument = Instrument
icon-radio = Radio
icon-call = Anruf
icon-waveform = Wellenform
inventory-scene-icon-tooltip = Symbol für diese Szene wählen
mixer-input-icon-tooltip = Symbol für diese Audioquelle wählen

## meter.rs
audio-meter-channel-mono = Mono
audio-meter-channel-left = Links
audio-meter-channel-right = Rechts
audio-meter-channel-front-left = Vorne links
audio-meter-channel-front-right = Vorne rechts
audio-meter-channel-front-center = Vorne Mitte
audio-meter-channel-lfe = LFE
audio-meter-channel-rear-left = Hinten links
audio-meter-channel-rear-right = Hinten rechts
audio-meter-channel-side-left = Seite links
audio-meter-channel-side-right = Seite rechts
audio-meter-channel-numbered = Kanal { $index }

## hotkey.rs
hotkey-modifier-ctrl = Strg+
hotkey-modifier-alt = Alt+
hotkey-modifier-shift = Umschalt+
hotkey-modifier-super = Super+
hotkey-modifier-ctrl-alt = Strg+Alt+
hotkey-modifier-ctrl-shift = Strg+Umschalt+
hotkey-style-plain = Nur Ziffer
hotkey-style-ctrl = Strg + Ziffer
hotkey-style-alt = Alt + Ziffer
hotkey-style-shift = Umschalt + Ziffer
hotkey-style-super = Super + Ziffer
hotkey-style-ctrl-alt = Strg+Alt + Ziffer
hotkey-style-ctrl-shift = Strg+Umschalt + Ziffer
hotkey-style-leader = Leader-Taste, dann Ziffer
hotkey-leader-space = Leertaste
hotkey-leader-comma = Komma
hotkey-leader-semicolon = Semikolon
hotkey-leader-backslash = Backslash
hotkey-leader-grave = Backtick
hotkey-shortcut-leader = { $leader } dann { $digit }
hotkey-hint-plain = 1 … 0 drücken
hotkey-hint-modifier = { $modifier }1 … 0 drücken
hotkey-hint-leader = { $leader } drücken, dann 1 … 0
hotkey-hint-leader-armed = Leader aktiv — 1 … 0 drücken
hotkey-hint-empty-slot = Keine Szene auf Platz { $slot }

## scene_card.rs
scene-card-tooltip = { $status } ({ $role })
scene-card-tooltip-with-hotkey = { $status } ({ $role }) · { $hotkey }
scene-card-role-suffix = { $role }-Szene
scene-card-tooltip-ready = Zu dieser Szene wechseln

## status_bar.rs
status-bar-stream-inactive = Stream: Inaktiv
status-bar-record-inactive = Aufnahme: Inaktiv
status-bar-fps-placeholder = FPS —
status-bar-cpu-placeholder = CPU —
status-bar-bitrate-placeholder = Bitrate —
status-bar-fps = FPS { $value }
status-bar-cpu = CPU { $value } %
status-bar-bitrate = Bitrate { $value } kbps
status-bar-dropped = { $count } verworfen
status-bar-dropped-placeholder = Verworfen —

## settings.rs

settings-page-title = Einstellungen
settings-appearance-title = Erscheinungsbild
settings-appearance-description = GNOME-Anwendungen sollten standardmäßig dem Systemstil folgen.
settings-theme-mode-system = System
settings-theme-mode-light = Hell
settings-theme-mode-dark = Dunkel
settings-color-scheme-title = Farbschema
settings-color-scheme-subtitle = Der Systemeinstellung folgen oder Hell/Dunkel erzwingen
settings-motion-title = Bewegung
settings-motion-subtitle = Wie stark die Oberfläche animiert wird. Live-Anzeigen bleiben auf jeder Stufe lesbar.
settings-motion-full = Vollständig
settings-motion-reduced = Reduziert
settings-motion-off = Aus
settings-theme-title = Thema
settings-theme-status-title = Themenstatus
settings-theme-status-initial = Thema geladen.
settings-failed-to-save = Speichern fehlgeschlagen: { $err }
settings-custom-css-title = Benutzerdefiniertes CSS
settings-custom-css-subtitle = Separate CSS-Dateien für den hellen und dunklen Modus laden
settings-custom-light-css-title = Pfad für benutzerdefiniertes helles CSS
settings-custom-dark-css-title = Pfad für benutzerdefiniertes dunkles CSS
settings-reload-css-title = Benutzerdefiniertes CSS neu laden
settings-reload-css-subtitle = Das gewählte Thema und die passende helle/dunkle CSS-Datei erneut anwenden.
settings-reload-button = Neu laden
settings-language-title = Sprache
settings-language-description = Änderungen werden nach einem Neustart von SceneDeck wirksam.
settings-display-language-title = Anzeigesprache
settings-display-language-subtitle = Wählen Sie eine Sprache oder folgen Sie der Systemsprache.
language-system-default = Systemstandard
settings-language-status-title = Sprachstatus
settings-language-status-initial = Neu starten, um eine geänderte Sprache anzuwenden.
settings-language-saved = Sprache gespeichert. Starten Sie SceneDeck neu, um sie anzuwenden.
settings-obs-connection-title = OBS-Verbindung
settings-host-title = Host
settings-port-title = Port
settings-password-title = Passwort (optional)
settings-obs-status-title = OBS-Status
settings-saved = Einstellungen gespeichert.
settings-password-saved = Passwort im Schlüsselbund gespeichert.
settings-password-local = Kein Secret Service läuft. Gespeicherte Passwörter liegen in einer privaten lokalen Datei, unverschlüsselt.
settings-keyring-error = Schlüsselbund-Fehler: { $err }
settings-output-safety-title = Ausgabesicherheit
settings-output-safety-description = Optionale Bestätigungen für kritische Stream- und Aufnahmeaktionen.
settings-confirm-start-stream-title = Stream-Start bestätigen
settings-confirm-start-stream-subtitle = Vor dem Start des Live-Streams nachfragen.
settings-confirm-stop-stream-title = Stream-Stopp bestätigen
settings-confirm-stop-stream-subtitle = Vor dem Stoppen des Live-Streams nachfragen.
settings-confirm-start-recording-title = Aufnahmestart bestätigen
settings-confirm-start-recording-subtitle = Vor dem Start einer Aufnahme nachfragen.
settings-confirm-stop-recording-title = Aufnahmestopp bestätigen
settings-confirm-stop-recording-subtitle = Vor dem Stoppen einer Aufnahme nachfragen.
settings-hotkeys-title = Szenen-Tastenkürzel
settings-hotkeys-description = Live-Szenen über die Tastatur wechseln. Die Platznummern folgen der in der Inventur festgelegten Szenenreihenfolge.
settings-hotkeys-enabled-title = Szenen-Tastenkürzel aktivieren
settings-hotkeys-enabled-subtitle = Zifferntasten wechseln die Szenenkarten der Live-Seite in Kartenreihenfolge.
settings-hotkeys-style-title = Tastenkombination
settings-hotkeys-style-subtitle = Welche Tasten eine Szene wechseln. Reine Ziffern pausieren, solange ein Textfeld den Fokus hat.
settings-hotkeys-leader-title = Leader-Taste
settings-hotkeys-leader-subtitle = Erste Taste des zweistufigen Kürzels, nach Vim-Art.
settings-hotkeys-timeout-title = Leader-Zeitfenster
settings-hotkeys-timeout-subtitle = Wie lange der Leader auf seine Ziffer wartet, in Millisekunden.
settings-hotkeys-preview-title = Aktuelle Belegung
settings-hotkeys-preview-subtitle = { $count ->
    [one] { $first } wechselt die erste Szene auf Live.
   *[other] { $first } … { $last } wechseln die ersten { $count } Szenen auf Live.
}
settings-hotkeys-preview-disabled = Szenen-Tastenkürzel sind ausgeschaltet.
settings-obs-not-connected = Nicht mit OBS verbunden.
settings-obs-connecting = Verbindung zu OBS wird hergestellt …
settings-obs-connected = Verbunden — OBS { $version }
settings-obs-error = Fehler: { $err }
settings-theme-loaded = { $theme } geladen ({ $variant }).
settings-theme-loaded-with-warnings = Thema mit Warnungen geladen.
theme-variant-light = Hell
theme-variant-dark = Dunkel

## theme.rs

theme-adwaita-default-name = Adwaita Standard
theme-adwaita-default-desc = Neutrales Erscheinungsbild nach GNOME-Standard.
theme-scenedeck-dark-name = SceneDeck Dunkel
theme-scenedeck-dark-desc = Ein zurückhaltendes dunkles Konsolen-Thema für den Live-Betrieb.
theme-scenedeck-light-name = SceneDeck Hell
theme-scenedeck-light-desc = Ein klares helles Konsolen-Thema mit dezentem Kontrast.
theme-obs-name = OBS
theme-obs-desc = Der Standard-Look von OBS Studio, in libadwaita umgesetzt.
theme-obsidian-name = Obsidian
theme-obsidian-desc = Gut lesbare Graphit-Oberflächen mit kühlen Akzenten.
theme-nord-name = Nord
theme-nord-desc = Kühle blaugraue Oberflächen mit frostigen Akzenten.
theme-dracula-inspired-name = Dracula-inspiriert
theme-dracula-inspired-desc = Eine dunkle, ausdrucksstarke Palette mit eigenem CSS.
theme-solarized-dark-name = Solarized Dunkel
theme-solarized-dark-desc = Blendarmer Kontrast mit türkisen und bernsteinfarbenen Akzenten.
theme-high-contrast-name = Hoher Kontrast
theme-high-contrast-desc = Stärkere Umrandungen und Kontrast für kritische Bedienelemente.
theme-stream-red-name = Stream-Rot
theme-stream-red-desc = Broadcast-orientierte rote Akzente für Live-Zustände.
theme-studio-purple-name = Studio-Violett
theme-studio-purple-desc = Dezente violette Akzente, ohne die Oberflächen zu dominieren.
theme-ubuntu-violet-name = Ubuntu-Violett
theme-ubuntu-violet-desc = Von Ubuntu inspirierte violette Oberflächen mit warmem Live-Akzent.
theme-custom-css-read-failed = Benutzerdefiniertes CSS konnte nicht aus { $path } gelesen werden: { $err }
theme-custom-css-no-matching-file = Benutzerdefiniertes CSS ist aktiviert, aber es ist keine passende helle/dunkle Datei festgelegt.
theme-custom-css-path-not-absolute = Pfade zu benutzerdefiniertem CSS müssen absolut sein. Geben Sie in den Einstellungen den vollständigen Pfad ab / ein.
theme-css-no-display = { $label } wurde nicht geladen, da kein GTK-Display verfügbar ist.
theme-css-parse-error = { $label } CSS-Parsingfehler: { $message }
## stats.rs — live streaming telemetry
stats-page-title = Stream-Statistik
stats-page-subtitle = Live-Telemetrie, die bei bestehender Verbindung einmal pro Sekunde von OBS abgefragt wird.
stats-gauge-fps = FPS
stats-gauge-frame-time = Bildzeit (ms)
stats-gauge-dropped = Verworfene Bilder
stats-gauge-congestion = Auslastung
stats-chart-fps = Bilder pro Sekunde
stats-chart-frame-time = Durchschnittliche Renderzeit pro Bild (ms)
stats-chart-output-skipped = Übersprungene Ausgabebilder pro Messung
stats-chart-render-skipped = Verpasste Renderbilder pro Messung
stats-card-render-frames = Verpasste Renderbilder
stats-card-output-frames = Übersprungene Ausgabebilder
stats-card-stream-frames = Verworfene Stream-Bilder
stats-card-frame-time = Durchschnittliche Renderzeit pro Bild
stats-card-cpu = OBS-CPU-Auslastung
stats-card-memory = OBS-Speichernutzung
stats-card-bitrate = Stream-Bitrate
stats-value-placeholder = —
stats-value-frames = { $skipped } von { $total } ({ $percent } %)
stats-value-ms = { $value } ms
stats-value-percent = { $value } %
stats-value-mb = { $value } MB
stats-value-kbps = { $value } kbit/s

## Help, Onboarding und ergänzende Statusmeldungen
page-help = Hilfe
config-parse-failed-backed-up = Einstellungen konnten nicht gelesen werden: { $detail } — die Datei wurde unter { $path } gesichert und die Standardwerte wurden geladen.
config-newer-version = Die Einstellungen wurden von einer neueren SceneDeck-Version gespeichert (Einstellungsversion { $version }). Sie wurden geladen, Änderungen werden aber nicht gespeichert, damit die neueren Einstellungen erhalten bleiben.
config-symlinked = config.json ist ein symbolischer Link. SceneDeck folgt keinen symbolischen Links, daher wurden die Standardwerte geladen und Änderungen werden nicht gespeichert. Damit Einstellungen gespeichert werden, muss der Link durch eine normale Datei ersetzt werden.
registry-startup-failed = Die gespeicherte Szenen-Organisation konnte nicht gelesen werden: { $detail } — es werden Standardwerte angezeigt und die Datei bleibt unverändert.
app-startup-reader-failed = das Lesen der gespeicherten Dateien wurde unerwartet abgebrochen
stats-popout-button = Statistik in einem separaten Fenster öffnen

help-page-title = Hilfe & Einführung
help-hero-title = Willkommen bei SceneDeck
help-hero-description = Eine native Linux-Steueroberfläche für OBS Studio. Dieser Leitfaden führt durch die erste Verbindung, zeigt, wie auf der Live-Seite nur die tatsächlich geschalteten Szenen erscheinen, und erklärt jede Seite der Seitenleiste. Klappen Sie ein Thema auf, um es zu lesen.
help-expand-hint = Klicken Sie auf ein Thema, um es aufzuklappen.
help-open-settings = Einstellungen öffnen
help-open-inventory = Inventar öffnen
help-open-doctor = Doctor öffnen
help-open-live = Live öffnen
help-open-mixer = Mixer öffnen
help-open-graph = Graph öffnen
help-open-stats = Statistik öffnen

help-group-start-title = Erste Schritte
help-group-start-description = Der kürzeste Weg von der Neuinstallation zum ersten Szenenwechsel.
help-quickstart-title = In fünf Schritten zum ersten Szenenwechsel
help-quickstart-subtitle = Führen Sie diese Schritte beim ersten Mal der Reihe nach aus
help-quickstart-body =
    1. Öffnen Sie in OBS Studio Werkzeuge → WebSocket-Servereinstellungen und aktivieren Sie „WebSocket-Server aktivieren“. Lassen Sie OBS laufen.
    2. Klicken Sie im selben OBS-Dialog auf „Verbindungsinformationen anzeigen“ und notieren Sie Serverport (standardmäßig 4455) und Serverpasswort.
    3. Öffnen Sie in SceneDeck die Einstellungen und tragen Sie Host, Port und Passwort ein. Der Host bleibt 127.0.0.1, wenn OBS auf demselben Computer läuft.
    4. Klicken Sie unten in der Seitenleiste auf Verbinden. Die Statuszeile darüber wird grün und zeigt „Verbunden“.
    5. Öffnen Sie das Inventar und weisen Sie den Szenen, die Sie während einer Sendung schalten möchten, die Rolle „Primär“ zu. Genau diese Szenen werden als Karten auf der Live-Seite angezeigt.

help-concepts-title = Wie SceneDeck Ihren Aufbau versteht
help-concepts-subtitle = Rollen, gespeicherte Organisation und was OBS nie verändert
help-concepts-body =
    Gespeicherte Verbindungen haben getrennte Zugangsdaten. Jede Verbindung, jeder Endpunkt und jede Szenensammlung hat einen eigenen Show-Arbeitsbereich.
    Rollen, Tags, Favoriten, Reihenfolge, Farben, Symbole und benannte Deckansichten sind lokale Einstellungen; sie verändern keine OBS-Szenen. Suche und gespeicherte Ansichten ändern keine expliziten Aktionsbindungen.
    Bekannte Szenen-UUIDs erhalten Metadaten bei Umbenennungen. Ein Ersatz mit anderer UUID übernimmt diese Identität nicht.

help-group-connect-title = Verbindung mit OBS
help-group-connect-description = Auf diesem Computer oder quer durch den Raum.
help-connect-local-title = Verbindung mit OBS auf diesem Computer
help-connect-local-subtitle = Der Standardfall — Host 127.0.0.1, Port 4455
help-connect-local-body =
    127.0.0.1 ist die Adresse, über die ein Computer mit sich selbst spricht. Sie ist daher der richtige Host, wenn OBS und SceneDeck nebeneinander laufen.
    Der Port muss dem Serverport in den WebSocket-Servereinstellungen von OBS entsprechen. OBS verwendet 4455, sofern Sie ihn nicht geändert haben.
    Wenn in OBS „Authentifizierung aktivieren“ gewählt ist, fügen Sie das Passwort unter Einstellungen → Passwort ein. SceneDeck speichert es im Secret Service des Desktops (GNOME Keyring oder KWallet), wenn dieser Dienst läuft, niemals in config.json. Wenn kein Secret Service starten kann, bleibt das Passwort optional und eine Kopie liegt in einer privaten lokalen Datei. Diese Datei ist nicht verschlüsselt.
    Klicken Sie in der Seitenleiste auf Verbinden oder drücken Sie jederzeit Strg+R, um die Verbindung erneut herzustellen.

help-connect-remote-title = Verbindung mit OBS auf einem anderen Computer
help-connect-remote-subtitle = Streaming-PC in der Ecke, Steuerung vom Laptop
help-connect-remote-body =
    Dies ist der Aufbau mit zwei Computern: OBS läuft auf dem Aufnahme- und Kodierrechner, SceneDeck auf dem Computer vor Ihnen. Beide müssen sich im selben Netzwerk befinden.
    Aktivieren Sie auf dem OBS-Computer unter Werkzeuge → WebSocket-Servereinstellungen den WebSocket-Server und die Authentifizierung und legen Sie ein Passwort fest. Lassen Sie die Authentifizierung nicht ausgeschaltet — sonst könnte jeder im Netzwerk, der den Port erreicht, Ihren Stream starten oder stoppen.
    Ermitteln Sie die Adresse des OBS-Computers auf diesem Gerät. Führen Sie unter Linux `ip addr` aus und suchen Sie eine Adresse wie 192.168.1.42; führen Sie unter Windows `ipconfig` aus und lesen Sie die IPv4-Adresse; unter macOS steht sie in Systemeinstellungen → Netzwerk. Gemeint ist die Adresse des Computers, nicht von OBS.
    Geben Sie den Port in der Firewall des OBS-Computers frei. Unter Linux mit ufw lautet der Befehl `sudo ufw allow 4455/tcp`; unter Windows erlauben Sie OBS in der Windows-Defender-Firewall für private Netzwerke.
    Tragen Sie in den SceneDeck-Einstellungen diese Adresse als Host ein (zum Beispiel 192.168.1.42), belassen Sie den Port bei 4455 und fügen Sie das Passwort ein. Klicken Sie auf Verbinden.
    Verwenden Sie für den OBS-Computer möglichst eine Kabelverbindung. Szenenwechsel funktionieren auch über WLAN, aber ein verlorenes Paket verzögert den Schnitt.
    Ein Tipp, der eine Sendung retten kann: Reservieren Sie in den DHCP-Einstellungen Ihres Routers eine feste Adresse für den OBS-Computer, damit der gespeicherte Host auch nach einem Neustart funktioniert.

help-connect-share-title = Einem Co-Host oder Moderator die Steuerung überlassen
help-connect-share-subtitle = Ein zweites SceneDeck für denselben Aufbau
help-connect-share-body =
    Der WebSocket-Server von OBS akzeptiert mehrere Clients gleichzeitig. Eine zweite Person kann daher auf einem zweiten Computer ihr eigenes SceneDeck mit demselben Aufbau verbinden — genau wie im vorherigen Thema, nur zweimal.
    Es gibt keine persönlichen Anmeldungen: Wer Host, Port und Passwort in den Einstellungen hat, besitzt dieselbe Kontrolle wie Sie, einschließlich Starten und Stoppen des Streams. Geben Sie diese Daten nur jemandem, dem Sie auch Ihre OBS-Sitzung anvertrauen würden.
    Begrenzen Sie zunächst die Ansicht. Rollen und ausgeblendete Szenen liegen im lokalen Inventar, nicht in OBS. Richten Sie diese auf Ihrem Computer ein, exportieren Sie die Szenen-Setup-Datei im Inventar und lassen Sie Ihre Mitwirkenden sie importieren, statt mit einer vollständigen ungefilterten Szenenliste zu beginnen.
    Leiten Sie den WebSocket-Port nicht ins Internet weiter. Verbinden Sie beide Geräte über dasselbe VPN oder Tailscale-Netzwerk oder tunneln Sie die Verbindung über SSH und tragen Sie die Tunneladresse als Host ein.
    Alle verbundenen Personen sehen denselben Live-Zustand — ein Szenenwechsel oder eine Reglerbewegung auf einer Seite erscheint sofort auch auf der anderen, als säßen beide an derselben Tastatur.

help-connect-trouble-title = Wenn Verbinden nicht funktioniert
help-connect-trouble-subtitle = Lesen Sie den Fehler und prüfen Sie dann diese Liste
help-connect-trouble-body =
    „Verbindung abgelehnt“ bedeutet fast immer, dass der WebSocket-Server in OBS nicht aktiviert ist oder der Port nicht übereinstimmt. Prüfen Sie beides unter Werkzeuge → WebSocket-Servereinstellungen.
    Wenn eine Verbindung hängen bleibt und dann abläuft, verwirft meist eine Firewall den Datenverkehr oder die Hostadresse gehört zu einem anderen Computer als gedacht.
    „Authentifizierung fehlgeschlagen“ bedeutet, dass das Passwort falsch ist. Geben Sie es in den Einstellungen erneut ein; das Feld ist nur zum Schreiben gedacht und sieht daher leer aus, selbst wenn ein Passwort gespeichert ist.
    Zeigt der Status in der Seitenleiste gar nichts an? Prüfen Sie, ob OBS wirklich läuft und nicht durch einen eigenen modalen Dialog blockiert ist.
    SceneDeck verbindet sich nach einem Abbruch automatisch erneut; mit Strg+R starten Sie den Versuch sofort.

help-group-scenes-title = Szenen ordnen
help-group-scenes-description = Die Live-Seite sollte nur das zeigen, worauf Sie tatsächlich schalten.
help-scenes-hide-title = Szenen ausblenden, auf die Sie nie schalten
help-scenes-hide-subtitle = Die wichtigste erste Einrichtung
help-scenes-hide-body =
    In einem gewachsenen OBS-Aufbau sammeln sich Szenen, die nur in andere Szenen eingebettet werden, oder die für einen einzelnen Test erstellt und nie gelöscht wurden. Auf einer Live-Steueroberfläche können sie zu einem falschen Schnitt führen.
    SceneDeck zeigt eine Live-Karte nur für Szenen mit der Rolle Primär. Alle anderen Rollen sind auf Live ausgeblendet. Eine Szene auszublenden bedeutet daher einfach, ihr eine andere Rolle als Primär zu geben.
    Öffnen Sie das Inventar. Jede OBS-Szene erhält eine Zeile mit einer Rollenauswahl auf der rechten Seite.
    Weisen Sie den wenigen Szenen, auf die Sie tatsächlich schalten, Primär zu. Alles andere erhält eine dieser Rollen: Sekundär (eine echte Szene, die manchmal gebraucht wird, aber nicht auf Live erscheinen soll), Modul (eine Einblendung oder Bauchbinde, die nur in andere Szenen eingebettet wird), Roh (eine reine Kamera- oder Aufnahmehülle), Debug (eine Testszene) oder Archiv (für später aufbewahrt und aus dem Weg).
    Szenen ohne zugewiesene Rolle bleiben ebenfalls von Live fern; Nicht zugewiesen blendet sie also auch aus. Eine bewusste Zuweisung ist dennoch besser: Doctor meldet nicht zugewiesene Szenen, damit neue auffallen.
    Die Änderung wirkt sofort — kehren Sie zu Live zurück und die Karte ist verschwunden. In OBS wurde nichts verändert.

help-scenes-order-title = Reihenfolge, Farben und Symbole
help-scenes-order-subtitle = Die richtige Karte unübersehbar machen
help-scenes-order-body =
    Ziehen Sie eine Szene am Griff links in ihrer Inventarzeile, um die Reihenfolge festzulegen. Die Live-Karten und Ziffernkürzel folgen dieser Reihenfolge; die Karte für Taste 1 steht also ganz oben.
    Die Akzentfarbe färbt die Live-Karte der Szene ein. Verwenden Sie eine kräftige Farbe für Szenen mit Folgen — etwa „Wir sind live“ oder eine Sponsorenbotschaft — damit Ihr Blick sofort dorthin fällt.
    Über die Symbolauswahl links in jeder Zeile erhält die Live-Karte ein Symbol. Es stehen dreißig Symbole sowie „Kein Symbol“ zum Entfernen zur Verfügung.
    Reihenfolge, Farben und Symbole werden in SceneDeck gespeichert, nicht in OBS.

help-scenes-registry-title = Einrichtung sichern und übertragen
help-scenes-registry-subtitle = Die Zeile „Szenen-Setup-Datei“ im Inventar
help-scenes-registry-body =
    Inventar exportiert den gewählten Arbeitsbereich der Sendung als Szenen-Setup-Datei (YAML), einschließlich Deckansichten, Aktionen, Vorabprüfungen und Audiovorgaben. Import ersetzt nur die Organisation dieses Arbeitsbereichs, keine anderen Arbeitsbereiche oder OBS-Zugangsdaten.
    Importierte Bindungen und Schnellaktionen sind zunächst deaktiviert. Prüfen Sie die Identitäten vor dem Aktivieren. Bekannte UUIDs folgen Umbenennungen; derselbe Name mit anderer UUID ist ein anderes Ziel. Einstellungen für Szenen, die nicht mehr in OBS sind, lassen sich im Inventar entfernen.

help-group-operate-title = Eine Sendung durchführen
help-group-operate-description = Die Seiten, die Sie während eines Streams tatsächlich verwenden.
help-live-title = Die Live-Seite
help-live-subtitle = Szenenwand, Studio, Audio und Ausgaben
help-live-body =
    Live ist eine Szenenwand. Szenenvorschaubilder in den Einstellungen ergänzt abgedunkelte Bilder und größere Karten; ohne Vorschaubilder erscheinen kompakte Kacheln.
    Im Direktmodus wechseln Karten und Tastenkürzel das Programm. Der Studio-Schalter in der Titelleiste folgt OBS: Karten wählen dann die Vorschau, und Übernehmen schaltet sie ins Programm. Übergang und unterstützte Dauer erscheinen nur im Studio-Modus.
    Erweitern Sie die Audioleiste unter den Szenen für weitere Regler oder öffnen Sie Mixer. Stream, Aufnahme, Replay-Puffer und virtuelle Kamera teilen sich eine Ausgabeleiste.
    Quellen in der Titelleiste öffnet Sichtbarkeit und detaillierte Quelleinstellungen. Das Prüfen einer Szene dort wechselt nie das Programm.
    Keine Karten nach dem Verbinden? Weisen Sie den gewünschten Szenen in Inventar die Rolle Primär zu.

help-hotkeys-title = Szenen über die Tastatur wechseln
help-hotkeys-subtitle = Standardmäßig Strg+1 … Strg+0, frei konfigurierbar
help-hotkeys-body =
    Die ersten zehn schaltbaren Szenen in der gespeicherten Inventarreihenfolge erhalten die Ziffern 1–9 und danach 0. Jede sichtbare Karte zeigt ihre zugewiesene Ziffer; der Szenenhinweis nennt die eingestellte Tastenkombination.
    Suche, gespeicherte Decks und Favoriten am Anfang ändern die Nummerierung nicht. Ein Kurzbefehl kann eine ausgefilterte Szene aktivieren. Das Umsortieren des ungefilterten Inventars ändert die Zuordnung.
    Unter Einstellungen → Szenen-Tastenkürzel wählen Sie, wie die Ziffer gedrückt wird. Eine Modifikatortaste plus Ziffer (standardmäßig Strg) kann beim Tippen nicht versehentlich auslösen. Eine einzelne Ziffer ist am schnellsten. Der Leader-Stil funktioniert wie in Vim: Leader-Taste drücken, loslassen und dann die Ziffer drücken; währenddessen zeigt der Text „Leader bereit“.
    Szenen-Kurzbefehle wirken nur auf Live und pausieren, solange ein Textfeld den Fokus hat. Eine Ziffer ohne zugewiesene Szene meldet einen leeren Platz, ohne etwas umzuschalten.

help-audio-title = Audio: Mixer-Seite und Pegelanzeigen
help-audio-subtitle = Was die farbigen Balken bedeuten
help-audio-body =
    Die kompakte Audioleiste auf Live lässt sich für schnelle Anpassungen erweitern; Mixer bietet vollständige Fader. Globale OBS-Audiogeräte kommen zuerst, danach Audioquellen der aktuellen Szene einschließlich verschachtelter Szenen und Gruppen.
    Der Mixer-Modus bestimmt, welche Szene Sie hören und sehen. Aktiv folgt der OBS-Programmszene. Ausgewählt lädt eine Szene und bleibt dort. Angeheftet hält eine gewählte Szene als festes Ziel, während OBS weiterschaltet.
    Die Anzeige neben jedem Regler reicht von −60 dB unten bis 0 dB oben und verwendet die OBS-Grenzwerte: Grün unter −20 dB für Musik und Hintergrund, Gelb von −20 bis −9 dB für Sprache, Rot über −9 dB, wo Übersteuerung beginnt. Nichts sollte dauerhaft im roten Bereich liegen.
    Eine Spalte steht für eine Monoquelle, zwei für Stereo — links, dann rechts. Bewegt sich nur die linke Spalte, hört die Hälfte Ihres Publikums von dieser Quelle nichts.
    Die Linie über der Füllung zeigt den lautesten Spitzenwert der letzten zwanzig Sekunden und macht eine übersehene Übersteuerung schnell sichtbar. Das Quadrat ganz unten zeigt den Pegel, der vor dem Regler vom Gerät eintrifft — ist er zu hoch, hilft keine Reglerbewegung.
    Die Sperrtaste einer Karte sperrt nur den SceneDeck-Regler. In OBS selbst wird nichts gesperrt.

help-outputs-title = Stream, Aufnahme, Replay und virtuelle Kamera
help-outputs-subtitle = Und Bestätigungen gegen versehentliche Aktionen
help-outputs-body =
    Die Ausgabeleiste auf Live enthält Stream, Aufnahme, Replay-Puffer und virtuelle Kamera. Weitere Ausgabesteuerung öffnet Pause/Fortsetzen, Dateiteilung/Kapitel und letzte Ergebnisse.
    Einstellungen → Ausgabesicherheit steuert Bestätigungen beim Starten und Stoppen von Stream und Aufnahme. Stoppen erfordert standardmäßig eine Bestätigung.
    OBS-Ereignisse und aktualisierte Beobachtungen bestimmen den angezeigten Zustand. Eine bestätigte Anfrage allein belegt weder den Start einer Ausgabe noch eine gespeicherte Datei. Pfade gehören zum OBS-Rechner.

help-group-inspect-title = Einrichtung prüfen
help-group-inspect-description = Finden Sie die Überraschung, bevor sie auf Sendung passiert.
help-doctor-title = Doctor
help-doctor-subtitle = Strukturprobleme, nach Schweregrad sortiert
help-doctor-body =
    Doctor liest Szenenliste, Rollenzuweisungen und Szenenverschachtelung und meldet Auffälligkeiten als Fehler, Warnungen und Informationen.
    Typische Befunde: Szenen ohne Rolle, gespeicherte Szenen, die in OBS nicht mehr existieren, zirkuläre Verschachtelungen und Szenen, die entgegen den Rollenregeln ineinander verschachtelt sind.
    Die Prüfung läuft bei jedem Öffnen der Seite erneut; die Schaltfläche Erneut ausführen erzwingt einen weiteren Lauf.
    Prüfen Sie die Seite nach jeder Änderung am OBS-Aufbau und noch einmal vor dem Sendestart.

help-graph-title = Graph
help-graph-subtitle = Welche Szenen in welchen enthalten sind
help-graph-body =
    Durch das Verschachteln von Szenen entstehen in OBS Einblendungen und gemeinsame Layouts. Dadurch kann eine Szene aber auch von etwas abhängen, das Sie vergessen haben.
    Graph listet jede übergeordnete Szene und ihren Inhalt auf und bewertet jede Beziehung anhand Ihrer Rollenregeln als in Ordnung, fragwürdig oder verboten.
    Damit beantworten Sie vor einer Änderung die Frage: „Was geht kaputt, wenn ich diese Szene ändere?“

help-stats-title = Statistik
help-stats-subtitle = Ob der Computer Schritt hält
help-stats-body =
    Anzeigen für FPS, Frame-Renderzeit, verworfene Frames und Netzwerküberlastung werden bei schlechteren Werten zuerst gelb und dann rot — verworfene Frames warnen ab 1 %, Überlastung ab 30 %.
    Verlaufsgrafiken speichern ungefähr die letzten zwei Minuten. Balkendiagramme zeigen, wann Frames verloren gingen, statt nur eine laufende Summe anzuzeigen. So erkennen Sie, ob ein Ruckler ein einzelner schlechter Moment oder ein Trend war.
    Solange die Verbindung besteht, werden fortlaufend Messwerte gesammelt. Wenn Sie Statistik mitten im Stream öffnen, sehen Sie daher die vorherigen Minuten, statt mit einer leeren Ansicht zu beginnen.
    Frame-Zähler stammen aus OBS und werden zurückgesetzt, wenn OBS oder die Stream-Ausgabe neu startet.

help-group-personalise-title = Persönlich gestalten
help-group-personalise-description = Erscheinungsbild, Sprache und Speicherorte Ihrer Dateien.
help-appearance-title = Themen und Erscheinungsbild
help-appearance-subtitle = Einschließlich eines Looks passend zu OBS
help-appearance-body =
    Das Farbschema folgt standardmäßig der Hell-/Dunkel-Einstellung Ihres Desktops; Sie können eine Variante auch erzwingen.
    Themen sind Familien mit heller und dunkler Variante: Wählen Sie eine aus, und die zum aktuellen Farbschema passende Variante wird angewendet. Die OBS-Familie entspricht dem Erscheinungsbild von OBS Studio, damit die Steueroberfläche zur gesteuerten Anwendung passt.
    Benutzerdefiniertes CSS verwendet getrennte Dateien für Hell und Dunkel und folgt damit ebenfalls dem Farbschema. „Benutzerdefiniertes CSS neu laden“ übernimmt Änderungen ohne Neustart.
    Bewegung steuert, wie stark die Oberfläche animiert wird. Wählen Sie Reduziert oder Aus, wenn Bewegung ablenkt oder der Computer stark ausgelastet ist.

help-files-title = Wo SceneDeck Daten speichert
help-files-subtitle = Einstellungen, gespeicherte Organisation und Ihr OBS-Passwort
help-files-body =
    config.json speichert Einstellungen und Verbindungen unter $XDG_CONFIG_HOME/scenedeck (meist ~/.config/scenedeck). show-workspaces.json speichert die Arbeitsbereiche; die alte registry.json bleibt erhalten und wird einmalig übernommen.
    bookmarks.json speichert Notizen. Die optionale session-history.json liegt unter $XDG_STATE_HOME/scenedeck (meist ~/.local/state/scenedeck).
    Passwörter bleiben je Verbindung im Secret Service, solange dieser Dienst läuft. Wenn er nicht starten kann, liegen sie in einer privaten unverschlüsselten Datei neben config.json. JSON/YAML-Exporte enthalten keine Zugangsdaten. Sichern Sie die benötigten Dateien und übertragen Sie Passwörter separat.

help-shortcuts-title = Tastenkürzel
help-shortcuts-subtitle = Die vollständige Liste
help-shortcuts-body =
    F1 — diesen Leitfaden öffnen.
    Strg+R — erneut mit OBS verbinden.
    Strg+, — Einstellungen öffnen.
    Strg+Q — SceneDeck beenden.
    Ctrl+1 … Ctrl+0 auf Live — die Szene am zugewiesenen Inventarplatz aktivieren, auch wenn sie ausgefiltert ist. Die Kombination lässt sich unter Einstellungen → Szenen-Kurzbefehle ändern.
    { palette-title }

welcome-dialog-heading = Willkommen bei SceneDeck
welcome-dialog-body = Dies scheint Ihr erster Start zu sein. Die Hilfeseite erklärt die Verbindung mit OBS — auch auf einem anderen Computer — und zeigt, wie auf der Live-Seite nur die Szenen erscheinen, auf die Sie tatsächlich schalten. Das dauert nur wenige Minuten und vermeidet einige Fehler.
welcome-dialog-later = Nicht jetzt
welcome-dialog-open = Leitfaden lesen
window-help-tooltip = Hilfe und Einführungsleitfaden

# OBS controls and accessible alternatives
window-stop-disconnect-label = Stream/Aufnahme stoppen und trennen
window-stop-stream-disconnect-label = Stream stoppen und trennen
window-stop-record-disconnect-label = Aufnahme stoppen und trennen
disconnect-confirm-heading = Stream und Aufnahme vor dem Trennen stoppen?
disconnect-confirm-body = Stream: { $stream }. Aufnahme: { $recording }. Laufende Streams und Aufnahmen werden beendet, bevor SceneDeck die Verbindung trennt. Replay-Puffer und virtuelle Kamera werden dabei nicht gestoppt.
live-scenes-obs-empty = Diese OBS-Szenensammlung enthält keine Szenen. Erstellen Sie eine Szene in OBS und aktualisieren Sie dann SceneDeck.
live-organize-scenes = Szenen organisieren
mixer-secondary-options = Gruppierung und Suche
inventory-move-up = { $scene } nach oben verschieben
inventory-move-down = { $scene } nach unten verschieben
graph-relationship-list = Szenenbeziehungen — lesbare Liste
graph-no-dependencies = Keine Abhängigkeiten durch verschachtelte Szenen
audio-source-mute = { $source } stummschalten
audio-source-lock = Lokalen Regler für { $source } sperren
audio-source-volume = Lautstärke von { $source }
audio-source-meter = Spitzenpegelanzeige für { $source }
audio-meter-no-level = Kein sichtbarer Pegel
audio-meter-no-observation = Kein Audiopegel erfasst

# Session activity

workflow-check-item = Quellensichtbarkeit
workflow-activity-requested = Angefordert
workflow-activity-observed = Beobachtet
workflow-activity-failed = Fehlgeschlagen
workflow-activity-connection = Verbindung


# Native OBS inspector
control-refresh = OBS-Zustand aktualisieren
control-inspection-note = Prüfen Sie jede Szene, ohne das Programm zu ändern. Sichtbarkeitsänderungen betreffen die übergeordnete Szene oder Gruppe.
control-disconnected = Verbinden Sie sich mit OBS, um Quellen zu prüfen.
control-loading = OBS-Zustand wird abgefragt…
control-observed = Letzte Erfassung: vor { $seconds ->
    [one] { $seconds } Sekunde
   *[other] { $seconds } Sekunden
    }. Aktualisieren Sie, bevor Sie sich auf diesen Zustand verlassen.
control-scene-selector = Zu prüfende Szene — ändert das Programm nicht
control-request-hint = Aktualisieren Sie, um die native OBS-Steuerung und Quellensichtbarkeit zu laden.
control-resume = Aufnahme fortsetzen
control-pause = Aufnahme pausieren
control-split = Aufnahmedatei teilen
control-replay-stop = Replay-Puffer stoppen
control-replay-start = Replay-Puffer starten
control-replay-save = Replay speichern
control-camera-stop = Virtuelle Kamera stoppen
control-camera-start = Virtuelle Kamera starten
control-chapter-name = Kapitelname der Aufnahme
control-chapter = Kapitel erstellen
control-source-search = Quellen oder übergeordnete Pfade suchen
control-inspect-source = Quelleneinstellungen und Verwendung prüfen
control-hidden-parent = Ein übergeordnetes Element ist ausgeblendet. Dieses Element allein zu aktivieren macht es möglicherweise nicht sichtbar.
control-sources-empty = Bei dieser Erfassung wurden keine Szenenelemente gefunden.
control-shared-source = Audio, Filter, Medien und Text wirken überall, wo diese Quelle verwendet wird. Die Sichtbarkeit gilt für die übergeordnete Szene oder Gruppe.
control-used-in = Verwendet in — strukturelle Pfade
control-program = Programm: { $scene }
control-preview = Vorschau: { $scene }
control-take = Übernehmen
control-transition = Aktueller Szenenübergang
control-duration = Übergangsdauer in Millisekunden
control-apply = Anwenden
control-studio = Studio und Übergang
control-scene-mode-changed = Der Studiomodus wurde geändert. Aktualisiere vor dem Aktivieren der Szene. Die Aktion wurde nicht wiederholt.
control-filters = Quellenfilter
control-text-file = Diese Textquelle liest eine Datei. Bearbeiten Sie die Datei auf dem OBS-Rechner.
control-text-save = Text in OBS speichern
control-text = Integrierte Textquelle
control-media-play = Wiedergeben
control-media-pause = Pausieren
control-media-stop = Stoppen
control-media-restart = Neu starten
control-media-previous = Zurück
control-media-next = Weiter
control-media-seconds = Medienposition in Sekunden
control-media-seek = Position setzen
control-media = Mediensteuerung
control-monitor-host = Das Abhören erfolgt auf dem OBS-Rechner, nicht über SceneDeck.
control-monitor-off = Abhören aus
control-monitor-only = Nur abhören — Ausgabe stummschalten
control-monitor-output = Abhören und ausgeben
control-audio-sync = Audio-Synchronisationsversatz (Millisekunden)
control-audio-balance = Balance (0 = links, 0,5 = Mitte, 1 = rechts)
control-audio-track = Audiospur { $track }
control-audio-tracks = Audiospurzuordnung
control-advanced-audio = Erweiterte Audioeinstellungen der Quelle
activity-named = { $action } · { $name }
activity-duration = { $action } · { $milliseconds }
activity-volume = { $action } · { $decibels } dB
activity-filter = { $action } · { $input } / { $filter }
activity-item = { $action } · { $owner } #{ $item }


# Operating workspace
workspace-action-acknowledged = Anfrage bestätigt; Zustand von OBS neu abgefragt
workspace-replay-observed = OBS hat ein gespeichertes Replay gemeldet: { $path }
control-stale = Zuletzt bekannter Zustand. Aktualisieren Sie die OBS-Erfassung, um Änderungen zu ermöglichen.
control-no-matches = Keine Quellen passen zu dieser Suche. Leeren Sie die Suche, um alle Elemente anzuzeigen.


# OBS recording volume and session activity
stats-recording-disk = Freier Speicherplatz auf dem OBS-Aufnahmelaufwerk
stats-recording-disk-value = { $value } MiB
stats-activity-title = Letzte Aktivitäten und Diagrammkontext
stats-activity-detail = Die neuesten 15 Sitzungseinträge. Wählen Sie einen Eintrag, um seinen Zeitpunkt in den Messdiagrammen zu markieren. Verbindungslücken, fehlende Messwerte und zurückgesetzte Zähler schränken die Auswertung ein. Zeitliche Nähe beweist keine Ursache.
stats-activity-clear-marker = Diagrammmarkierung löschen
stats-activity-marker-visible = Gestrichelte Linien markieren das ausgewählte Ereignis zwischen erfassten Messpunkten. Die Diagramme verwenden den Abstand der Messpunkte.
stats-activity-marker-unavailable = Keine Diagrammmarkierung: Dieses Ereignis liegt außerhalb der gespeicherten Messwerte, in einer Messlücke oder ist von einer Änderung der Systemzeit betroffen.
stats-activity-empty = In dieser Sitzung wurden noch keine Vorgänge erfasst.
stats-activity-entry = { $time } · { $origin } · { $description }
scene-card-stage-hint = Diese Szene in der Vorschau vorbereiten. Mit „Übernehmen“ ändern Sie das Programm.
scene-card-preview-label = Vorschau
scene-card-tally = { $program } · { $preview }
hotkey-hint-stage-take = { $binding } · In der Vorschau vorbereiten; mit „Übernehmen“ das Programm ändern.


header-obs-setup = OBS-Konfiguration
header-obs-unknown = Unbekannt
header-obs-context = Profil: { $profile } · Szenensammlung: { $collection }

status-bar-connection-detail = { $state } · OBS { $version }


doctor-structural-title = Szenenstruktur und Rollen


output-results-title = Ausgabeergebnisse

output-results-detail = Anfragen und OBS-Beobachtungen bleiben getrennt. Ein Speicherereignis kann von einer anderen Steuerung stammen. Pfade gehören zum OBS-Rechner. Die neuesten 24 Ergebnisse bleiben für diese Sitzung erhalten.

output-results-copy-path = Pfad auf dem OBS-Rechner kopieren

output-results-record-stop = Aufnahme stoppen

output-results-acknowledged = Bestätigt

output-results-unconfirmed = Unbestätigt

output-results-host-path = Pfad auf dem OBS-Rechner: { $path }

record-elapsed-tooltip = Verstrichene Zeit seit dem von OBS gemeldeten Aufnahmestart, einschließlich Pausen. Dies ist nicht die Dauer der Aufnahmedatei.

window-open-navigation = Navigation öffnen
sources-title = Quellen
sources-back = Zurück zu Quellen
sources-select-hint = Wählen Sie eine Quelle, um ihre Einstellungen zu prüfen.
sources-text-conflict = Dieser Text wurde in OBS geändert. Brechen Sie ab, um vor dem Speichern den aktuellen Text zu laden.
inventory-role-column = Rolle
inventory-scene-options = Optionen für { $scene }
settings-scene-previews = Szenenvorschaubilder
settings-scene-previews-description = Abgedunkelte Szenenbilder auf größeren Live-Karten anzeigen.
live-audio-expand = Audio erweitern
live-audio-collapse = Audio einklappen
studio-mode-label = Studio
scene-card-image-pending = Vorschaubild nicht verfügbar
scene-card-program-label = Programm
output-options = Weitere Ausgabesteuerung
output-replay-label = Replay · { $state }
output-camera-label = Virtuelle Kamera · { $state }

output-camera-name = Virt. Kamera
output-replay-name = Replay

# Hardening: save completion and safe custom-theme dependencies.
app-persistence-drain-timeout = Ausstehende Speichervorgänge sind noch nicht abgeschlossen. „Erneut versuchen“ wartet noch einmal; „Abbrechen“ lässt die Anwendung geöffnet.
app-persistence-drain-worker-failed = Ein Hintergrundvorgang ist fehlgeschlagen. Änderungen wurden möglicherweise nicht auf den Datenträger geschrieben. „Abbrechen“ lässt die Anwendung geöffnet, damit Sie prüfen und erneut speichern können. „Erneut versuchen“ wartet auf spätere Speichervorgänge, kann den fehlgeschlagenen Vorgang aber nicht wiederherstellen. „Trotzdem schließen“ bestätigt, dass dessen Änderungen verloren gehen können; andere ausstehende Speichervorgänge werden weiterhin abgeschlossen.
app-persistence-close-anyway = Trotzdem schließen (Änderungen können verloren gehen)
theme-custom-css-dependencies-forbidden = Benutzerdefiniertes CSS muss in sich geschlossen sein: @import, Bildabhängigkeiten über url() sowie fehlerhafte oder zu tief verschachtelte Regeln sind nicht erlaubt. Binden Sie die Stile direkt ein und verwenden Sie Verläufe oder Farben statt externer Bilder.
theme-custom-css-color-loop = Benutzerdefiniertes CSS wurde nicht angewendet: Seine benannten Farben bilden eine Schleife ({ $colors }), die GTK als reines Weiß oder Schwarz darstellen würde. Definieren Sie SceneDeck-Palettenfarben mit festen Werten oder anderen @scenedeck_*-Farben, nicht mit libadwaita-Namen wie @window_bg_color.

# Topology readiness: no structural verdict before a complete observation.
topology-missing-title = Szenentopologie nicht erfasst
topology-missing-description = Verbinden Sie sich mit OBS und aktualisieren Sie die Erfassung, bevor Sie sich auf Szenenbeziehungen oder Strukturprüfungen verlassen.
topology-loading-title = Szenentopologie wird gelesen…
topology-loading-description = Warten auf eine vollständige Erfassung von OBS. Strukturprüfungen sind noch nicht verfügbar.
topology-failed-title = Szenentopologie konnte nicht gelesen werden
topology-failed-description = Strukturprüfungen sind nicht verfügbar. Aktualisieren Sie, um es erneut zu versuchen. OBS meldete: { $error }
topology-empty-title = Keine Szenen erfasst
topology-empty-description = OBS hat erfolgreich gemeldet, dass diese Sammlung keine Szenen enthält. Erstellen Sie eine Szene in OBS und aktualisieren Sie dann.
doctor-refresh-topology-tooltip = Szenentopologie von OBS aktualisieren und Strukturprüfungen erneut ausführen.
media-state-none = Keine Medien
media-state-playing = Wird abgespielt
media-state-opening = Wird geöffnet
media-state-buffering = Puffert
media-state-paused = Pausiert
media-state-stopped = Gestoppt
media-state-ended = Beendet
media-state-error = Fehler
media-state-unknown = Unbekannt
workspace-warning-truncated = Quellenliste gekürzt: Prüfbudget erschöpft
workspace-warning-container = { $path }: { $detail }
workspace-warning-visibility = Sichtbarkeit von { $owner } / { $item } nicht verfügbar: { $detail }
workspace-warning-recursion = Prüfung verschachtelter Szenen bei { $path } beendet
workspace-warning-usage-partial = Verwendungssuche unvollständig: begrenzt auf { $scenes ->
    [one] { $scenes } Szene
   *[other] { $scenes } Szenen
    } und { $items ->
    [one] { $items } geprüftes Element
   *[other] { $items } geprüfte Elemente
}
workspace-warning-omitted = { $count ->
    [one] 1 weitere Quellenwarnung ausgelassen
   *[other] { $count } weitere Quellenwarnungen ausgelassen
}
controller-workspace-superseded = Eine neuere Änderung oder Aktualisierung hat diese Quellenänderung ersetzt, bevor sie OBS erreichte. Prüfen Sie die Quelle und versuchen Sie es bei Bedarf erneut.
controller-workspace-admission-full = Zu viele Quellenänderungen warten auf OBS. Warten Sie einen Moment und versuchen Sie es dann erneut.
controller-workspace-text-changed = Text wurde in OBS geändert. Vor dem Speichern aktualisieren
controller-workspace-action-cancelled = SceneDeck hat diese Änderung gestoppt, weil sich die Verbindung oder die Szenensammlung geändert hat. Aktualisieren Sie, prüfen Sie das Ergebnis und versuchen Sie es bei Bedarf erneut.
controller-endpoint-changed = Der OBS-Endpunkt hat sich geändert; neu verbinden und aktualisieren
controller-collection-changed = Die OBS-Sammlung hat sich geändert; vor dem Fortfahren aktualisieren
controller-collection-changed-during-read = Die OBS-Szenensammlung hat sich während des Lesens geändert. Aktualisieren Sie, um die neue Sammlung zu lesen.
controller-audio-changed = Das Audio hat sich in OBS während des Lesens geändert. Versuchen Sie es erneut, um die aktuellen Werte zu sehen.
controller-outputs-still-active = Stream oder Aufnahme liefen nach der Stopp-Anfrage noch
controller-shutdown-unconfirmed = Getrennt, aber SceneDeck konnte nicht bestätigen, dass Stream und Aufnahme gestoppt wurden ({ $detail }). Nichts wurde wiederholt; prüfen Sie OBS und stoppen Sie dort alle Ausgaben, die noch laufen.
controller-stop-deadline = OBS hat nicht rechtzeitig geantwortet
controller-connection-deadline = OBS hat nicht rechtzeitig geantwortet. Prüfen Sie, ob OBS läuft und ob Host und Port in den Einstellungen stimmen, und verbinden Sie dann erneut.
controller-endpoint-invalid = Der gespeicherte OBS-Host oder -Port ist ungültig; korrigiere ihn in den Einstellungen
controller-publication-backlog = SceneDeck kommt mit den OBS-Benachrichtigungen nicht mehr nach. Verbinden Sie neu und aktualisieren Sie; der Ausgabeverlauf ist möglicherweise unvollständig.
controller-event-connection-ended = OBS sendet keine Aktualisierungen mehr. Verbinden Sie neu, um den aktuellen Stand zu sehen.

# Scene identity changes
registry-scene-rename-conflict = Die Szene „{ $old }“ wurde in „{ $new }“ umbenannt, aber dieser Name hat bereits lokale Metadaten. Beide Einträge wurden beibehalten; prüfen Sie das Inventar.
registry-scene-rename-backlog = Während des Imports sind zu viele Szenenänderungen eingegangen. Prüfen Sie nach dem Import die Szenenrollen im Inventar.

# Collection-specific curation
workspace-curation-title = Arbeitsbereich der Sendung
workspace-curation-loading = Organisation dieser Sammlung wird geladen…
workspace-curation-unavailable = Verbinde dich mit OBS und warte auf die Szenensammlung.
workspace-curation-failed = Der Arbeitsbereich der Sendung für diese Sammlung konnte nicht geladen werden. Aktualisieren Sie, um es erneut zu versuchen, oder verbinden Sie OBS neu. Details: { $error }
workspace-queue-full = zu viele ausstehende Arbeitsbereichsänderungen
workspace-curation-retry = Erneut versuchen
workspace-evicted = Es werden höchstens { $limit } Arbeitsbereiche gespeichert. Die am längsten nicht genutzten wurden entfernt: { $collections }

# Saved OBS connections
settings-connections-description = Speichere eine Einrichtung für jede OBS-Verbindung. Die Auswahl verbindet nicht erneut; verwende bei Bedarf Gespeicherte Einrichtung verbinden.
settings-connections-picker = Gespeicherte Verbindung
settings-connection-name = Verbindungsname
settings-connection-add = Verbindung hinzufügen
settings-connection-connect = Gespeicherte Einrichtung verbinden
settings-connection-new-name = Neue Verbindung { $number }
settings-connection-name-empty = Gib einen Namen für diese Verbindung ein.
settings-connection-host-empty = Gib den OBS-Host ein.
settings-connection-host-invalid = Gib eine IP-Adresse oder einen Hostnamen aus den Buchstaben a–z, Ziffern, Bindestrichen (-), Unterstrichen (_) und Punkten ein.
settings-connection-port-invalid = Gib einen Port von 1 bis 65535 ein.
settings-connection-unencrypted-remote = Unverschlüsselt: OBS WebSocket sendet jeden Befehl als Klartext, und die Anmeldung kann abgefangen und geknackt werden. Nutze für einen entfernten Host einen SSH-Tunnel oder ein VPN.
settings-obs-connected-profile = Verbunden mit { $name } ({ $endpoint }), OBS { $version }

inventory-retained-identity = { $role } · Nach einem Namens- oder Identitätskonflikt aufbewahrt; keiner Szene zugeordnet.

inventory-scene-favorite = Favorit
inventory-curation-summary = { $favorite } · { $tags }
inventory-scene-tags = Tags (durch Kommas getrennt)
inventory-apply-tags = Tags anwenden

deck-search-placeholder = Szenen und Tags suchen
deck-favorites-only = Nur Favoriten
deck-reset = Alle anzeigen
deck-no-results = Keine Szene entspricht dieser Ansicht. Filter löschen, um alle Szenen anzuzeigen.
deck-reorder-hint = Filter löschen, um Szenen neu anzuordnen.

deck-menu = Decks
deck-none = Noch keine gespeicherten Decks.
deck-remove = Deck „{ $name }“ entfernen
deck-save-title = Ansicht als Deck speichern
deck-save-help = Wählen Sie einen eindeutigen Namen. Die aktuelle Suche und der Favoritenfilter werden für diesen Arbeitsbereich gespeichert.
deck-cancel = Abbrechen
deck-save = Speichern
deck-name = Deckname

## Command palette
palette-title = Befehlspalette (Strg+K)
palette-search = Szenen und Aktionen suchen…
palette-open-page = { $page } öffnen
palette-stage-scene = { $name } vorbereiten
palette-switch-scene = Zu { $name } wechseln
palette-open-source = Quelle { $name } öffnen
palette-unmute = Stummschaltung von { $name } aufheben
palette-restart = { $name } neu starten
palette-disable-filter = { $filter } deaktivieren · { $name }
palette-enable-filter = { $filter } aktivieren · { $name }
palette-scope-changed = OBS-Aktionen sind in dieser Palette nicht verfügbar. Nach dem Verbinden oder Arbeitsbereichwechsel erneut öffnen.
palette-empty = Keine passenden Aktionen.
palette-hint = Mit ↑ / ↓ auswählen, mit Eingabe ausführen, mit Esc schließen. Gespeicherte Medien- und Filteraktionen funktionieren auf allen Seiten.
palette-unavailable = Nicht verfügbar: Verbindung prüfen, OBS-Zustand aktualisieren oder die Quelle der Aktion überprüfen.

## Custom action shortcuts
binding-title = Aktionskürzel
binding-description = Belegungen gehören zu diesem Arbeitsbereich und gelten auf jeder Seite außer bei Texteingaben. Belegungen mit Konflikten bleiben inaktiv. Importierte Belegungen sind zunächst deaktiviert.
binding-manage = Aktionskürzel verwalten
binding-invalid = Strg, Alt oder Super mit einem Zeichen oder eine Funktionstaste F2–F24 verwenden.
binding-reserved = Dieses Kürzel ist für die Anwendung reserviert.
binding-slots-conflict = Dieses Kürzel steht im Konflikt mit den Szenenplatz-Einstellungen.
binding-duplicate = Eine andere aktivierte Aktion verwendet dieses Kürzel bereits.
binding-empty = Noch keine Aktionskürzel.
binding-enabled = Aktiviert
binding-edit = Kürzel bearbeiten
binding-remove = Kürzel entfernen
binding-add = Kürzel hinzufügen
binding-record-help = Eine Aktion wählen und eine Tastenkombination erfassen. Escape bricht die Erfassung ab. Gemeinsame Eingänge wirken auf alle Szenen, die sie verwenden.
binding-action = Aktion
binding-record = Kürzel erfassen
binding-recording = Tastenkombination drücken…
binding-unavailable = Aktion nicht verfügbar. Der OBS-Status wird aktualisiert; nach der Prüfung das Kürzel erneut drücken.

action-inspect-input = Medien und Filter einer Quelle prüfen
action-inspect-none = Quelle auswählen…
action-inspect-help = Verfügbare Aktionen erscheinen unten. Die Auswahl unter Quellen bleibt erhalten.

quick-title = Schnellaktionen
quick-manage = Schnellaktionen anpassen
quick-add = Aktion anheften
quick-edit = Aktion ändern
quick-remove = Angeheftete Aktion entfernen
quick-up = Aktion nach oben verschieben
quick-down = Aktion nach unten verschieben
quick-empty = Häufig verwendete Steuerelemente neben den Szenen anheften.
quick-description = Angeheftete Aktionen gehören zu diesem Arbeitsbereich. Gemeinsam genutzte Quellen wirken sich auf jede Szene aus, die sie verwendet.
quick-disabled = Deaktiviert — unter Anpassen prüfen und aktivieren.
quick-observed = Beobachteter Zustand: { $state }
quick-ready = Bereit
quick-muted = Stumm
quick-unmuted = Nicht stumm
quick-filter-enabled = Filter aktiviert
quick-filter-disabled = Filter deaktiviert

quick-toggle-mute = Stummschaltung umschalten · { $name }
quick-toggle-filter = Filter umschalten · { $name } / { $filter }

# Readiness review
preflight-title = Vorabprüfung
preflight-description = Prüfe die Bereitschaft vor dem Start. Sprich in das ausgewählte Mikrofon: Ein Signal nach dem Fader über −50 dBFS wird 10 Sekunden lang berücksichtigt, solange aktuelle Pegel vorliegen. Fehlende oder veraltete Messwerte bleiben unbekannt.
preflight-close = Schließen
preflight-passed = Bestanden
preflight-failed = Aufmerksamkeit nötig
preflight-unknown = Unbekannt
preflight-skipped = Übersprungen
preflight-refresh = OBS-Beobachtungen aktualisieren
preflight-reset = Checkliste zurücksetzen
preflight-ready = Bereit: Alle konfigurierten Prüfungen bestanden.
preflight-attention = Prüfe die folgenden Ergebnisse.
preflight-collection-result = Sammlung: { $status } — erwartet „{ $expected }“, beobachtet „{ $actual }“
preflight-scene-result = Szene „{ $name }“: { $status }
preflight-no-scenes = Erforderliche Szenen: keine konfiguriert.
preflight-mic-result = Mikrofon „{ $name }“: vorhanden { $presence }; nicht stumm { $unmuted }; aktuelles Signal { $signal }
preflight-disk-result = Aufnahmespeicher (mindestens { $minimum } MiB): { $status }

preflight-configure = Vorabprüfung konfigurieren
preflight-expected = Erwartete Szenensammlung
preflight-targets-description = Eine geänderte Erwartung setzt die Szenen- und Mikrofonauswahl zurück. Verfügbare Einträge stammen aus der beobachteten Sammlung; gespeicherte fehlende Ziele bleiben sichtbar. Für eine andere Sammlung wechsle in OBS dorthin und öffne die Konfiguration erneut.
preflight-scenes = Erforderliche Szenen
preflight-check-mic = Mikrofon auf Verfügbarkeit, Stummschaltung und Signal prüfen
preflight-no-scene-choices = Keine Szenen für diese Erwartung verfügbar.
preflight-no-microphone = Kein Mikrofon ausgewählt
preflight-check-disk = Aufnahmespeicher prüfen
preflight-minimum-disk = Mindestens freier Speicher (MiB)
preflight-manual-items = Manuelle Checkliste (ein eindeutiger Eintrag pro Zeile)
preflight-invalid-plan = Gib eine erwartete Sammlung, einen positiven ganzzahligen Speichergrenzwert und eindeutige Checklistenpunkte ein.
preflight-saving = Speichern…
preflight-save-failed = Speichern fehlgeschlagen: { $error }. Deine Änderungen bleiben hier; versuche es erneut.
preflight-editor-retired = Die Verbindung, Sammlung oder der gespeicherte Plan hat sich geändert. Schließe diesen Editor und öffne ihn erneut.

preflight-continue = Weiter zum Start von { $output }…
preflight-continue-description = Du kannst mit ungeklärten Prüfungen fortfahren. Deine üblichen Bestätigungseinstellungen bleiben erhalten. Nichts startet automatisch.
preflight-review-before-output = Vorabprüfung vor dem Start von Stream oder Aufnahme anzeigen

preflight-free-space = Beobachteter freier Aufnahmespeicher: { $space } MiB

# Sustained live health
health-title = Live-Zustandswarnungen
health-network = Netzwerkbedingte Bildverluste
health-render = Rendering überlastet
health-encoder = Kodierung überlastet
health-disk = Wenig Aufnahmespeicher
health-network-help = OBS verliert Stream-Bilder. Prüfe die Netzwerkverbindung oder senke die Stream-Bitrate.
health-render-help = OBS überspringt Bilder beim Rendern. Vereinfache Szenen oder reduziere die Videoeinstellungen.
health-encoder-help = OBS überspringt Bilder beim Kodieren. Reduziere die Encoder-Last oder die Aufnahme- und Stream-Einstellungen.
health-disk-help = Auf dem Aufnahmevolume ist während der Aufnahme weniger als 1 GiB frei. Gib Speicher frei oder beende die Aufnahme, bevor er aufgebraucht ist.
health-active = Aufmerksamkeit nötig
health-recovering = Erholung — aktuelle Messwerte sind unauffällig
health-unobserved = Aktuelle Messwerte nicht verfügbar
health-caption = { $title } — { $phase }
health-more = { $summary } · { $count } weitere
health-policy = Bildwarnungen erfordern mindestens 1% ausgelassene Bilder in aktuellen Intervallen über 5 Sekunden. Speichermangel muss ebenfalls 5 Sekunden anhalten. Leistungswarnungen verschwinden nach 10 Sekunden unauffälliger Messwerte; fehlende oder veraltete Daten gelten nicht als Erholung.
health-open-stats = Statistik öffnen
health-no-alerts = Keine aktuellen Zustandswarnungen.

health-connection-lost = OBS-Verbindung verloren
health-stream-stopped = Stream gestoppt
health-record-stopped = Aufnahme gestoppt
health-connection-help = SceneDeck hat die Verbindung zu OBS verloren. Prüfe OBS und das Netzwerk und verbinde dich erneut. Der Ausgangsstatus bleibt bis zu neuen Beobachtungen unbestätigt.
health-stream-stopped-help = OBS meldet einen gestoppten Stream ohne kürzlich Stoppbefehl von SceneDeck. Prüfe OBS und das Ziel vor einem Neustart.
health-record-stopped-help = OBS meldet eine gestoppte Aufnahme ohne kürzlich Stoppbefehl von SceneDeck. Prüfe Aufnahmespeicher und OBS. Diese Warnung bestätigt keine gespeicherte Datei.
health-acknowledge = Bestätigen

health-event-policy = Ereigniswarnungen gehören zur aktuellen Verbindung. Eine beobachtete Erholung oder neue Verbindung entfernt sie. Die Bestätigung entfernt nur den Hinweis.

# Selected-input audio health
health-audio-silence = { $input }: Stille
health-audio-clipping = { $input }: Übersteuerung
health-audio-silence-help = Stummgeschaltet oder 15 Sekunden lang höchstens −50 dBFS nach dem Fader. Mikrofon, Stummschaltung und Routing prüfen. Diese Regel bei geplanter Stille deaktivieren.
health-audio-clipping-help = Mindestens ein Kanal liegt vor dem Fader seit einer Sekunde bei Vollaussteuerung. Eingangsverstärkung prüfen.
health-audio-disabled = Überwachung deaktiviert
health-audio-missing = Gewählter Eingang fehlt oder ist mehrdeutig
health-audio-monitoring = Aktuelle Messwerte werden überwacht
health-audio-muted = Überwachung — Eingang stummgeschaltet
health-audio-settings = Audioüberwachung
health-audio-select = Regel für diesen Eingang behalten
health-audio-check-silence = Bei anhaltender Stille warnen
health-audio-check-clipping = Bei anhaltender Übersteuerung warnen
health-audio-policy = Eingänge auswählen, um Regeln hinzuzufügen; Auswahl aufheben, um Regeln zu entfernen. Überwachung ausdrücklich aktivieren. Regeln gelten während der Verbindung, auch vor dem Start der Ausgaben. Stille: 15 Sekunden bei höchstens −50 dBFS nach dem Fader oder stummgeschaltet. Übersteuerung: eine Sekunde bei Vollaussteuerung vor dem Fader. Erholung erfordert zehn Sekunden unauffällige Messwerte. Fehlende oder veraltete Werte bedeuten nicht verfügbar, nicht Stille. Zum Suchen von Eingängen aktualisieren.
health-audio-invalid = Für jede aktive Regel mindestens eine Warnung wählen und nur eine Regel pro Eingang behalten.
health-audio-saved = Regeln gespeichert.
health-audio-unsaved = Ungespeicherte Änderungen.
health-audio-retired = Arbeitsbereich oder gespeicherte Regeln wurden geändert. Diesen Editor schließen und erneut öffnen.

# Observed media timing
media-progress-label = Medienfortschritt
media-position-observed = Beobachtete Position: { $time }
media-duration-observed = Dauer: { $time }
media-time-remaining = Verbleibend: { $time }
media-time-unavailable = Nicht verfügbar
media-duration-unavailable = Nicht verfügbar oder unbegrenzt
media-progress-hint = Die Zeiten entsprechen der letzten OBS-Beobachtung. Zum Springen das Positionsfeld unten verwenden.

# Local timestamp bookmarks
bookmarks-title = Lesezeichen
bookmark-policy = Lokal gespeichert. Die Sitzungszeit enthält Pausen. Die OBS-Zeit ist eine kürzlich gelesene Ausgabezeit, keine Dateiposition und kein Kapitel.
bookmark-name = Name des Lesezeichens
bookmark-add = Lesezeichen setzen
bookmark-retry = Erneut versuchen
bookmark-saving = Wird gespeichert…
bookmark-save-error = Lesezeichen nicht verfügbar oder ungespeichert: { $error }
bookmark-scope-changed = Mit OBS verbinden oder dieses Fenster nach einem Wechsel der Verbindung oder Sammlung erneut öffnen. Vorhandene Notizen bleiben verfügbar.
bookmark-saved = { $count } Lesezeichen lokal gespeichert
bookmark-default = Lesezeichen { $number }
bookmark-invalid-name = Einen Namen mit 1–120 Zeichen ohne Steuerzeichen eingeben.
bookmark-full = Das Limit von 2.000 Lesezeichen ist erreicht. Zum Hinzufügen Notizen entfernen.
bookmark-rename = Umbenennen
bookmark-remove = Entfernen
bookmark-record-unknown = Aufnahmezeit nicht verfügbar
bookmark-record-inactive = Aufnahme war inaktiv
bookmark-record-time = OBS-Ausgabezeit: { $time } · { $state } · Alter des Messwerts: { $age } s
bookmark-description = { $created }
    Sitzung { $session }: { $elapsed } seit der Verbindung
    { $connection } · { $endpoint }
    Sammlung: { $collection } · Beobachtete Szene: { $scene }
    { $recording }

# Session reports and explicit export
reports-title = Sitzungsberichte
reports-previous = Vorherige Sitzung
reports-next = Nächste Sitzung
reports-refresh = Momentaufnahme aktualisieren
reports-export-json = JSON exportieren
reports-export-csv = CSV exportieren
reports-include-endpoint = OBS-Adresse und Verbindungsname in Exporte aufnehmen
reports-include-paths = OBS-Dateipfade in Exporte aufnehmen
reports-empty = Noch keine Sitzungen erfasst. Mit OBS verbinden, um einen Bericht zu beginnen.
reports-current = Aktuelle Sitzung
reports-scene = Beobachtete Szene: { $scene }
reports-ended = Beobachtungssitzung beendet: { $reason }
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
reports-alert-cleared = Warnung entfernt; eine Erholung ist damit nicht bestätigt
reports-exporting = Export läuft…
reports-exported = Export gespeichert: { $path }
reports-export-error = Export fehlgeschlagen: { $error }
reports-policy = Die letzten acht Verbindungssitzungen bleiben im Arbeitsspeicher. Gespeicherter Verlauf ist ebenfalls hier verfügbar. Aktualisieren übernimmt neue Belege oder Lesezeichenänderungen. Export bewahrt die gewählte Momentaufnahme. Bestätigungen belegen keine gespeicherte Datei; Pfade gehören zum OBS-Rechner.
reports-view-limit = Diese Ansicht zeigt die letzten 150 Ereignisse und 50 Lesezeichen. Exporte enthalten alle aufbewahrten Einträge. Fehlende Messwerte und Zählerrücksetzungen begrenzen die Auswertung; Bildzähler sind kumulativ.
reports-summary = { $start } → { $end }
    { $connection } · { $endpoint }
    Aufbewahrte Ereignisse: { $events } · Ausgelassen: { $omitted } · Aktivitätslücken: { $gaps }
    Beobachtete Messwerte: { $samples } · Aufbewahrt: { $kept }
    Höchste gemessene CPU: { $cpu } · Niedrigste gemessene FPS: { $fps }
    Lesezeichen: { $bookmarks }

# Optional session history
history-title = Sitzungsverlauf
history-enable = Sitzungsverlauf automatisch speichern
history-retain = Aufzubewahrende Sitzungen (1–32)
history-apply = Verlaufseinstellungen anwenden
history-retry = Neu laden und erneut versuchen
history-clear = Gespeicherten Verlauf löschen
history-saving = Verlauf wird gespeichert oder geladen…
history-error = Verlauf nicht verfügbar oder ungespeichert: { $error }
history-writer-failed = Der Sitzungsverlauf konnte nicht geschrieben werden
history-status = { $mode } · Gespeicherte Sitzungen: { $count }
history-on = Automatischer Verlauf an
history-off = Automatischer Verlauf aus
history-settings-changed = Verlaufseinstellungen wurden anderswo geändert. Dieses Fenster erneut öffnen.
history-app-closed = SceneDeck geschlossen
reports-interrupted = Vorheriger App-Lauf; Endzeit unbekannt
history-settings-description = Automatische Speicherung ist standardmäßig aus. Hier Aufbewahrung, Neuladen und fehlgeschlagene Speicherungen verwalten.
history-policy = Aktivieren speichert den aktuellen Bericht einschließlich früherer aufbewahrter Ereignisse und künftige Sitzungen. Zwischenstände werden etwa alle zehn Sekunden und an Sitzungsgrenzen gespeichert. Deaktivieren stoppt weitere Speicherungen und behält gespeicherte Berichte. Eine kleinere Aufbewahrungsgrenze entfernt die ältesten gespeicherten Sitzungen. Lesezeichen werden separat gespeichert.
history-clear-confirm = Den gesamten gespeicherten und ungespeicherten Verlauf entfernen? Aktuelle Berichte im Arbeitsspeicher und Lesezeichen bleiben verfügbar. Die aktuelle Verbindung wird nicht erneut gespeichert; bei der nächsten Verbindung beginnt der automatische Verlauf wieder, sofern aktiviert.

history-exit-requested = Beenden von SceneDeck angefordert
history-exit-resumed = Beenden abgebrochen oder verzögert; Berichterfassung fortgesetzt

# Selected-input audio presets
preset-title = Audiovoreinstellungen
preset-open = Öffnen
preset-shared = Wähle Eingänge, um ihre aktuellen Stumm- und Pegelwerte zu speichern. Änderungen an einem Eingang betreffen jede Szene, die ihn verwendet. Voreinstellungen gehören zu dieser Verbindung und Szenensammlung.
preset-name = Name der Voreinstellung
preset-new = Neue Voreinstellung
preset-save = Ausgewählte Eingänge speichern
preset-replace = Ausgewählte Voreinstellung ersetzen
preset-rename = Ausgewählte Voreinstellung umbenennen
preset-delete = Ausgewählte Voreinstellung löschen
preset-preview = Gespeicherte Werte prüfen
preset-missing = Fehlt oder nicht verfügbar
preset-invalid = Wähle 1–64 verfügbare Eingänge und einen eindeutigen Namen mit bis zu 80 Zeichen. Bis zu 64 Voreinstellungen sind möglich.
preset-current = Aktuell: { $value }
preset-saved = Gespeichert: { $value }
preset-none = Wähle eine gespeicherte Voreinstellung, um ihre Werte zu prüfen.
preset-refresh-needed = Aktualisiere die Audiowerte, bevor du eine Voreinstellung aufnimmst oder Änderungen prüfst.
preset-retired = Der Arbeitsbereich oder die gespeicherten Voreinstellungen haben sich geändert. Schließe diesen Editor und öffne ihn erneut.
preset-pending = Wartet
preset-running = Wird geprüft und angewendet
preset-observed = Werte von OBS bestätigt
preset-unchanged = Bereits passend
preset-changed = Werte geändert; erneut prüfen
preset-failed = Anfrage fehlgeschlagen
preset-unconfirmed = Ergebnis nicht vollständig bestätigt
preset-cancelled = Verbleibende Änderungen abgebrochen
preset-acknowledgements = OBS-Bestätigungen: Pegel { $gain }, Stumm { $mute }
preset-outcome = { $phase } · { $acknowledgements }
preset-outcome-with-detail = { $phase } · { $acknowledgements } · { $detail }
preset-activity = { $preset } · { $input }: { $outcome }
preset-unavailable = Anwenden nicht möglich: Verbindung nicht verfügbar, andere Voreinstellung läuft oder Prüfung abgelaufen.
preset-review = Änderungen prüfen
preset-apply = Verfügbare Eingänge anwenden
preset-cancel = Verbleibende Änderungen stoppen
preset-apply-policy = Prüfe vor dem Anwenden. Fehlende Eingänge werden übersprungen; andere können unabhängig erfolgreich sein. Bestätigungen ersetzen keine Rücklesung. Der Pegel wird vor dem Aufheben der Stummschaltung geprüft. Stoppen verhindert weitere Änderungen, macht abgeschlossene aber nicht rückgängig. Bei geänderten Werten erneut aktualisieren und prüfen.
preset-unsupported = Diese OBS-Verbindung meldet nicht alle Anfragen zum Anwenden von Audiovoreinstellungen.
preset-reviewed = Der Prüfstand wird für bis zu 30 Sekunden festgehalten.

# Desktop portal shortcuts
global-title = Desktop-Tastenkürzel
global-description = Bis zu 64 aktivierte Aktionsbindungen für diesen verbundenen Arbeitsbereich registrieren. Der Desktop wählt die Tasten und fragt eventuell nach Erlaubnis. Bestätigte Desktop-Tasten ersetzen die jeweiligen Anwendungstasten bis zum Stoppen. Bei Trennung, Arbeitsbereichs- oder Bindungsänderungen oder Schließen des Hauptfensters endet die Registrierung; danach erneut aktivieren.
global-enable = Desktop-Tastenkürzel aktivieren
global-stop = Desktop-Tastenkürzel stoppen
global-off = Desktop-Tastenkürzel sind aus.
global-pending = Warten auf den Desktop…
global-active = Desktop-Tastenkürzel sind aktiv. Zugewiesene Tasten:
global-none = Der Desktop hat keine Tastenkürzel gebunden.
global-unavailable = Desktop-Tastenkürzel konnten nicht aktiviert werden. Prüfen Sie, ob Ihr Desktop das GlobalShortcuts-Portal bereitstellt, und versuchen Sie es erneut.
portal-bus-address = Die Adresse des Sitzungsbusses konnte nicht ermittelt werden
portal-connect-failed = Die Verbindung zum Desktop-Portal ist fehlgeschlagen
portal-request-failed = Die Anfrage an das Desktop-Portal ist fehlgeschlagen
portal-unavailable = Das GlobalShortcuts-Portal ist nicht verfügbar
portal-no-owner = Das Portal hat keinen Besitzer
portal-no-unique-name = Der Bus hat keinen eindeutigen Namen
portal-invalid-request-handle = Ungültiges Anfrage-Handle
portal-unexpected-request-path = Unerwarteter Pfad der Portal-Anfrage
portal-request-timed-out = Zeitlimit der Portal-Anfrage überschritten
portal-request-closed = Die Portal-Anfrage wurde geschlossen
portal-invalid-response = Ungültige Portal-Antwort
portal-request-cancelled = Die Portal-Anfrage wurde abgebrochen
portal-request-refused = Die Portal-Anfrage wurde abgelehnt
portal-unexpected-session-path = Unerwarteter Pfad der Portal-Sitzung
portal-invalid-bound-shortcuts = Ungültige gebundene Tastenkürzel
portal-invalid-path = Ungültiger Portal-Objektpfad
portal-connection-timed-out = Zeitlimit der Portal-Verbindung überschritten

help-controls-subtitle =
    Bindungen, Schnellaktionen und Audiovorgaben

help-controls-body =
    Ctrl+K durchsucht Szenen und unterstützte Aktionen. Einstellungen → Aktionskürzel weist feste Tasten zu; Schnellaktionen auf Live heften einzelne Steuerelemente an. Gemeinsame Eingaben betreffen alle Szenen, die sie nutzen.
    Desktop-Tastenkürzel werden im Kürzelmanager ausdrücklich aktiviert und benötigen ein unterstütztes Desktop-Portal. Der Desktop wählt die Tasten; Verbindungs-, Arbeitsbereichs- oder Bindungsänderungen sowie das Schließen des Hauptfensters beenden die Registrierung.
    Mixer → Audiovorgaben speichert Pegel und Stummschaltung gewählter Eingaben. Prüfen Sie Änderungen und fehlende Eingaben vor dem Anwenden. Ergebnisse trennen Bestätigungen von beobachteten Werten; Teilerfolge sind möglich. Stoppen verwirft ungesendete Änderungen; erneutes Verbinden spielt nichts nach.

help-readiness-subtitle =
    Vorbereitung und dauerhafte Live-Warnungen

help-readiness-body =
    Die Vorabprüfung kontrolliert erwartete Sammlung, benötigte Szenen, Stummschaltung/Signal des gewählten Mikrofons, Aufnahme-Speicherplatz und eine manuelle Checkliste. Sie startet keine Ausgabe. Unbekannte oder veraltete Daten sind kein Erfolg.
    Statuswarnungen bleiben über die Bedienseiten hinweg sichtbar. Sie erkennen anhaltende aktuelle Bildverluste, Render-/Encoderüberlastung, wenig Speicher, Verbindungsverlust und unerwartete Ausgabestopps. Stille-/Clipping-Regeln benötigen ausdrücklich gewählte Eingaben; Pegel beweisen nicht, was das Publikum hört.

help-session-subtitle =
    Lesezeichen, Medien und Sitzungsberichte

help-session-body =
    Quellen zeigt Medienfortschritt und Restzeit, wenn OBS eine Dauer liefert, sowie unterstütztes Suchen. Ausgabesteuerungen bieten Aufnahmepause und Fortsetzen.
    Lesezeichen speichern lokale Sitzungszeit und den letzten OBS-Aufnahmezeitwert. Wegen Pausen und Neuverbindungen sind dies keine exakten Dateipositionen oder Kapitel.
    Sitzungsberichte bewahren begrenzte Ereignisse, Vorfälle und Ausgabenachweise mit CSV/JSON-Export. Automatische Speicherung ist standardmäßig aus; aktivieren Sie sie und wählen Sie die Aufbewahrung im Sitzungsverlauf. Anfragen und Bestätigungen bleiben von beobachteten Ergebnissen getrennt. Aufnahmepfade gehören zum OBS-Rechner.
