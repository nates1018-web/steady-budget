//! Desktop notifications without extra libraries: Windows toast through PowerShell,
//! `notify-send` on Linux, `osascript` on macOS. Runs on a background thread.

pub fn send(title: &str, body: &str) {
    let title = title.to_string();
    let body = body.to_string();
    std::thread::spawn(move || {
        let _ = send_blocking(&title, &body);
    });
}

#[cfg(target_os = "windows")]
fn send_blocking(title: &str, body: &str) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let esc = |s: &str| s.replace('\'', "''");
    let script = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null;\
         $t = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02);\
         $x = $t.GetElementsByTagName('text');\
         $x.Item(0).AppendChild($t.CreateTextNode('{}')) > $null;\
         $x.Item(1).AppendChild($t.CreateTextNode('{}')) > $null;\
         $n = [Windows.UI.Notifications.ToastNotification]::new($t);\
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\\WindowsPowerShell\\v1.0\\powershell.exe').Show($n)",
        esc(title),
        esc(body)
    );
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|_| ())
}

#[cfg(target_os = "macos")]
fn send_blocking(title: &str, body: &str) -> std::io::Result<()> {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("display notification \"{}\" with title \"{}\"", esc(body), esc(title));
    std::process::Command::new("osascript").args(["-e", &script]).status().map(|_| ())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn send_blocking(title: &str, body: &str) -> std::io::Result<()> {
    std::process::Command::new("notify-send").args([title, body]).status().map(|_| ())
}
