
pub fn basename(id: &str) -> &str {
    let t = id.trim_end_matches(['\\', '/']);
    match t.rfind(['\\', '/']) {
        Some(i) if i + 1 < t.len() => &t[i + 1..],
        _ if t.is_empty() => id,
        _ => t,
    }
}

pub fn has_path(id: &str) -> bool {
    basename(id) != id
}

fn slash_path(id: &str) -> String {
    id.to_lowercase().replace('/', "\\")
}

fn is_temp_path(id: &str) -> bool {
    let p = slash_path(id);
    p.contains("\\temp\\") || p.contains("\\tmp\\") || p.contains("\\windows\\installer\\")
}

fn is_windows_system_path(id: &str) -> bool {
    let p = slash_path(id);
    p.contains("\\windows\\systemapps\\")
        || p.contains("\\windows\\immersivecontrolpanel\\")
        || p.contains("\\windows\\servicing\\")
}

pub fn is_ephemeral_app(id: &str) -> bool {
    if is_temp_path(id) {
        return true;
    }
    let name = basename(id).to_lowercase();
    if name.ends_with(".tmp") || name.starts_with("unins") {
        return true;
    }
    match name.as_str() {
        "msiexec.exe" | "trustedinstaller.exe" | "tiworker.exe" | "setuphost.exe"
        | "setupprep.exe" | "installagent.exe" | "dxsetup.exe" => return true,
        _ => {}
    }
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name.as_str());
    stem.contains("setup")
        || stem.contains("installer")
        || stem.contains("install_")
        || stem.contains("vcredist")
        || stem.contains("vc_redist")
}

pub fn is_system_app(id: &str) -> bool {
    if is_windows_system_path(id) {
        return true;
    }
    let name = basename(id).to_lowercase();
    matches!(
        name.as_str(),
        "explorer.exe"
            | "searchhost.exe"
            | "searchapp.exe"
            | "searchui.exe"
            | "searchprotocolhost.exe"
            | "searchfilterhost.exe"
            | "searchindexer.exe"
            | "startmenuexperiencehost.exe"
            | "shellexperiencehost.exe"
            | "textinputhost.exe"
            | "tabtip.exe"
            | "tabtip32.exe"
            | "applicationframehost.exe"
            | "systemsettings.exe"
            | "systemsettingsbroker.exe"
            | "systemsettingsadminflows.exe"
            | "runtimebroker.exe"
            | "sihost.exe"
            | "dwm.exe"
            | "lockapp.exe"
            | "logonui.exe"
            | "ctfmon.exe"
            | "widgets.exe"
            | "widgetservice.exe"
            | "widgetboard.exe"
            | "phoneexperiencehost.exe"
            | "rundll32.exe"
            | "consent.exe"
            | "windowsinternal.composableshell.experiences.textinput.inputapp.exe"
            | "backgroundtaskhost.exe"
            | "dllhost.exe"
            | "svchost.exe"
            | "taskhostw.exe"
            | "taskhost.exe"
            | "conhost.exe"
            | "openconsole.exe"
            | "csrss.exe"
            | "winlogon.exe"
            | "wininit.exe"
            | "services.exe"
            | "lsass.exe"
            | "smss.exe"
            | "fontdrvhost.exe"
            | "wudfhost.exe"
            | "unsecapp.exe"
            | "wmiprvse.exe"
            | "pickerhost.exe"
            | "openwith.exe"
            | "launchwinapp.exe"
            | "useroobebroker.exe"
            | "useraccountbroker.exe"
            | "dataexchangehost.exe"
            | "shellhost.exe"
            | "werfault.exe"
            | "werfaultsecure.exe"
            | "wermgr.exe"
            | "msiexec.exe"
            | "trustedinstaller.exe"
            | "tiworker.exe"
            | "usoclient.exe"
            | "mousocoreworker.exe"
            | "compattelrunner.exe"
            | "setuphost.exe"
            | "setupprep.exe"
            | "securityhealthsystray.exe"
            | "securityhealthservice.exe"
            | "securityhealthhost.exe"
            | "msmpeng.exe"
            | "nissrv.exe"
            | "smartscreen.exe"
            | "control.exe"
            | "screenclippinghost.exe"
            | "gamebarpresencewriter.exe"
            | "crossdeviceresume.exe"
            | "webexperiencehost.exe"
            | "webexperiencehostapp.exe"
            | "shellappruntime.exe"
            | "atbroker.exe"
            | "utilman.exe"
            | "osk.exe"
            | "filepicker.exe"
            | "appvshnotify.exe"
            | "splwow64.exe"
            | "com.apple.finder"
            | "com.apple.dock"
            | "com.apple.systemuiserver"
            | "com.apple.controlcenter"
            | "finder"
            | "dock"
            | "systemuiserver"
            | "controlcenter"
            | "gnome-shell"
            | "plasmashell"
            | "xfce4-panel"
    )
}

pub fn is_hidden_app(id: &str) -> bool {
    is_system_app(id) || is_ephemeral_app(id)
}
