//! The tools about drivers: what Windows cannot resolve, and proposing the maker's page.
//! They read the devices and keep proposals; nothing is installed.

use serde_json::{json, Value};

use crate::services::Services;

pub(super) fn tools() -> Vec<Value> {
    vec![
        json!({
            "name": "list_unresolved_devices",
            "description": "Devices of this PC that need a driver (none, faulty, or an old one from the maker) and that Windows Update and the makers' catalogs do not cover. Each has its hardware ids, the installed version and why it is listed. Asks Windows Update first, so it can take up to a minute. Read only.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "submit_candidate",
            "description": "Propose the official page where a driver for one device can be got. Purifex accepts only https pages of known manufacturers, newer than the installed driver; anything else is rejected with the reason. A proposal is kept for the user to see; nothing is downloaded or installed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "device": { "type": "string", "description": "instance_id from list_unresolved_devices" },
                    "url": { "type": "string", "description": "https page of the manufacturer where the driver is offered" },
                    "version": { "type": "string", "description": "driver version offered, like 6.0.9.7000" },
                    "title": { "type": "string", "description": "short name of the driver" }
                },
                "required": ["device", "url", "version"]
            }
        }),
        json!({
            "name": "list_candidates",
            "description": "The proposals kept so far.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
    ]
}

/// The answer of one of these tools; `None` if the tool is not one of these.
pub(super) fn call(
    services: &mut dyn Services,
    name: &str,
    args: &Value,
) -> Option<Result<Value, String>> {
    let arg = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or("");
    Some(match name {
        "list_unresolved_devices" => services.unresolved().map(|r| {
            json!({
                "unresolved": r.unresolved,
                "windows_update_offers": r.offers.len(),
                "covered_by_manufacturer_catalog": r.vendor_covered,
            })
        }),
        "submit_candidate" => services
            .submit_candidate(arg("device"), arg("url"), arg("version"), arg("title"))
            .map(|s| serde_json::to_value(s).unwrap_or_default()),
        "list_candidates" => services.candidates().map(|c| json!({ "candidates": c })),
        _ => return None,
    })
}
