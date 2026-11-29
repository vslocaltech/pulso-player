use directories::{BaseDirs, ProjectDirs, UserDirs};
use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const APP_NAME: &str = "Pulso";
pub const APP_VERSION: &str = "0.2.0";
pub const APP_PUBLISHER: &str = "Pulso Audio";
const UNINSTALL_REG_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Pulso";

/// Opciones seleccionadas por el usuario en el asistente.
#[derive(Clone, Debug)]
pub struct InstallOptions {
    pub install_dir: PathBuf,
    pub create_desktop_shortcut: bool,
    pub create_start_menu_shortcut: bool,
    pub register_in_windows: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            install_dir: default_install_dir(),
            create_desktop_shortcut: true,
            create_start_menu_shortcut: true,
            register_in_windows: true,
        }
    }
}

/// Resultado de una instalación exitosa.
#[derive(Clone, Debug)]
pub struct InstallResult {
    pub exe_path: PathBuf,
    pub install_dir: PathBuf,
}

/// Carpeta de instalación por defecto sin requerir permisos de administrador (`%LOCALAPPDATA%\Programs\Pulso`).
pub fn default_install_dir() -> PathBuf {
    if let Some(base) = BaseDirs::new() {
        return base.data_local_dir().join("Programs").join(APP_NAME);
    }
    PathBuf::from(r"C:\Pulso")
}

/// Ruta de configuración/playlists de Pulso (`%APPDATA%\reproductor\Reproductor`).
pub fn user_config_dir() -> Option<PathBuf> {
    ProjectDirs::from("com", "reproductor", "Reproductor").map(|d| d.config_dir().to_path_buf())
}

fn desktop_dir() -> Option<PathBuf> {
    UserDirs::new().and_then(|u| u.desktop_dir().map(Path::to_path_buf))
}

fn start_menu_app_dir() -> Option<PathBuf> {
    BaseDirs::new().map(|b| {
        b.data_dir()
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(APP_NAME)
    })
}

/// Ejecuta un comando oculto (sin parpadeo de consola negra en Windows).
fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Ejecuta todos los pasos de la instalación reportando progreso (`0.0..=1.0`) y mensajes.
pub fn run_install(
    opts: &InstallOptions,
    payload_gz: &[u8],
    payload_raw_bytes: u64,
    mut on_progress: impl FnMut(f32, &str),
) -> Result<InstallResult, String> {
    if opts.install_dir.as_os_str().is_empty() {
        return Err("La carpeta de instalación no puede estar vacía.".to_string());
    }

    on_progress(0.10, "Verificando procesos activos de Pulso...");
    stop_running_pulso();

    on_progress(0.22, "Creando carpeta de instalación...");
    fs::create_dir_all(&opts.install_dir)
        .map_err(|e| format!("No se pudo crear '{}': {e}", opts.install_dir.display()))?;

    let exe_path = opts.install_dir.join("Pulso.exe");
    on_progress(0.45, "Extrayendo Pulso.exe...");
    extract_gzip_payload(payload_gz, &exe_path)?;

    on_progress(0.68, "Preparando desinstalador...");
    let uninstaller_path = opts.install_dir.join("Desinstalar-Pulso.exe");
    if let Ok(current_exe) = std::env::current_exe()
        && current_exe != uninstaller_path
    {
        let _ = fs::copy(&current_exe, &uninstaller_path);
    }

    if opts.create_desktop_shortcut {
        on_progress(0.78, "Creando acceso directo en el Escritorio...");
        if let Some(desktop) = desktop_dir() {
            let lnk = desktop.join("Pulso.lnk");
            create_windows_shortcut(
                &lnk,
                &exe_path,
                &opts.install_dir,
                "",
                "Pulso — Reproductor de música local en Rust",
            )?;
        }
    }

    if opts.create_start_menu_shortcut {
        on_progress(0.86, "Agregando accesos directos al Menú Inicio...");
        if let Some(menu_dir) = start_menu_app_dir() {
            fs::create_dir_all(&menu_dir)
                .map_err(|e| format!("No se pudo crear carpeta en el Menú Inicio: {e}"))?;
            create_windows_shortcut(
                &menu_dir.join("Pulso.lnk"),
                &exe_path,
                &opts.install_dir,
                "",
                "Pulso — Reproductor de música local en Rust",
            )?;
            if uninstaller_path.is_file() {
                let _ = create_windows_shortcut(
                    &menu_dir.join("Desinstalar Pulso.lnk"),
                    &uninstaller_path,
                    &opts.install_dir,
                    "--uninstall",
                    "Desinstalar Pulso",
                );
            }
        }
    }

    if opts.register_in_windows {
        on_progress(0.94, "Registrando Pulso en Aplicaciones instaladas de Windows...");
        let size_kb = (payload_raw_bytes / 1024).max(1);
        register_in_windows_apps(&opts.install_dir, &exe_path, &uninstaller_path, size_kb)?;
    }

    on_progress(1.0, "¡Instalación completada con éxito!");

    Ok(InstallResult {
        exe_path,
        install_dir: opts.install_dir.clone(),
    })
}

/// Desinstala Pulso: borra ejecutables, accesos directos, entrada de registro y (opcional) datos.
pub fn run_uninstall(
    install_dir: &Path,
    remove_user_data: bool,
    mut on_progress: impl FnMut(f32, &str),
) -> Result<(), String> {
    on_progress(0.15, "Cerrando instancias activas de Pulso...");
    stop_running_pulso();

    on_progress(0.35, "Eliminando accesos directos...");
    if let Some(desktop) = desktop_dir() {
        let _ = fs::remove_file(desktop.join("Pulso.lnk"));
    }
    if let Some(menu_dir) = start_menu_app_dir() {
        let _ = fs::remove_dir_all(menu_dir);
    }

    on_progress(0.55, "Quitando registro de Aplicaciones instaladas...");
    let _ = hidden_command("reg")
        .args(["delete", UNINSTALL_REG_KEY, "/f"])
        .output();

    on_progress(0.75, "Eliminando archivos de la aplicación...");
    let exe_path = install_dir.join("Pulso.exe");
    if exe_path.exists() {
        fs::remove_file(&exe_path)
            .map_err(|e| format!("No se pudo eliminar '{}': {e}", exe_path.display()))?;
    }

    if remove_user_data {
        on_progress(0.88, "Eliminando playlists y configuración de usuario...");
        if let Some(cfg_dir) = user_config_dir() {
            let _ = fs::remove_dir_all(cfg_dir);
        }
    }

    on_progress(1.0, "Pulso fue desinstalado correctamente.");
    Ok(())
}

/// Programa la eliminación diferida del propio desinstalador y su carpeta al cerrar el asistente.
pub fn schedule_self_cleanup(install_dir: &Path) {
    let dir_str = install_dir.display().to_string();
    let script = format!("ping 127.0.0.1 -n 3 > nul & rmdir /S /Q \"{dir_str}\"");
    let _ = hidden_command("cmd").args(["/C", &script]).spawn();
}

/// Inicia el ejecutable instalado de Pulso.
pub fn launch_installed_app(exe_path: &Path) -> Result<(), String> {
    let mut cmd = Command::new(exe_path);
    if let Some(parent) = exe_path.parent() {
        cmd.current_dir(parent);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("No se pudo abrir '{}': {e}", exe_path.display()))
}

fn stop_running_pulso() {
    let _ = hidden_command("taskkill")
        .args(["/IM", "Pulso.exe", "/F"])
        .output();
}

fn extract_gzip_payload(payload_gz: &[u8], dest: &Path) -> Result<(), String> {
    let mut decoder = GzDecoder::new(payload_gz);
    let tmp = dest.with_extension("exe.tmp");
    let mut out = File::create(&tmp)
        .map_err(|e| format!("No se pudo crear archivo temporal '{}': {e}", tmp.display()))?;
    io::copy(&mut decoder, &mut out)
        .map_err(|e| format!("Error al descomprimir Pulso.exe: {e}"))?;
    drop(out);

    if fs::rename(&tmp, dest).is_err() {
        let _ = fs::remove_file(dest);
        fs::rename(&tmp, dest)
            .map_err(|e| format!("No se pudo escribir '{}': {e}", dest.display()))?;
    }
    Ok(())
}

fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

fn create_windows_shortcut(
    lnk_path: &Path,
    target_exe: &Path,
    working_dir: &Path,
    arguments: &str,
    description: &str,
) -> Result<(), String> {
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{}'); \
         $s.TargetPath = '{}'; \
         $s.WorkingDirectory = '{}'; \
         $s.Arguments = '{}'; \
         $s.Description = '{}'; \
         $s.IconLocation = '{},0'; \
         $s.Save()",
        ps_escape(&lnk_path.display().to_string()),
        ps_escape(&target_exe.display().to_string()),
        ps_escape(&working_dir.display().to_string()),
        ps_escape(arguments),
        ps_escape(description),
        ps_escape(&target_exe.display().to_string()),
    );

    let output = hidden_command("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .output()
        .map_err(|e| format!("No se pudo invocar PowerShell para crear acceso directo: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Error creando acceso directo: {}", stderr.trim()));
    }
    Ok(())
}

fn register_in_windows_apps(
    install_dir: &Path,
    exe_path: &Path,
    uninstaller_path: &Path,
    size_kb: u64,
) -> Result<(), String> {
    let uninstall_cmd = format!("\"{}\" --uninstall", uninstaller_path.display());
    let icon_value = format!("{},0", exe_path.display());
    let install_loc = install_dir.display().to_string();
    let size_str = size_kb.to_string();

    let entries: &[(&str, &str, &str)] = &[
        ("DisplayName", "REG_SZ", APP_NAME),
        ("DisplayVersion", "REG_SZ", APP_VERSION),
        ("Publisher", "REG_SZ", APP_PUBLISHER),
        ("InstallLocation", "REG_SZ", &install_loc),
        ("DisplayIcon", "REG_SZ", &icon_value),
        ("UninstallString", "REG_SZ", &uninstall_cmd),
        ("EstimatedSize", "REG_DWORD", &size_str),
        ("NoModify", "REG_DWORD", "1"),
        ("NoRepair", "REG_DWORD", "1"),
    ];

    for (name, kind, value) in entries {
        let out = hidden_command("reg")
            .args([
                "add",
                UNINSTALL_REG_KEY,
                "/v",
                name,
                "/t",
                kind,
                "/d",
                value,
                "/f",
            ])
            .output()
            .map_err(|e| format!("Error ejecutando reg.exe: {e}"))?;

        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(format!(
                "No se pudo registrar '{name}' en Windows: {}",
                stderr.trim()
            ));
        }
    }
    Ok(())
}

/// Detecta la carpeta instalada consultando el registro o el directorio del propio ejecutable.
pub fn detect_installed_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
        && parent.join("Pulso.exe").is_file()
    {
        return parent.to_path_buf();
    }
    default_install_dir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write;

    #[test]
    fn extract_gzip_payload_roundtrip() {
        let sample = b"MZ-pulso-test-binary-payload-1234567890";
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(sample).unwrap();
        let gz = enc.finish().unwrap();

        let dest = std::env::temp_dir().join("pulso_setup_test_extract.exe");
        let _ = fs::remove_file(&dest);

        extract_gzip_payload(&gz, &dest).unwrap();
        let read_back = fs::read(&dest).unwrap();
        let _ = fs::remove_file(&dest);

        assert_eq!(read_back, sample);
    }

    #[test]
    fn ps_escape_doubles_single_quotes() {
        assert_eq!(ps_escape("C:\\Users\\O'Brien\\Pulso"), "C:\\Users\\O''Brien\\Pulso");
    }
}
