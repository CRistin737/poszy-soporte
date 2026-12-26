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
        return Some(match key {
            "poszy-install" => {
                desktop::install();
                "".to_owned()
            }
            "poszy-connected" => {
                let answer = if crate::ipc::poszy_is_connected() { "Y" } else { "N" };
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
