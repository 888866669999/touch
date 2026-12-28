use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "Touch";
/// The command the Run entry holds: this executable, started headless in the background at sign-in.
fn autostart_command(exe: &std::path::Path) -> String {
    format!("\"{}\" --background", exe.display())
}
fn run_value() -> std::io::Result<Option<String>> {
    match RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>(VALUE))
    {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn autostart() -> bool {
    matches!(run_value(), Ok(Some(_)))
}
pub fn set_autostart(on: bool) -> std::io::Result<()> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_SET_VALUE)?;
    if on {
        key.set_value(VALUE, &autostart_command(&std::env::current_exe()?))
    } else {
        match key.delete_value(VALUE) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
}
/// The executable a Run entry starts: the quoted path, or everything before the first space.
fn command_exe(command: &str) -> &str {
    match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        None => command.split(' ').next().unwrap_or(command),
    }
}
/// Points the Run entry at the running executable when the one it names is gone, for example after the
/// folder was moved. An entry that still works is left alone, so running a second copy (a build from
/// source, say) doesn't take over autostart. Does nothing when autostart is off.
pub fn sync_autostart() {
    let Ok(Some(value)) = run_value() else {
        return;
    };
    if std::path::Path::new(command_exe(&value)).exists() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let command = autostart_command(&exe);
    if value != command
        && let Ok(key) =
            RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_SET_VALUE)
    {
        let _ = key.set_value(VALUE, &command);
    }
}
pub fn appearance() -> (bool, u32) {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let light = hk
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .unwrap_or(1)
        != 0;
    let abgr = hk
        .open_subkey(r"Software\Microsoft\Windows\DWM")
        .and_then(|k| k.get_value::<u32, _>("AccentColor"))
        .unwrap_or(0xffc06700);
    let light = match std::env::var("TRACKPAD_GESTURES_THEME").as_deref() {
        Ok("light") => true,
        Ok("dark") => false,
        _ => light,
    };
    (
        light,
        ((abgr & 255) << 16) | (abgr & 0xff00) | ((abgr >> 16) & 255),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn autostart_command_quotes_the_path_and_starts_in_background() {
        assert_eq!(
            autostart_command(std::path::Path::new(r"C:\Program Files\Touch\touch.exe")),
            r#""C:\Program Files\Touch\touch.exe" --background"#
        );
        assert_eq!(
            autostart_command(std::path::Path::new(r"D:\touch\touch.exe")),
            r#""D:\touch\touch.exe" --background"#
        );
    }
    #[test]
    fn command_exe_finds_the_executable() {
        assert_eq!(
            command_exe(r#""C:\Program Files\Touch\touch.exe" --background"#),
            r"C:\Program Files\Touch\touch.exe"
        );
        assert_eq!(
            command_exe(r"D:\touch\touch.exe --background"),
            r"D:\touch\touch.exe"
        );
    }
}
