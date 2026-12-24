//! Which of the PC's addresses a phone can reach, and through what.

use std::net::{IpAddr, Ipv4Addr};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Wifi,
    Usb,
    Bluetooth,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub kind: Kind,
    pub ip: Ipv4Addr,
}

/// VPNs and virtual machines: a phone cannot get to them.
const VIRTUAL: [&str; 14] = [
    "vpn", "tap-", "tailscale", "wireguard", "wintun", "npcap", "loopback", "vmware", "virtualbox", "hyper-v",
    "zerotier", "hamachi", "tunnel", "docker",
];

fn kind(description: &str) -> Option<Kind> {
    let d = description.to_lowercase();
    if VIRTUAL.iter().any(|v| d.contains(v)) {
        None
    } else if d.contains("bluetooth") {
        Some(Kind::Bluetooth)
    } else if ["ndis", "apple mobile", "usbncm", "usb ncm"].iter().any(|u| d.contains(u)) {
        Some(Kind::Usb)
    } else {
        // A cable to the router is the same network as Wi-Fi.
        Some(Kind::Wifi)
    }
}

pub fn links() -> Vec<Link> {
    let mut found: Vec<(bool, Link)> = Vec::new();
    for a in ipconfig::get_adapters().unwrap_or_default() {
        if a.oper_status() != ipconfig::OperStatus::IfOperStatusUp {
            continue;
        }
        let Some(kind) = kind(a.description()) else { continue };
        for ip in a.ip_addresses() {
            if let IpAddr::V4(ip) = ip {
                if ip.is_private() {
                    found.push((a.gateways().is_empty(), Link { kind, ip: *ip }));
                }
            }
        }
    }
    // Networks with a router first.
    found.sort_by_key(|(no_gateway, _)| *no_gateway);
    found.into_iter().map(|(_, l)| l).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapters_are_recognised() {
        for (name, want) in [
            ("MediaTek Wi-Fi 6 MT7921 Wireless LAN Card", Some(Kind::Wifi)),
            ("Killer E2600 Gigabit Ethernet Controller", Some(Kind::Wifi)),
            ("Remote NDIS based Internet Sharing Device", Some(Kind::Usb)),
            ("Apple Mobile Device Ethernet", Some(Kind::Usb)),
            ("UsbNcm Host Device", Some(Kind::Usb)),
            ("Bluetooth Device (Personal Area Network)", Some(Kind::Bluetooth)),
            ("Famatech Radmin VPN Ethernet Adapter", None),
            ("TAP-Windows Adapter V9", None),
            ("Tailscale Tunnel", None),
        ] {
            assert_eq!(kind(name), want, "{name}");
        }
    }

    /// Shows what is found on this PC: cargo test -- --ignored --nocapture links
    #[test]
    #[ignore]
    fn links_of_this_pc() {
        println!("{:?}", links());
    }
}
