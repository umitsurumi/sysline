use crate::config::{Network, NetworkMode};
use std::ffi::CString;
use std::time::{Duration, Instant};
use sysinfo::{InterfaceOperationalState, MacAddr, Networks};

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetworkRate {
    pub download: f64,
    pub upload: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct Counters {
    name: String,
    index: u32,
    mac: MacAddr,
    received: u64,
    transmitted: u64,
}

pub struct NetworkSample {
    config: Network,
    before: Counters,
    started: Instant,
}

impl NetworkSample {
    pub fn start(config: &Network) -> Result<Self, String> {
        let networks = Networks::new_with_refreshed_list();
        let started = Instant::now();
        let name = selected(config, &networks)?;
        let before = counters(&networks, &name)?;
        Ok(Self {
            config: config.clone(),
            before,
            started,
        })
    }

    pub fn finish(self) -> Result<NetworkRate, String> {
        // A fresh list cannot retain stale counters when sysinfo hides a refresh error.
        let networks = Networks::new_with_refreshed_list();
        let elapsed = self.started.elapsed();
        let name = selected(&self.config, &networks)?;
        let after = counters(&networks, &name)?;
        rate_between(&self.before, &after, elapsed)
    }
}

fn selected(config: &Network, networks: &Networks) -> Result<String, String> {
    if config.mode == NetworkMode::Manual {
        return config
            .interface
            .clone()
            .ok_or_else(|| "manual interface is missing".to_string());
    }
    let active = active_interfaces();
    let names: Vec<_> = networks
        .iter()
        .filter(|(name, data)| {
            active.contains(name)
                && !matches!(
                    data.operational_state(),
                    InterfaceOperationalState::Down
                        | InterfaceOperationalState::NotPresent
                        | InterfaceOperationalState::LowerLayerDown
                )
                && data
                    .ip_networks()
                    .iter()
                    .any(|network| !network.addr.is_loopback() && !network.addr.is_unspecified())
        })
        .map(|(name, _)| name.as_str())
        .collect();
    #[cfg(target_os = "macos")]
    let name = macos::primary(&names);
    #[cfg(target_os = "linux")]
    let name = linux::primary(&names);
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let name: Option<String> = None;
    name.ok_or_else(|| {
        "cannot determine the primary physical interface; configure a manual interface".to_string()
    })
}

fn active_interfaces() -> Vec<String> {
    let mut list = std::ptr::null_mut();
    // SAFETY: list points to writable storage; successful getifaddrs owns the
    // linked list until freeifaddrs below. Interface names are NUL-terminated.
    if unsafe { libc::getifaddrs(&mut list) } != 0 {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut cursor = list;
    while let Some(interface) = unsafe { cursor.as_ref() } {
        let flags = interface.ifa_flags;
        let up = flags & libc::IFF_UP as u32 != 0 && flags & libc::IFF_RUNNING as u32 != 0;
        let local_or_tunnel = flags & (libc::IFF_LOOPBACK | libc::IFF_POINTOPOINT) as u32 != 0;
        if up && !local_or_tunnel && !interface.ifa_name.is_null() {
            // SAFETY: the name belongs to the live getifaddrs list.
            if let Ok(name) = unsafe { std::ffi::CStr::from_ptr(interface.ifa_name) }.to_str() {
                names.push(name.to_string());
            }
        }
        cursor = interface.ifa_next;
    }
    // SAFETY: list is precisely the pointer returned by successful getifaddrs.
    unsafe { libc::freeifaddrs(list) };
    names
}

fn counters(networks: &Networks, name: &str) -> Result<Counters, String> {
    let data = networks
        .get(name)
        .ok_or_else(|| format!("interface {name:?} is unavailable"))?;
    let name_c = CString::new(name).map_err(|_| "interface name contains NUL".to_string())?;
    // SAFETY: name_c is NUL-terminated and remains alive throughout this read-only lookup.
    let index = unsafe { libc::if_nametoindex(name_c.as_ptr()) };
    if index == 0 {
        return Err(format!("interface {name:?} disappeared"));
    }
    Ok(Counters {
        name: name.to_string(),
        index,
        mac: data.mac_address(),
        received: data.total_received(),
        transmitted: data.total_transmitted(),
    })
}

fn rate_between(
    before: &Counters,
    after: &Counters,
    elapsed: Duration,
) -> Result<NetworkRate, String> {
    if before.name != after.name || before.index != after.index || before.mac != after.mac {
        return Err("interface changed during sampling".to_string());
    }
    let seconds = elapsed.as_secs_f64();
    if seconds <= 0.0 {
        return Err("network sampling interval is zero".to_string());
    }
    let received = after
        .received
        .checked_sub(before.received)
        .ok_or_else(|| "receive counter reset during sampling".to_string())?;
    let transmitted = after
        .transmitted
        .checked_sub(before.transmitted)
        .ok_or_else(|| "transmit counter reset during sampling".to_string())?;
    Ok(NetworkRate {
        download: received as f64 / seconds,
        upload: transmitted as f64 / seconds,
    })
}

pub fn is_virtual(name: &str) -> bool {
    [
        "lo", "utun", "ipsec", "ppp", "tun", "tap", "gif", "stf", "wg", "docker", "veth", "virbr",
        "br-", "bridge", "awdl", "llw", "p2p",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
}

fn physical_candidate(name: &str, available: &[&str]) -> bool {
    !is_virtual(name) && available.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn baseline() -> Counters {
        Counters {
            name: "en0".to_string(),
            index: 4,
            mac: MacAddr([1, 2, 3, 4, 5, 6]),
            received: 10_000,
            transmitted: 8_000,
        }
    }

    #[test]
    fn rates_use_actual_elapsed_time_and_keep_upload_download_distinct() {
        let before = baseline();
        let after = Counters {
            received: 14_096,
            transmitted: 10_048,
            ..before.clone()
        };
        assert_eq!(
            rate_between(&before, &after, Duration::from_secs(2)).unwrap(),
            NetworkRate {
                download: 2048.0,
                upload: 1024.0
            }
        );
        assert_eq!(
            rate_between(&before, &before, Duration::from_secs(1)).unwrap(),
            NetworkRate {
                download: 0.0,
                upload: 0.0
            }
        );
    }

    #[test]
    fn resets_replacements_and_interface_switches_invalidate_the_window() {
        let before = baseline();
        for after in [
            Counters {
                name: "en1".into(),
                ..before.clone()
            },
            Counters {
                index: 8,
                ..before.clone()
            },
            Counters {
                mac: MacAddr::UNSPECIFIED,
                ..before.clone()
            },
            Counters {
                received: 1,
                ..before.clone()
            },
            Counters {
                transmitted: 1,
                ..before.clone()
            },
        ] {
            assert!(rate_between(&before, &after, Duration::from_secs(1)).is_err());
        }
        assert!(rate_between(&before, &before, Duration::ZERO).is_err());
    }

    #[test]
    fn physical_candidates_require_a_live_interface_and_exclude_overlay_devices() {
        let available = ["en0", "eth0", "wlan0", "utun3", "lo0", "docker0", "bridge0"];
        for physical in ["en0", "eth0", "wlan0"] {
            assert!(physical_candidate(physical, &available));
        }
        for invalid in ["en9", "utun3", "lo0", "docker0", "bridge0"] {
            assert!(!physical_candidate(invalid, &available));
        }
    }
}
