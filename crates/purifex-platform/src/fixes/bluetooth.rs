//! Switching a Bluetooth adapter off and on, with `pnputil` of Windows (it needs an
//! administrator). The state is read from the list of devices.

use std::os::windows::process::CommandExt;

use purifex_domain::bluetooth::{Choice, OFF, ON};
use purifex_domain::device::{Device, Health};
use purifex_domain::fix::SettingValue;
use purifex_domain::ports::SystemInventory;
use purifex_domain::windows_tools::WindowsTool;

use crate::inventory::SetupApiInventory;
use crate::system_tools;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// `pnputil` did it and Windows finishes at the next restart.
const NEEDS_RESTART: i32 = 3010;

fn value_of(devices: &[Device], off: &str) -> Result<SettingValue, String> {
    let device = devices
        .iter()
        .find(|d| d.instance_id.eq_ignore_ascii_case(off))
        .ok_or("ese adaptador ya no está en el equipo")?;
    let text = match device.health() {
        Health::Disabled => OFF,
        _ => ON,
    };
    Ok(SettingValue::Text(text.into()))
}

pub(super) fn current(choice: &Choice) -> Result<SettingValue, String> {
    value_of(&SetupApiInventory.devices()?, &choice.off)
}

pub(super) fn set(choice: &Choice, value: &SettingValue) -> Result<(), String> {
    match value {
        SettingValue::Text(text) if text == OFF => {
            pnputil("/disable-device", &choice.off)?;
            // The one that stays was refused while the other held the place: it starts again.
            if let Err(error) = pnputil("/restart-device", &choice.keep) {
                purifex_domain::log_warn!("restarting the adapter that stays: {error}");
            }
            Ok(())
        }
        SettingValue::Text(text) if text == ON => pnputil("/enable-device", &choice.off),
        other => Err(format!("valor que no se entiende: {other}")),
    }
}

fn pnputil(action: &str, instance: &str) -> Result<(), String> {
    let output = system_tools::command(WindowsTool::Pnputil)
        .args([action, instance])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("no se pudo ejecutar pnputil: {e}"))?;
    match output.status.code() {
        Some(0 | NEEDS_RESTART) => Ok(()),
        code => Err(format!(
            "Windows no lo permitió (hace falta ser administrador; código {})",
            code.unwrap_or(-1)
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_adapter_is_off_only_when_windows_says_it_was_switched_off() {
        let device = |problem| Device {
            instance_id: r"USB\A".into(),
            problem,
            ..Default::default()
        };
        let read = |problem| value_of(&[device(problem)], r"usb\a").unwrap();
        assert_eq!(read(Some(22)), SettingValue::Text(OFF.into()));
        assert_eq!(read(Some(31)), SettingValue::Text(ON.into()));
        assert!(value_of(&[], r"USB\A").is_err());
    }
}
