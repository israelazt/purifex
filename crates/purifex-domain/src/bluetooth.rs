//! Two Bluetooth adapters at once: Windows only runs one, and the other stays in error.
//! The fix is to switch one off; which one is for the person to choose, so both ways are
//! offered. The id of an offer names the two adapters.

use crate::device::{Device, Health};
use crate::fix::FixSpec;

/// How the ids of these fixes start.
pub const PREFIX: &str = "bt.one-adapter";
/// The two values of the setting: the adapter that gets switched off.
pub const ON: &str = "encendido";
pub const OFF: &str = "apagado";

pub const SPEC: FixSpec = FixSpec {
    id: PREFIX,
    title: "Usar un solo adaptador Bluetooth",
    undo: "Vuelve a encender el adaptador que se apagó.",
    needs_admin: true,
};

/// The two adapters of a fix, by instance id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub keep: String,
    pub off: String,
}

impl Choice {
    /// The id of the fix. The `\` of an instance id is written `/`, so the id can be
    /// handed to the program started again as an administrator.
    pub fn id(&self) -> String {
        let plain = |id: &str| id.replace('\\', "/");
        format!("{PREFIX}|{}|{}", plain(&self.keep), plain(&self.off))
    }

    pub fn of(id: &str) -> Option<Choice> {
        let mut parts = id.strip_prefix(PREFIX)?.strip_prefix('|')?.split('|');
        let (keep, off) = (parts.next()?, parts.next()?);
        let real = |id: &str| (!id.is_empty()).then(|| id.replace('/', "\\"));
        match parts.next() {
            None => Some(Choice {
                keep: real(keep)?,
                off: real(off)?,
            }),
            Some(_) => None,
        }
    }
}

/// One way of ending the clash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub id: String,
    pub title: String,
    pub evidence: String,
}

/// An adapter that is a piece of hardware, not what Windows hangs from it.
fn is_radio(device: &Device) -> bool {
    device.class.eq_ignore_ascii_case("Bluetooth") && matches!(device.bus().as_str(), "USB" | "PCI")
}

/// The name with the part of the id that tells two alike adapters apart.
fn named(device: &Device) -> String {
    match device.instance_id.split('\\').nth(1) {
        Some(model) => format!("{} [{model}]", device.name),
        None => device.name.clone(),
    }
}

/// What to offer: only when one adapter works and another is in error.
pub fn offers(devices: &[Device]) -> Vec<Offer> {
    let radios = || devices.iter().filter(|d| is_radio(d));
    let mut out = Vec::new();
    for failing in radios().filter(|d| matches!(d.health(), Health::Fault { .. })) {
        for working in radios().filter(|d| d.health() == Health::Working) {
            let code = failing.problem.unwrap_or_default();
            let seen = format!(
                "Hay dos adaptadores Bluetooth y Windows solo usa uno: {} funciona y {} está en error (código {code}).",
                named(working),
                named(failing)
            );
            out.push(offer(
                failing,
                working,
                format!("{seen} Al apagar el que funciona, el otro puede arrancar. Los dispositivos Bluetooth se desconectan y hay que emparejarlos de nuevo: ten teclado y ratón por cable."),
            ));
            out.push(offer(
                working,
                failing,
                format!(
                    "{seen} Al apagar el que falla desaparece el error y todo sigue como está."
                ),
            ));
        }
    }
    out
}

fn offer(keep: &Device, off: &Device, evidence: String) -> Offer {
    let choice = Choice {
        keep: keep.instance_id.clone(),
        off: off.instance_id.clone(),
    };
    Offer {
        id: choice.id(),
        title: format!("Bluetooth: usar {} y apagar {}", named(keep), named(off)),
        evidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn radio(id: &str, problem: Option<u32>) -> Device {
        Device {
            instance_id: id.into(),
            name: "Adapter".into(),
            class: "Bluetooth".into(),
            problem,
            ..Default::default()
        }
    }

    const NEW: &str = r"USB\VID_0BDA&PID_A728\00E0";
    const BOARD: &str = r"USB\VID_13D3&PID_3533\00E1";

    #[test]
    fn with_one_adapter_working_and_another_in_error_both_ways_out_are_offered() {
        let mut software = radio(r"BTH\MS_BTHLE\7&1", None);
        software.name = "Enumerator".into();
        let found = offers(&[radio(NEW, Some(31)), radio(BOARD, None), software]);
        assert_eq!(found.len(), 2);
        let first = Choice::of(&found[0].id).unwrap();
        assert_eq!((first.keep.as_str(), first.off.as_str()), (NEW, BOARD));
        assert!(found[0].evidence.contains("código 31"));
        assert!(found[0].title.contains("VID_0BDA&PID_A728"));
        let second = Choice::of(&found[1].id).unwrap();
        assert_eq!(second.off, NEW);
    }

    #[test]
    fn nothing_is_offered_without_a_clash() {
        for devices in [
            vec![radio(NEW, Some(31))],
            vec![radio(NEW, None), radio(BOARD, None)],
            // One already switched off: it is not in the way.
            vec![radio(NEW, None), radio(BOARD, Some(22))],
            vec![radio(NEW, Some(31)), radio(BOARD, Some(22))],
        ] {
            assert_eq!(offers(&devices), [], "{devices:?}");
        }
    }

    #[test]
    fn an_id_that_is_not_well_formed_names_no_adapters() {
        for id in [PREFIX, "bt.one-adapter|a", "bt.one-adapter|a|b|c", "x|a|b"] {
            assert_eq!(Choice::of(id), None, "{id}");
        }
        assert!(!Choice::of(&format!("{PREFIX}|a|b"))
            .unwrap()
            .id()
            .contains('\\'));
    }
}
