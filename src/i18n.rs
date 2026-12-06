//! Interface text in every supported language.
//!
//! Each language is one [`Text`] value. `Text` is a struct, so a language that
//! misses a string does not compile. English is the default and the language
//! of the log, of the settings file's comments and of technical error details.
//!
//! To add a language: add a variant to [`Lang`], write its `Text`, and return
//! it from [`Lang::text`].

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    PtBr,
    Es,
    Fr,
    De,
}

impl Lang {
    pub const ALL: [Lang; 5] = [Lang::En, Lang::PtBr, Lang::Es, Lang::Fr, Lang::De];

    pub fn parse(code: &str) -> Option<Lang> {
        let code = code.trim();
        Lang::ALL.into_iter().find(|lang| lang.code().eq_ignore_ascii_case(code))
    }

    /// Value stored in the settings file.
    pub const fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::PtBr => "pt-BR",
            Lang::Es => "es",
            Lang::Fr => "fr",
            Lang::De => "de",
        }
    }

    /// The language's own name, shown in the language list.
    pub const fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::PtBr => "Português (Brasil)",
            Lang::Es => "Español",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
        }
    }

    pub fn text(self) -> &'static Text {
        match self {
            Lang::En => &EN,
            Lang::PtBr => &PT_BR,
            Lang::Es => &ES,
            Lang::Fr => &FR,
            Lang::De => &DE,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    let index = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    CURRENT.store(index as u8, Relaxed);
}

pub fn current() -> Lang {
    Lang::ALL.get(CURRENT.load(Relaxed) as usize).copied().unwrap_or(Lang::En)
}

/// Text of the current language.
pub fn t() -> &'static Text {
    current().text()
}

/// Replaces `{name}` placeholders in `template`.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut text = template.to_string();
    for (name, value) in values {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

pub struct Text {
    // Header.
    pub tagline: &'static str,
    pub simulator: &'static str,
    pub link_connected: &'static str,
    pub link_connecting: &'static str,
    pub link_disconnected: &'static str,
    pub link_error: &'static str,
    pub yoke: &'static str,
    pub yoke_on: &'static str,
    pub yoke_paused: &'static str,
    pub yoke_off: &'static str,
    pub turn_on: &'static str,
    pub turn_off: &'static str,

    // Controls panel.
    pub controls: &'static str,
    pub aileron: &'static str,
    pub elevator: &'static str,
    pub rudder: &'static str,
    pub left: &'static str,
    pub right: &'static str,
    pub push: &'static str,
    pub pull: &'static str,
    pub centered: &'static str,
    pub hint_off: &'static str,
    /// `{key}`: the toggle shortcut.
    pub hint_off_key_focus: &'static str,
    /// `{key}`: the toggle shortcut.
    pub hint_off_key: &'static str,
    pub hint_paused: &'static str,
    pub hint_no_link: &'static str,
    pub hint_live: &'static str,
    pub center_all: &'static str,
    pub center_rudder: &'static str,

    // Settings pages.
    pub page_axes: &'static str,
    pub page_shortcuts: &'static str,
    pub page_behavior: &'static str,
    pub page_appearance: &'static str,

    pub mouse_range: &'static str,
    pub roll_sensitivity: &'static str,
    pub pitch_sensitivity: &'static str,
    pub rudder_per_notch: &'static str,
    pub invert_roll: &'static str,
    pub invert_pitch: &'static str,
    pub invert_rudder: &'static str,

    pub key_toggle: &'static str,
    pub key_center: &'static str,
    pub key_center_rudder: &'static str,
    pub shortcut_help: &'static str,
    pub shortcut_scope_focused: &'static str,
    pub shortcut_scope_global: &'static str,
    pub press_shortcut: &'static str,
    pub no_shortcut: &'static str,

    pub lock_cursor: &'static str,
    pub center_on_disable: &'static str,
    pub only_when_focused: &'static str,
    pub accept_injected: &'static str,
    pub sound: &'static str,
    pub start_minimized: &'static str,
    pub sim_processes_caption: &'static str,

    pub language: &'static str,
    pub theme: &'static str,
    pub theme_system: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub tray_icon: &'static str,
    pub tray_mono: &'static str,
    pub tray_color: &'static str,
    pub overlay: &'static str,
    pub overlay_position: &'static str,
    pub overlay_size: &'static str,
    /// In the order of `config::Anchor::ALL`.
    pub anchors: [&'static str; 6],

    // Footer.
    pub star: &'static str,
    pub settings_file: &'static str,
    pub open_log: &'static str,
    pub restore_defaults: &'static str,
    pub reset_confirm: &'static str,

    // Tray menu.
    pub menu_open: &'static str,
    pub menu_settings: &'static str,
    pub menu_open_file: &'static str,
    pub menu_reload: &'static str,
    pub menu_exit: &'static str,

    // Notifications and dialogs.
    pub note_in_tray: &'static str,
    /// `{key}`: the toggle shortcut.
    pub note_in_tray_key: &'static str,
    pub note_still_running: &'static str,
    /// `{keys}`: the refused shortcuts.
    pub note_shortcut_taken: &'static str,
    /// `{error}`: technical detail, in English.
    pub note_save_failed: &'static str,
    pub note_reloaded: &'static str,
    /// `{file}`, `{error}`.
    pub error_config_default: &'static str,
    /// `{file}`, `{error}`.
    pub error_config_kept: &'static str,
    pub error_window: &'static str,
}

static EN: Text = Text {
    tagline: "Mouse yoke for Flight Simulator",
    simulator: "Simulator",
    link_connected: "Connected",
    link_connecting: "Connecting…",
    link_disconnected: "Disconnected",
    link_error: "Connection error",
    yoke: "Yoke",
    yoke_on: "On",
    yoke_paused: "Paused",
    yoke_off: "Off",
    turn_on: "Turn yoke on",
    turn_off: "Turn yoke off",

    controls: "Controls",
    aileron: "Aileron",
    elevator: "Elevator",
    rudder: "Rudder",
    left: "left",
    right: "right",
    push: "push",
    pull: "pull",
    centered: "centered",
    hint_off: "Yoke off.",
    hint_off_key_focus: "Yoke off. {key} turns it on while the simulator has focus.",
    hint_off_key: "Yoke off. {key} turns it on.",
    hint_paused: "Paused: the simulator does not have focus.",
    hint_no_link: "Mouse captured, but there is no simulator connection.",
    hint_live: "Mouse and wheel are flying the aircraft.",
    center_all: "Center all",
    center_rudder: "Center rudder",

    page_axes: "Axes",
    page_shortcuts: "Shortcuts",
    page_behavior: "Behavior",
    page_appearance: "Appearance",

    mouse_range: "Mouse travel",
    roll_sensitivity: "Aileron sensitivity",
    pitch_sensitivity: "Elevator sensitivity",
    rudder_per_notch: "Rudder per wheel notch",
    invert_roll: "Invert aileron",
    invert_pitch: "Invert elevator",
    invert_rudder: "Invert rudder",

    key_toggle: "Turn the yoke on / off",
    key_center: "Center yoke and rudder",
    key_center_rudder: "Center rudder only",
    shortcut_help: "Click a shortcut, then press the new combination. Esc cancels and Backspace \
                    clears. The middle and side mouse buttons work too.",
    shortcut_scope_focused: "Keyboard shortcuts work only while the simulator has focus, so they \
                             do not get in the way of other programs.",
    shortcut_scope_global: "Keyboard shortcuts work in every program, because capture does not \
                            require the simulator to have focus.",
    press_shortcut: "Press the shortcut…",
    no_shortcut: "None",

    lock_cursor: "Lock the cursor while the yoke is on",
    center_on_disable: "Center yoke and rudder when turning off",
    only_when_focused: "Capture the mouse only while the simulator has focus",
    accept_injected: "Accept synthetic mouse input (Parsec, Remote Play)",
    sound: "Sound when turning on and off",
    start_minimized: "Start in the tray only",
    sim_processes_caption: "Programs treated as the simulator (sim_processes, in the settings file)",

    language: "Language",
    theme: "Theme",
    theme_system: "System",
    theme_dark: "Dark",
    theme_light: "Light",
    tray_icon: "Tray icon",
    tray_mono: "One color",
    tray_color: "Full color",
    overlay: "On-screen indicator while the yoke is on",
    overlay_position: "Indicator position",
    overlay_size: "Indicator size",
    anchors: ["Top left", "Top center", "Top right", "Bottom left", "Bottom center", "Bottom right"],

    star: "Star on GitHub",
    settings_file: "Settings file",
    open_log: "Open log",
    restore_defaults: "Restore defaults",
    reset_confirm: "Restore every setting to its default?\n\nShortcuts, sensitivity, behavior and \
                    appearance go back to their original values.",

    menu_open: "Open DuckYoke",
    menu_settings: "Settings",
    menu_open_file: "Open file",
    menu_reload: "Reload from file",
    menu_exit: "Exit",

    note_in_tray: "Running in the tray.",
    note_in_tray_key: "Running in the tray. With the simulator focused, {key} turns the yoke on \
                       and off.",
    note_still_running: "DuckYoke is still running in the tray. Click the icon to open it.",
    note_shortcut_taken: "Shortcut already in use by another program: {keys}",
    note_save_failed: "Could not save the settings: {error}",
    note_reloaded: "Settings reloaded.",
    error_config_default: "Error in {file}:\n\n{error}\n\nUsing the default settings.",
    error_config_kept: "Error in {file}:\n\n{error}\n\nThe previous settings stay in effect.",
    error_window: "Could not create the main window.",
};

static PT_BR: Text = Text {
    tagline: "Mouse yoke para Flight Simulator",
    simulator: "Simulador",
    link_connected: "Conectado",
    link_connecting: "Conectando…",
    link_disconnected: "Desconectado",
    link_error: "Erro de conexão",
    yoke: "Yoke",
    yoke_on: "Ligado",
    yoke_paused: "Em pausa",
    yoke_off: "Desligado",
    turn_on: "Ligar yoke",
    turn_off: "Desligar yoke",

    controls: "Controles",
    aileron: "Aileron",
    elevator: "Profundor",
    rudder: "Leme",
    left: "esquerda",
    right: "direita",
    push: "empurrar",
    pull: "puxar",
    centered: "centro",
    hint_off: "Yoke desligado.",
    hint_off_key_focus: "Yoke desligado. {key} liga com o simulador em foco.",
    hint_off_key: "Yoke desligado. {key} liga.",
    hint_paused: "Em pausa: o simulador não está em foco.",
    hint_no_link: "Mouse capturado, mas sem conexão com o simulador.",
    hint_live: "Mouse e scroll controlando o simulador.",
    center_all: "Centralizar",
    center_rudder: "Centrar leme",

    page_axes: "Eixos",
    page_shortcuts: "Atalhos",
    page_behavior: "Comportamento",
    page_appearance: "Aparência",

    mouse_range: "Curso do mouse",
    roll_sensitivity: "Sensibilidade do aileron",
    pitch_sensitivity: "Sensibilidade do profundor",
    rudder_per_notch: "Leme por clique do scroll",
    invert_roll: "Inverter aileron",
    invert_pitch: "Inverter profundor",
    invert_rudder: "Inverter leme",

    key_toggle: "Ligar / desligar o yoke",
    key_center: "Centralizar manche e leme",
    key_center_rudder: "Centralizar só o leme",
    shortcut_help: "Clique em um atalho e pressione a nova combinação. Esc cancela e Backspace \
                    remove. O botão do meio e os botões laterais do mouse também servem.",
    shortcut_scope_focused: "Os atalhos de teclado só valem com o simulador em foco, para não \
                             interferir em outros programas.",
    shortcut_scope_global: "Os atalhos de teclado valem em qualquer programa, porque a captura \
                            não exige o simulador em foco.",
    press_shortcut: "Pressione o atalho…",
    no_shortcut: "Nenhum",

    lock_cursor: "Prender o cursor com o yoke ligado",
    center_on_disable: "Centralizar manche e leme ao desligar",
    only_when_focused: "Capturar o mouse só com o simulador em foco",
    accept_injected: "Aceitar mouse sintético (Parsec, Remote Play)",
    sound: "Som ao ligar e desligar",
    start_minimized: "Iniciar só na bandeja",
    sim_processes_caption: "Programas tratados como simulador (sim_processes, no arquivo de configuração)",

    language: "Idioma",
    theme: "Tema",
    theme_system: "Sistema",
    theme_dark: "Escuro",
    theme_light: "Claro",
    tray_icon: "Ícone da bandeja",
    tray_mono: "Uma cor",
    tray_color: "Colorido",
    overlay: "Indicador na tela com o yoke ligado",
    overlay_position: "Posição do indicador",
    overlay_size: "Tamanho do indicador",
    anchors: [
        "Superior esquerdo",
        "Superior central",
        "Superior direito",
        "Inferior esquerdo",
        "Inferior central",
        "Inferior direito",
    ],

    star: "Estrela no GitHub",
    settings_file: "Configuração",
    open_log: "Abrir log",
    restore_defaults: "Restaurar padrões",
    reset_confirm: "Restaurar todas as configurações para o padrão?\n\nAtalhos, sensibilidade, \
                    comportamento e aparência voltam aos valores originais.",

    menu_open: "Abrir DuckYoke",
    menu_settings: "Configuração",
    menu_open_file: "Abrir arquivo",
    menu_reload: "Recarregar do arquivo",
    menu_exit: "Sair",

    note_in_tray: "Em execução na bandeja.",
    note_in_tray_key: "Em execução na bandeja. Com o simulador em foco, {key} liga e desliga o yoke.",
    note_still_running: "DuckYoke continua ativo na bandeja. Clique no ícone para abrir.",
    note_shortcut_taken: "Atalho em uso por outro programa: {keys}",
    note_save_failed: "Não consegui salvar a configuração: {error}",
    note_reloaded: "Configuração recarregada.",
    error_config_default: "Erro em {file}:\n\n{error}\n\nUsando a configuração padrão.",
    error_config_kept: "Erro em {file}:\n\n{error}\n\nA configuração anterior continua valendo.",
    error_window: "Não consegui criar a janela principal.",
};

static ES: Text = Text {
    tagline: "Mouse yoke para Flight Simulator",
    simulator: "Simulador",
    link_connected: "Conectado",
    link_connecting: "Conectando…",
    link_disconnected: "Desconectado",
    link_error: "Error de conexión",
    yoke: "Yoke",
    yoke_on: "Activado",
    yoke_paused: "En pausa",
    yoke_off: "Desactivado",
    turn_on: "Activar yoke",
    turn_off: "Desactivar yoke",

    controls: "Controles",
    aileron: "Alerones",
    elevator: "Elevador",
    rudder: "Timón",
    left: "izquierda",
    right: "derecha",
    push: "empujar",
    pull: "tirar",
    centered: "centro",
    hint_off: "Yoke desactivado.",
    hint_off_key_focus: "Yoke desactivado. {key} lo activa con el simulador en primer plano.",
    hint_off_key: "Yoke desactivado. {key} lo activa.",
    hint_paused: "En pausa: el simulador no está en primer plano.",
    hint_no_link: "Ratón capturado, pero sin conexión con el simulador.",
    hint_live: "El ratón y la rueda controlan el avión.",
    center_all: "Centrar todo",
    center_rudder: "Centrar timón",

    page_axes: "Ejes",
    page_shortcuts: "Atajos",
    page_behavior: "Comportamiento",
    page_appearance: "Apariencia",

    mouse_range: "Recorrido del ratón",
    roll_sensitivity: "Sensibilidad de alerones",
    pitch_sensitivity: "Sensibilidad del elevador",
    rudder_per_notch: "Timón por paso de rueda",
    invert_roll: "Invertir alerones",
    invert_pitch: "Invertir elevador",
    invert_rudder: "Invertir timón",

    key_toggle: "Activar / desactivar el yoke",
    key_center: "Centrar yoke y timón",
    key_center_rudder: "Centrar solo el timón",
    shortcut_help: "Haz clic en un atajo y pulsa la nueva combinación. Esc cancela y Retroceso \
                    lo borra. El botón central y los laterales del ratón también sirven.",
    shortcut_scope_focused: "Los atajos de teclado solo funcionan con el simulador en primer \
                             plano, para no interferir con otros programas.",
    shortcut_scope_global: "Los atajos de teclado funcionan en cualquier programa, porque la \
                            captura no exige el simulador en primer plano.",
    press_shortcut: "Pulsa el atajo…",
    no_shortcut: "Ninguno",

    lock_cursor: "Bloquear el cursor con el yoke activado",
    center_on_disable: "Centrar yoke y timón al desactivar",
    only_when_focused: "Capturar el ratón solo con el simulador en primer plano",
    accept_injected: "Aceptar ratón sintético (Parsec, Remote Play)",
    sound: "Sonido al activar y desactivar",
    start_minimized: "Iniciar solo en la bandeja",
    sim_processes_caption: "Programas tratados como simulador (sim_processes, en el archivo de configuración)",

    language: "Idioma",
    theme: "Tema",
    theme_system: "Sistema",
    theme_dark: "Oscuro",
    theme_light: "Claro",
    tray_icon: "Icono de la bandeja",
    tray_mono: "Un color",
    tray_color: "A color",
    overlay: "Indicador en pantalla con el yoke activado",
    overlay_position: "Posición del indicador",
    overlay_size: "Tamaño del indicador",
    anchors: [
        "Arriba a la izquierda",
        "Arriba al centro",
        "Arriba a la derecha",
        "Abajo a la izquierda",
        "Abajo al centro",
        "Abajo a la derecha",
    ],

    star: "Estrella en GitHub",
    settings_file: "Configuración",
    open_log: "Abrir registro",
    restore_defaults: "Restablecer",
    reset_confirm: "¿Restablecer todos los ajustes a sus valores predeterminados?\n\nAtajos, \
                    sensibilidad, comportamiento y apariencia vuelven a sus valores originales.",

    menu_open: "Abrir DuckYoke",
    menu_settings: "Configuración",
    menu_open_file: "Abrir archivo",
    menu_reload: "Recargar desde el archivo",
    menu_exit: "Salir",

    note_in_tray: "En ejecución en la bandeja.",
    note_in_tray_key: "En ejecución en la bandeja. Con el simulador en primer plano, {key} activa \
                       y desactiva el yoke.",
    note_still_running: "DuckYoke sigue activo en la bandeja. Haz clic en el icono para abrirlo.",
    note_shortcut_taken: "Atajo en uso por otro programa: {keys}",
    note_save_failed: "No se pudo guardar la configuración: {error}",
    note_reloaded: "Configuración recargada.",
    error_config_default: "Error en {file}:\n\n{error}\n\nSe usa la configuración predeterminada.",
    error_config_kept: "Error en {file}:\n\n{error}\n\nLa configuración anterior sigue en uso.",
    error_window: "No se pudo crear la ventana principal.",
};

static FR: Text = Text {
    tagline: "Mouse yoke pour Flight Simulator",
    simulator: "Simulateur",
    link_connected: "Connecté",
    link_connecting: "Connexion…",
    link_disconnected: "Déconnecté",
    link_error: "Erreur de connexion",
    yoke: "Yoke",
    yoke_on: "Activé",
    yoke_paused: "En pause",
    yoke_off: "Désactivé",
    turn_on: "Activer",
    turn_off: "Désactiver",

    controls: "Commandes",
    aileron: "Ailerons",
    elevator: "Profondeur",
    rudder: "Palonnier",
    left: "gauche",
    right: "droite",
    push: "pousser",
    pull: "tirer",
    centered: "centre",
    hint_off: "Yoke désactivé.",
    hint_off_key_focus: "Yoke désactivé. {key} l'active quand le simulateur est au premier plan.",
    hint_off_key: "Yoke désactivé. {key} l'active.",
    hint_paused: "En pause : le simulateur n'est pas au premier plan.",
    hint_no_link: "Souris capturée, mais pas de connexion au simulateur.",
    hint_live: "La souris et la molette pilotent l'avion.",
    center_all: "Tout centrer",
    center_rudder: "Centrer palonnier",

    page_axes: "Axes",
    page_shortcuts: "Raccourcis",
    page_behavior: "Comportement",
    page_appearance: "Apparence",

    mouse_range: "Course de la souris",
    roll_sensitivity: "Sensibilité des ailerons",
    pitch_sensitivity: "Sensibilité de profondeur",
    rudder_per_notch: "Palonnier par cran de molette",
    invert_roll: "Inverser les ailerons",
    invert_pitch: "Inverser la profondeur",
    invert_rudder: "Inverser le palonnier",

    key_toggle: "Activer / désactiver le yoke",
    key_center: "Centrer yoke et palonnier",
    key_center_rudder: "Centrer le palonnier seul",
    shortcut_help: "Cliquez sur un raccourci, puis appuyez sur la nouvelle combinaison. Échap \
                    annule et Retour arrière l'efface. Le bouton du milieu et les boutons \
                    latéraux de la souris conviennent aussi.",
    shortcut_scope_focused: "Les raccourcis clavier ne fonctionnent que lorsque le simulateur \
                             est au premier plan, pour ne pas gêner les autres programmes.",
    shortcut_scope_global: "Les raccourcis clavier fonctionnent dans tous les programmes, car la \
                            capture n'exige pas le simulateur au premier plan.",
    press_shortcut: "Appuyez sur le raccourci…",
    no_shortcut: "Aucun",

    lock_cursor: "Bloquer le curseur quand le yoke est activé",
    center_on_disable: "Centrer yoke et palonnier à la désactivation",
    only_when_focused: "Capturer la souris seulement avec le simulateur au premier plan",
    accept_injected: "Accepter la souris synthétique (Parsec, Remote Play)",
    sound: "Son à l'activation et à la désactivation",
    start_minimized: "Démarrer dans la zone de notification",
    sim_processes_caption: "Programmes traités comme le simulateur (sim_processes, dans le fichier de configuration)",

    language: "Langue",
    theme: "Thème",
    theme_system: "Système",
    theme_dark: "Sombre",
    theme_light: "Clair",
    tray_icon: "Icône de notification",
    tray_mono: "Une couleur",
    tray_color: "Couleurs",
    overlay: "Indicateur à l'écran quand le yoke est activé",
    overlay_position: "Position de l'indicateur",
    overlay_size: "Taille de l'indicateur",
    anchors: [
        "En haut à gauche",
        "En haut au centre",
        "En haut à droite",
        "En bas à gauche",
        "En bas au centre",
        "En bas à droite",
    ],

    star: "Étoile sur GitHub",
    settings_file: "Configuration",
    open_log: "Journal",
    restore_defaults: "Réinitialiser",
    reset_confirm: "Rétablir tous les réglages par défaut ?\n\nRaccourcis, sensibilité, \
                    comportement et apparence reprennent leurs valeurs d'origine.",

    menu_open: "Ouvrir DuckYoke",
    menu_settings: "Configuration",
    menu_open_file: "Ouvrir le fichier",
    menu_reload: "Recharger depuis le fichier",
    menu_exit: "Quitter",

    note_in_tray: "En cours d'exécution dans la zone de notification.",
    note_in_tray_key: "En cours d'exécution dans la zone de notification. Simulateur au premier \
                       plan, {key} active et désactive le yoke.",
    note_still_running: "DuckYoke reste actif dans la zone de notification. Cliquez sur l'icône \
                         pour l'ouvrir.",
    note_shortcut_taken: "Raccourci déjà utilisé par un autre programme : {keys}",
    note_save_failed: "Impossible d'enregistrer la configuration : {error}",
    note_reloaded: "Configuration rechargée.",
    error_config_default: "Erreur dans {file} :\n\n{error}\n\nLa configuration par défaut est utilisée.",
    error_config_kept: "Erreur dans {file} :\n\n{error}\n\nLa configuration précédente reste en vigueur.",
    error_window: "Impossible de créer la fenêtre principale.",
};

static DE: Text = Text {
    tagline: "Maus-Yoke für den Flight Simulator",
    simulator: "Simulator",
    link_connected: "Verbunden",
    link_connecting: "Verbinde…",
    link_disconnected: "Nicht verbunden",
    link_error: "Verbindungsfehler",
    yoke: "Yoke",
    yoke_on: "Ein",
    yoke_paused: "Pausiert",
    yoke_off: "Aus",
    turn_on: "Yoke ein",
    turn_off: "Yoke aus",

    controls: "Steuerung",
    aileron: "Querruder",
    elevator: "Höhenruder",
    rudder: "Seitenruder",
    left: "links",
    right: "rechts",
    push: "drücken",
    pull: "ziehen",
    centered: "Mitte",
    hint_off: "Yoke aus.",
    hint_off_key_focus: "Yoke aus. {key} schaltet ihn ein, wenn der Simulator im Vordergrund ist.",
    hint_off_key: "Yoke aus. {key} schaltet ihn ein.",
    hint_paused: "Pausiert: Der Simulator ist nicht im Vordergrund.",
    hint_no_link: "Maus erfasst, aber keine Verbindung zum Simulator.",
    hint_live: "Maus und Mausrad steuern das Flugzeug.",
    center_all: "Zentrieren",
    center_rudder: "Nur Seitenruder",

    page_axes: "Achsen",
    page_shortcuts: "Tastenkürzel",
    page_behavior: "Verhalten",
    page_appearance: "Darstellung",

    mouse_range: "Mausweg",
    roll_sensitivity: "Querruder-Empfindlichkeit",
    pitch_sensitivity: "Höhenruder-Empfindlichkeit",
    rudder_per_notch: "Seitenruder pro Mausrad-Raste",
    invert_roll: "Querruder umkehren",
    invert_pitch: "Höhenruder umkehren",
    invert_rudder: "Seitenruder umkehren",

    key_toggle: "Yoke ein- / ausschalten",
    key_center: "Yoke und Seitenruder zentrieren",
    key_center_rudder: "Nur Seitenruder zentrieren",
    shortcut_help: "Klicke auf ein Tastenkürzel und drücke die neue Kombination. Esc bricht ab, \
                    die Rücktaste löscht. Die mittlere Maustaste und die Seitentasten gehen auch.",
    shortcut_scope_focused: "Tastenkürzel gelten nur, wenn der Simulator im Vordergrund ist. So \
                             stören sie keine anderen Programme.",
    shortcut_scope_global: "Tastenkürzel gelten in jedem Programm, weil die Erfassung den \
                            Simulator nicht im Vordergrund verlangt.",
    press_shortcut: "Tastenkürzel drücken…",
    no_shortcut: "Keins",

    lock_cursor: "Mauszeiger sperren, solange der Yoke ein ist",
    center_on_disable: "Yoke und Seitenruder beim Ausschalten zentrieren",
    only_when_focused: "Maus nur erfassen, wenn der Simulator im Vordergrund ist",
    accept_injected: "Synthetische Mauseingaben annehmen (Parsec, Remote Play)",
    sound: "Ton beim Ein- und Ausschalten",
    start_minimized: "Nur im Infobereich starten",
    sim_processes_caption: "Programme, die als Simulator gelten (sim_processes, in der Einstellungsdatei)",

    language: "Sprache",
    theme: "Design",
    theme_system: "System",
    theme_dark: "Dunkel",
    theme_light: "Hell",
    tray_icon: "Symbol im Infobereich",
    tray_mono: "Einfarbig",
    tray_color: "Farbig",
    overlay: "Bildschirmanzeige, solange der Yoke ein ist",
    overlay_position: "Position der Anzeige",
    overlay_size: "Größe der Anzeige",
    anchors: ["Oben links", "Oben Mitte", "Oben rechts", "Unten links", "Unten Mitte", "Unten rechts"],

    star: "Stern auf GitHub",
    settings_file: "Einstellungsdatei",
    open_log: "Protokoll",
    restore_defaults: "Zurücksetzen",
    reset_confirm: "Alle Einstellungen auf die Standardwerte zurücksetzen?\n\nTastenkürzel, \
                    Empfindlichkeit, Verhalten und Darstellung erhalten wieder ihre \
                    ursprünglichen Werte.",

    menu_open: "DuckYoke öffnen",
    menu_settings: "Einstellungen",
    menu_open_file: "Datei öffnen",
    menu_reload: "Aus Datei neu laden",
    menu_exit: "Beenden",

    note_in_tray: "Läuft im Infobereich.",
    note_in_tray_key: "Läuft im Infobereich. Ist der Simulator im Vordergrund, schaltet {key} den \
                       Yoke ein und aus.",
    note_still_running: "DuckYoke läuft im Infobereich weiter. Klicke auf das Symbol, um es zu öffnen.",
    note_shortcut_taken: "Tastenkürzel wird schon von einem anderen Programm verwendet: {keys}",
    note_save_failed: "Die Einstellungen konnten nicht gespeichert werden: {error}",
    note_reloaded: "Einstellungen neu geladen.",
    error_config_default: "Fehler in {file}:\n\n{error}\n\nDie Standardeinstellungen werden verwendet.",
    error_config_kept: "Fehler in {file}:\n\n{error}\n\nDie bisherigen Einstellungen gelten weiter.",
    error_window: "Das Hauptfenster konnte nicht erstellt werden.",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for lang in Lang::ALL {
            assert_eq!(Lang::parse(lang.code()), Some(lang));
        }
        assert_eq!(Lang::parse("PT-br"), Some(Lang::PtBr));
        assert_eq!(Lang::parse("klingon"), None);
    }

    #[test]
    fn fill_replaces_placeholders() {
        assert_eq!(fill("{key} turns it on", &[("key", "F8")]), "F8 turns it on");
        assert_eq!(fill("{a}{b}", &[("a", "1"), ("b", "2")]), "12");
    }

    /// Every language keeps the placeholders the code fills in.
    #[test]
    fn translations_keep_placeholders() {
        for lang in Lang::ALL {
            let t = lang.text();
            for (text, placeholders) in [
                (t.hint_off_key_focus, &["{key}"][..]),
                (t.hint_off_key, &["{key}"]),
                (t.note_in_tray_key, &["{key}"]),
                (t.note_shortcut_taken, &["{keys}"]),
                (t.note_save_failed, &["{error}"]),
                (t.error_config_default, &["{file}", "{error}"]),
                (t.error_config_kept, &["{file}", "{error}"]),
            ] {
                for placeholder in placeholders {
                    assert!(text.contains(placeholder), "{lang:?}: {text:?} lacks {placeholder}");
                }
            }
        }
    }
}
