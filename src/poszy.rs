//! Poszy Soporte: versión modificada de RustDesk (AGPL-3.0), diciembre de 2026.
//! Nombre, servidor y opciones fijas. Se aplica en cada proceso (ventana,
//! servicio, servidor y aviso) a través de `load_custom_client`.

#[cfg(windows)]
use hbb_common::log;
use hbb_common::config;

/// Nombre interno: servicio, carpetas y ejecutable. Windows exige que no tenga espacios.
pub const APP_NAME: &str = "PoszySoporte";
/// Nombre que ve la persona.
pub const DISPLAY_NAME: &str = "Poszy Soporte";

// Entran al compilar (variables del repositorio); sin ellas no compila.
const HOST: &str = match option_env!("POSZY_HOST") {
    Some(v) if !v.is_empty() => v,
    _ => panic!("Falta POSZY_HOST al compilar"),
};
const KEY: &str = match option_env!("POSZY_KEY") {
    Some(v) if !v.is_empty() => v,
    _ => panic!("Falta POSZY_KEY al compilar"),
};

/// Sin caracteres que se confundan al dictarlos (0 O 1 l I).
const PASSWORD_CHARS: &[u8] = b"23456789abcdefghijkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ";
/// Consentimiento: "" sin responder, "pending" falta crear la clave, "yes", "no".
const OPTION_CONSENT: &str = "poszy-consent";

pub fn display_name(app_name: &str) -> String {
    if app_name == APP_NAME {
        DISPLAY_NAME.to_owned()
    } else {
        app_name.to_owned()
    }
}

fn fill(target: &std::sync::RwLock<std::collections::HashMap<String, String>>, values: &[(&str, &str)]) {
    let mut map = target.write().unwrap();
    for (k, v) in values {
        map.insert((*k).to_owned(), (*v).to_owned());
    }
}

pub fn apply() {
    *config::APP_NAME.write().unwrap() = APP_NAME.to_owned();
    fill(
        &config::HARD_SETTINGS,
        &[
            ("conn-type", "incoming"),
            ("disable-settings", "Y"),
            ("disable-ab", "Y"),
            ("disable-account", "Y"),
        ],
    );
    fill(
        &config::OVERWRITE_SETTINGS,
        &[
            ("custom-rendezvous-server", HOST),
            ("key", KEY),
            ("relay-server", ""),
            ("api-server", ""),
            ("access-mode", "custom"),
            ("enable-keyboard", "Y"),
            ("enable-clipboard", "Y"),
            ("enable-file-transfer", "Y"),
            ("enable-remote-restart", "Y"),
            ("enable-remote-printer", "Y"),
            ("enable-privacy-mode", "N"),
            ("enable-block-input", "N"),
            ("enable-record-session", "N"),
            ("enable-tunnel", "N"),
            ("enable-camera", "N"),
            ("enable-terminal", "N"),
            ("enable-audio", "N"),
            ("enable-lan-discovery", "N"),
            ("direct-server", "N"),
            ("allow-remote-config-modification", "N"),
            ("allow-auto-record-incoming", "N"),
            ("allow-auto-update", "N"),
            ("enable-trusted-devices", "N"),
            // Nunca se entra con un clic en «Aceptar»: siempre con clave.
            ("approve-mode", "password"),
            ("verification-method", "use-both-passwords"),
            ("temporary-password-length", "6"),
            ("allow-numeric-one-time-password", "Y"),
            ("allow-hide-cm", "N"),
        ],
    );
    fill(
        &config::OVERWRITE_LOCAL_SETTINGS,
        &[("lang", "es"), ("enable-check-update", "N")],
    );
    fill(
        &config::BUILTIN_SETTINGS,
        &[
            ("disable-change-id", "Y"),
            ("disable-unlock-pin", "Y"),
            ("hide-stop-service", "Y"),
            ("hide-help-cards", "Y"),
            ("hide-tray", "N"),
            ("allow-deep-link-password", "N"),
            ("allow-deep-link-server-settings", "N"),
            ("enable-perm-change-in-accept-window", "N"),
        ],
    );
    // Un proxy guardado desviaría la conexión: se borra antes de usar la red.
    config::Config::set_socks(None);
    // Sin instalar solo vale la clave temporal, aunque el archivo traiga otra.
    #[cfg(windows)]
    if !crate::platform::windows::is_installed() {
        fill(
            &config::OVERWRITE_SETTINGS,
            &[("verification-method", "use-temporary-password")],
        );
    }
}

#[cfg(windows)]
fn installed_exe() -> String {
    crate::platform::windows::get_install_info().3
}

/// Para una copia descargada: la pregunta la responde el programa instalado.
/// Cualquier fallo cuenta como «hay alguien conectado».
#[cfg(windows)]
pub fn installed_says_connected() -> bool {
    !std::process::Command::new(installed_exe())
        .arg("--poszy-connected")
        .status()
        .is_ok_and(|status| status.code() == Some(0))
}

#[cfg(windows)]
pub fn command_line(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        Some("--poszy-connected") => {
            std::process::exit(if crate::ipc::poszy_is_connected() {
                1
            } else {
                0
            });
        }
        Some("--poszy-grant") => {
            if crate::platform::windows::is_elevated(None).unwrap_or(false)
                && !crate::ipc::poszy_is_connected()
            {
                if let Err(err) = crate::platform::windows::poszy_arm_first_key() {
                    log::error!("Failed to grant the permission: {err}");
                }
            }
            true
        }
        _ => false,
    }
}

#[cfg(windows)]
pub fn tell_connected() {
    win32::tell("Hay alguien conectado. Corta la conexión y vuelve a abrir este archivo.");
}

/// Ya instalado y abren otra copia: si es más nueva se ofrece actualizar; si no, se abre
/// la instalada. Las fechas de compilación («AAAA-MM-DD HH:MM») se ordenan como texto.
#[cfg(windows)]
pub fn handle_other_copy() -> bool {
    use crate::platform::windows;
    if !windows::is_installed() || windows::is_cur_exe_the_installed() {
        return false;
    }
    if crate::BUILD_DATE > windows::get_reg("BuildDate").as_str()
        && win32::ask("Hay una versión nueva de Poszy Soporte.\n\n¿Actualizar ahora?")
    {
        if crate::ipc::poszy_is_connected() {
            tell_connected();
            return true;
        }
        // Windows pide el «Sí»; el proceso elevado hace la actualización.
        if matches!(windows::elevate("--update"), Ok(true)) {
            return true;
        }
        win32::tell("No se actualizó. Vuelve a abrir este archivo y responde «Sí» a Windows.");
    }
    if let Err(err) = std::process::Command::new(installed_exe()).spawn() {
        log::error!("Failed to open the installed program: {err}");
    }
    true
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn new_password() -> String {
    use hbb_common::rand::{rngs::OsRng, Rng};
    let mut rng = OsRng;
    // Tres grupos de cuatro: 12 caracteres al azar, unos 70 bits.
    (0..3)
        .map(|_| {
            (0..4)
                .map(|_| PASSWORD_CHARS[rng.gen_range(0..PASSWORD_CHARS.len())] as char)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// Portapapeles fuera del historial y la nube de Windows, y ventana fuera de las capturas.
#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn SetWindowDisplayAffinity(window: *mut c_void, affinity: u32) -> i32;
        fn OpenClipboard(owner: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn CloseClipboard() -> i32;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
        fn SetClipboardData(format: u32, data: *mut c_void) -> *mut c_void;
        fn MessageBoxW(
            owner: *mut c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(memory: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(memory: *mut c_void) -> i32;
        fn GlobalFree(memory: *mut c_void) -> *mut c_void;
    }

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 2;
    const WDA_NONE: u32 = 0;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x11;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn main_window() -> *mut c_void {
        let class = wide(crate::platform::windows::FLUTTER_RUNNER_WIN32_WINDOW_CLASS);
        let title = wide(super::DISPLAY_NAME);
        unsafe { FindWindowW(class.as_ptr(), title.as_ptr()) }
    }

    fn message(text: &str, kind: u32) -> i32 {
        let (text, title) = (wide(text), wide(super::DISPLAY_NAME));
        // MB_SETFOREGROUND: que no quede escondido detrás de otra ventana.
        let kind = kind | 0x10000;
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), kind) }
    }

    /// Sí / No, con icono de pregunta.
    pub fn ask(text: &str) -> bool {
        message(text, 0x4 | 0x20) == 6
    }

    pub fn tell(text: &str) {
        message(text, 0x40);
    }

    pub fn hide_from_capture(hide: bool) -> bool {
        let window = main_window();
        let affinity = if hide {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        !window.is_null() && unsafe { SetWindowDisplayAffinity(window, affinity) } != 0
    }

    // El portapapeles abierto se queda con la memoria solo si `SetClipboardData` la acepta.
    unsafe fn put<T: Copy>(format: u32, data: &[T]) -> bool {
        let memory = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(data));
        if memory.is_null() {
            return false;
        }
        let target = GlobalLock(memory) as *mut T;
        if !target.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), target, data.len());
            GlobalUnlock(memory);
            if !SetClipboardData(format, memory).is_null() {
                return true;
            }
        }
        GlobalFree(memory);
        false
    }

    pub fn copy_private(text: &str) -> bool {
        let window = main_window();
        if window == null_mut() {
            return false;
        }
        unsafe {
            if OpenClipboard(window) == 0 {
                return false;
            }
            EmptyClipboard();
            // Primero las marcas: sin ellas no se escribe el texto.
            let marked = [
                "ExcludeClipboardContentFromMonitorProcessing",
                "CanIncludeInClipboardHistory",
                "CanUploadToCloudClipboard",
            ]
            .iter()
            .all(|name| put(RegisterClipboardFormatW(wide(name).as_ptr()), &[0u32]));
            let ok = marked && put(CF_UNICODETEXT, &wide(text));
            CloseClipboard();
            ok
        }
    }
}

#[cfg(windows)]
mod desktop {
    use super::*;
    use std::sync::atomic::{AtomicU8, Ordering};

    const IDLE: u8 = 0;
    const RUNNING: u8 = 1;
    const FAILED: u8 = 2;
    static INSTALL: AtomicU8 = AtomicU8::new(IDLE);

    /// Instala como servicio. Si sale bien, este proceso termina y abre el instalado;
    /// si la persona dice «No» a Windows, la ventana sigue abierta.
    pub fn install() {
        if INSTALL.swap(RUNNING, Ordering::SeqCst) == RUNNING {
            return;
        }
        std::thread::spawn(|| {
            let options = crate::platform::windows::get_silent_install_options(Some(true));
            match crate::platform::windows::install_me(options, "".to_owned(), false, false) {
                Ok(()) => std::process::exit(0),
                Err(err) => {
                    log::error!("Installation failed: {err:#}");
                    INSTALL.store(FAILED, Ordering::SeqCst);
                }
            }
        });
    }

    pub fn install_state() -> &'static str {
        match INSTALL.load(Ordering::SeqCst) {
            RUNNING => "running",
            FAILED => "failed",
            _ => "",
        }
    }

    /// Crea la clave permanente y la devuelve UNA sola vez; vacío si todavía no se puede.
    /// No se guarda en claro ni se escribe en los registros.
    pub fn take_new_key() -> String {
        if config::LocalConfig::get_option(OPTION_CONSENT) != "pending" {
            return "".to_owned();
        }
        // Debe guardarla el servicio; si este proceso hace de servidor, se perdería.
        if !crate::platform::windows::is_self_service_running()
            || crate::common::is_server_running()
            || crate::ipc::poszy_is_connected()
        {
            return "".to_owned();
        }
        let password = new_password();
        match crate::ipc::set_permanent_password_with_ack(password.clone()) {
            Ok(true) => {
                config::LocalConfig::set_option(OPTION_CONSENT.to_owned(), "yes".to_owned());
                password
            }
            _ => "".to_owned(),
        }
    }

    /// Borra la clave permanente. El servicio además corta las sesiones abiertas.
    pub fn revoke() -> bool {
        let ok = matches!(
            crate::ipc::set_permanent_password_with_ack("".to_owned()),
            Ok(true)
        );
        if ok {
            config::LocalConfig::set_option(OPTION_CONSENT.to_owned(), "no".to_owned());
        }
        ok
    }
}

/// Órdenes de la pantalla de Poszy (llegan por `main_get_common`).
pub fn command(key: &str) -> Option<String> {
    #[cfg(windows)]
    {
        if let Some(text) = key.strip_prefix("poszy-copy:") {
            let copied = !crate::ipc::poszy_is_connected() && win32::copy_private(text);
            return Some(if copied { "Y" } else { "N" }.to_owned());
        }
        return Some(match key {
            "poszy-hide" | "poszy-show" => {
                win32::hide_from_capture(key == "poszy-hide");
                "".to_owned()
            }
            "poszy-install" => {
                desktop::install();
                "".to_owned()
            }
            "poszy-connected" => {
                let answer = if crate::ipc::poszy_is_connected() { "Y" } else { "N" };
                answer.to_owned()
            }
            "poszy-grant" => {
                // Ya instalado: Windows pide el «Sí» antes de crear la clave.
                let granted = crate::platform::windows::run_uac(&installed_exe(), "--poszy-grant");
                let answer = if matches!(granted, Ok(true)) { "Y" } else { "N" };
                answer.to_owned()
            }
            "poszy-install-state" => desktop::install_state().to_owned(),
            "poszy-new-key" => desktop::take_new_key(),
            "poszy-revoke" => {
                let answer = if desktop::revoke() { "Y" } else { "N" };
                answer.to_owned()
            }
            _ => return None,
        });
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        None
    }
}
