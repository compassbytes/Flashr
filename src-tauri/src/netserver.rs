//! Netwerkserver op de stick (FlashrNet): een klein Linux-image in de root van de stick.
//! Vanuit het bootmenu ("FlashrNet") deelt de stick zijn systemen via het netwerk (PXE).
//! De naam met _VTGRUB2 laat het bootmenu de ISO in grub2-modus starten (nodig voor beeld onder UEFI).
use std::path::Path;

pub const FILE: &str = "flashr-netserver_VTGRUB2.iso";
/// Uitgezet maar nog op de stick: het bootmenu ziet deze naam niet, aanzetten is alleen hernoemen.
pub const OFF_FILE: &str = "flashr-netserver_VTGRUB2.iso.off";
pub const ALIAS: &str = "FlashrNet";
pub const TIP: &str = "Share this stick with other PCs on the network (they start from the network, PXE)";

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetStatus { pub ready: bool, pub on: bool, pub version: Option<String>, pub latest: Option<String>, pub size_bytes: u64 }

pub fn on_stick(root: &Path) -> bool { root.join(FILE).exists() }

pub fn version_on(root: &Path) -> Option<String> {
    let m: serde_json::Value = std::fs::read_to_string(root.join("flashr.json")).ok().and_then(|t| serde_json::from_str(&t).ok())?;
    Some(version_of(m["netserver"].as_str()?, m["netserverSha"].as_str(), crate::catalog::netserver().as_ref().map(|n| (n.version.as_str(), n.sha256.as_str()))))
}

/// Dezelfde versie kan opnieuw uitgebracht zijn. Klopt het controlegetal niet met de catalogus, dan is de stick ouder: "1.12 -".
fn version_of(on: &str, sha: Option<&str>, latest: Option<(&str, &str)>) -> String {
    match latest {
        Some((v, now)) if v == on && !sha.is_some_and(|s| s.eq_ignore_ascii_case(now)) => format!("{on} -"),
        _ => on.into(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sees_a_version_that_came_out_again() {
        let now = Some(("1.12", "ab"));
        assert_eq!(super::version_of("1.12", Some("AB"), now), "1.12");
        assert_ne!(super::version_of("1.12", Some("cd"), now), "1.12");
        assert_ne!(super::version_of("1.12", None, now), "1.12");
        assert_eq!(super::version_of("1.11", None, now), "1.11");
        assert_eq!(super::version_of("1.12", None, None), "1.12");
    }
}

pub fn status(root: Option<&Path>) -> NetStatus {
    let latest = crate::catalog::netserver();
    let on = root.is_some_and(on_stick);
    let ready = on || root.is_some_and(|r| r.join(OFF_FILE).exists());
    NetStatus {
        ready, on,
        version: if ready { root.and_then(version_on).or(Some("?".into())) } else { None },
        latest: latest.as_ref().map(|n| n.version.clone()),
        size_bytes: 45 << 20,
    }
}
