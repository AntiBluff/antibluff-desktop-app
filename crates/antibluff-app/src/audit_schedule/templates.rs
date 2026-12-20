//! OS job templates: launchd plist, systemd service/timer, and Windows Task XML.
//!
//! Each generator is compiled for its own platform plus test builds; on other
//! platforms the installer never runs, so the template would be dead code.

#[cfg(test)]
use std::path::{Path, PathBuf};

#[cfg(any(target_os = "linux", target_os = "windows", test))]
use antibluff_ipc::APP_NAME;
use antibluff_ipc::antibluff_home_dir;
#[cfg(any(target_os = "macos", test))]
use antibluff_ipc::launchd_audit_label;
#[cfg(any(target_os = "linux", test))]
use antibluff_ipc::systemd_audit_unit;
#[cfg(test)]
use antibluff_ipc::{APP_NAME_SLUG, home_dir_name};

/// The launchd agent plist: daily at the chosen time, with `RunAtLoad` so a login retries a slot missed while the Mac was off.
#[cfg(any(target_os = "macos", test))]
pub(super) fn launchd_plist(exe: &str, minutes: u16) -> String {
    let hour = minutes / 60;
    let minute = minutes % 60;
    let log = antibluff_home_dir().join("audit.log");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{label}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
    <string>--scheduled-audit</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>StartCalendarInterval</key>
  <dict>
    <key>Hour</key>
    <integer>{hour}</integer>
    <key>Minute</key>
    <integer>{minute}</integer>
  </dict>
  <key>StandardOutPath</key>
  <string>{log}</string>
  <key>StandardErrorPath</key>
  <string>{log}</string>
</dict>
</plist>
"#,
        label = launchd_audit_label(),
        exe = xml_escape(exe),
        log = xml_escape(&log.display().to_string()),
    )
}

/// The oneshot service unit that runs `--scheduled-audit`.
#[cfg(any(target_os = "linux", test))]
pub(super) fn systemd_service(exe: &str) -> String {
    format!(
        "[Unit]\nDescription={APP_NAME} daily audit\n\n[Service]\nType=oneshot\nExecStart={exe} --scheduled-audit\n"
    )
}

/// The user timer that fires daily at the chosen time; `Persistent=true` replays a fire missed while the machine was off.
#[cfg(any(target_os = "linux", test))]
pub(super) fn systemd_timer(minutes: u16) -> String {
    let hour = minutes / 60;
    let minute = minutes % 60;
    format!(
        "[Unit]\nDescription={APP_NAME} daily audit\n\n[Timer]\nOnCalendar=*-*-* {hour:02}:{minute:02}:00\nPersistent=true\nUnit={unit}.service\n\n[Install]\nWantedBy=timers.target\n",
        unit = systemd_audit_unit(),
    )
}

/// The Task Scheduler definition: daily at the chosen time, at logon, and with `StartWhenAvailable` to catch up a missed start.
#[cfg(any(target_os = "windows", test))]
pub(super) fn windows_task_xml(exe: &str, minutes: u16) -> String {
    let hour = minutes / 60;
    let minute = minutes % 60;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>{APP_NAME} daily library audit</Description>
  </RegistrationInfo>
  <Triggers>
    <CalendarTrigger>
      <StartBoundary>2000-01-01T{hour:02}:{minute:02}:00</StartBoundary>
      <Enabled>true</Enabled>
      <ScheduleByDay>
        <DaysInterval>1</DaysInterval>
      </ScheduleByDay>
    </CalendarTrigger>
    <LogonTrigger>
      <Enabled>true</Enabled>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <StartWhenAvailable>true</StartWhenAvailable>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>--scheduled-audit</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
        exe = xml_escape(exe),
    )
}

/// Files this installer owns. Disable deletes only these, plus the Windows task name.
#[cfg(test)]
pub(super) fn schedule_artifact_paths(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(format!(
            "Library/LaunchAgents/{}.plist",
            launchd_audit_label()
        )),
        home.join(format!(
            ".config/systemd/user/{unit}.service",
            unit = systemd_audit_unit()
        )),
        home.join(format!(
            ".config/systemd/user/{unit}.timer",
            unit = systemd_audit_unit()
        )),
        home.join(home_dir_name())
            .join(format!("{APP_NAME_SLUG}-audit-task.xml")),
    ]
}

/// Escape the characters XML forbids in text and attribute values.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_schedules_name_only_the_brand_job() {
        let plist = launchd_plist(
            &format!("/Applications/{APP_NAME}.app/Contents/MacOS/{APP_NAME_SLUG}-app"),
            9 * 60,
        );
        assert!(plist.contains(&launchd_audit_label()));
        assert!(plist.contains("<key>RunAtLoad</key>"));
        assert!(plist.contains("<key>StartCalendarInterval</key>"));
        assert!(plist.contains("<integer>9</integer>"));
        assert!(plist.contains("<integer>0</integer>"));
        assert!(plist.contains("--scheduled-audit"));

        let timer = systemd_timer(15 * 60 + 30);
        assert!(timer.contains("OnCalendar=*-*-* 15:30:00"));
        assert!(timer.contains("Persistent=true"));
        assert!(timer.contains(&format!("{}.service", systemd_audit_unit())));
        let service = systemd_service(&format!("/usr/local/bin/{APP_NAME_SLUG}-app"));
        assert!(service.contains(&format!(
            "ExecStart=/usr/local/bin/{APP_NAME_SLUG}-app --scheduled-audit"
        )));

        let task = windows_task_xml(
            &format!(r"C:\Program Files\{APP_NAME}\{APP_NAME_SLUG}-app.exe"),
            2 * 60,
        );
        assert!(task.contains("StartWhenAvailable"));
        assert!(task.contains("<LogonTrigger>"));
        assert!(task.contains("T02:00:00"));
        assert!(task.contains("--scheduled-audit"));
        assert!(task.contains("Program Files"));

        let paths = schedule_artifact_paths(Path::new("/Users/example"));
        assert!(paths.iter().all(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains(APP_NAME_SLUG))
        }));
    }
}
