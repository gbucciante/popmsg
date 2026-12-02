//! Notifiche: suono personalizzato e avviso del sistema operativo.
//! Tutto con gli strumenti già presenti nel sistema, senza librerie in più.

use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

/// Suona il file scelto (WAV; su Mac e Linux anche altri formati) o il suono di sistema.
pub fn play(file: &str) {
    if file.is_empty() || !std::path::Path::new(file).is_file() {
        fltk::dialog::beep(fltk::dialog::BeepType::Message);
        return;
    }
    #[cfg(windows)]
    {
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn PlaySoundW(name: *const u16, module: *mut std::ffi::c_void, flags: u32) -> i32;
        }
        use std::os::windows::ffi::OsStrExt;
        let w: Vec<u16> = std::ffi::OsStr::new(file).encode_wide().chain(Some(0)).collect();
        // SND_ASYNC | SND_NODEFAULT | SND_FILENAME
        let ok = unsafe { PlaySoundW(w.as_ptr(), std::ptr::null_mut(), 0x0001 | 0x0002 | 0x0002_0000) };
        if ok == 0 {
            fltk::dialog::beep(fltk::dialog::BeepType::Message);
        }
    }
    #[cfg(not(windows))]
    {
        let file = file.to_string();
        std::thread::spawn(move || {
            let players: &[&str] = if cfg!(target_os = "macos") { &["afplay"] } else { &["paplay", "aplay", "pw-play"] };
            for p in players {
                let r = Command::new(p).arg(&file).stdout(Stdio::null()).stderr(Stdio::null()).status();
                if matches!(r, Ok(s) if s.success()) {
                    return;
                }
            }
        });
    }
}

/// Avviso del sistema (fumetto in basso a destra su Windows, Centro notifiche su Mac).
/// Il testo passa per variabili d'ambiente o argomenti, mai dentro lo script.
pub fn system(title: &str, body: &str) {
    let title: String = title.chars().take(120).collect();
    let body: String = body.chars().take(240).collect();
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            let script = "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; \
                $n = New-Object System.Windows.Forms.NotifyIcon; \
                $n.Icon = [System.Drawing.Icon]::ExtractAssociatedIcon($env:POPMSG_EXE); \
                $n.Visible = $true; \
                $n.ShowBalloonTip(6000, $env:POPMSG_T, $env:POPMSG_B, [System.Windows.Forms.ToolTipIcon]::Info); \
                Start-Sleep -Seconds 7; $n.Dispose()";
            let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let _ = Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
                .env("POPMSG_T", &title)
                .env("POPMSG_B", if body.is_empty() { " " } else { &body })
                .env("POPMSG_EXE", exe)
                .creation_flags(NO_WINDOW)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("osascript")
                .args(["-e", "on run argv", "-e", "display notification (item 2 of argv) with title (item 1 of argv)", "-e", "end run"])
                .arg(&title)
                .arg(&body)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = Command::new("notify-send")
                .args(["-a", "POPMSG", "-i", "mail-message-new", "--"])
                .arg(&title)
                .arg(&body)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    });
}

/// Anteprima breve del testo per la notifica (prima riga, al massimo 100 caratteri).
pub fn preview(text: &str) -> String {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let mut s: String = first.chars().take(100).collect();
    if first.chars().count() > 100 || text.lines().filter(|l| !l.trim().is_empty()).count() > 1 {
        s.push('…');
    }
    s
}
