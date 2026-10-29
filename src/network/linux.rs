use super::physical_candidate;

#[cfg(target_os = "linux")]
pub fn primary(available: &[&str]) -> Option<String> {
    std::fs::read_to_string("/proc/net/route")
        .ok()
        .and_then(|routes| ipv4_primary(&routes, available))
        .or_else(|| {
            std::fs::read_to_string("/proc/net/ipv6_route")
                .ok()
                .and_then(|routes| ipv6_primary(&routes, available))
        })
}

// /proc/net/route is a stable kernel ABI, not localized command output.
// shortcut: policy routing without a physical main-table default reports unavailable; use a manual interface in that case.
fn ipv4_primary(routes: &str, available: &[&str]) -> Option<String> {
    routes
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() < 8
                || fields[1] != "00000000"
                || fields[7] != "00000000"
                || !physical_candidate(fields[0], available)
            {
                return None;
            }
            let flags = u32::from_str_radix(fields[3], 16).ok()?;
            if flags & 1 == 0 || flags & 0x200 != 0 {
                return None;
            }
            let metric = fields[6].parse::<u32>().ok()?;
            Some((metric, fields[0]))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, name)| name.to_string())
}

fn ipv6_primary(routes: &str, available: &[&str]) -> Option<String> {
    routes
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() != 10
                || fields[0] != "00000000000000000000000000000000"
                || fields[1] != "00"
                || fields[2] != "00000000000000000000000000000000"
                || fields[3] != "00"
                || !physical_candidate(fields[9], available)
            {
                return None;
            }
            let flags = u32::from_str_radix(fields[8], 16).ok()?;
            if flags & 1 == 0 || flags & 0x200 != 0 {
                return None;
            }
            Some((u32::from_str_radix(fields[5], 16).ok()?, fields[9]))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, name)| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_lowest_metric_live_physical_default_without_summing_tunnels() {
        let routes = "Iface Destination Gateway Flags RefCnt Use Metric Mask MTU Window IRTT\n\
utun3 00000000 00000000 0001 0 0 0 00000000 0 0 0\n\
eth0 00000000 01020304 0003 0 0 100 00000000 0 0 0\n\
wlan0 00000000 01020304 0003 0 0 50 00000000 0 0 0\n\
en9 00000000 01020304 0003 0 0 1 00000000 0 0 0\n";
        assert_eq!(
            ipv4_primary(routes, &["utun3", "eth0", "wlan0"]),
            Some("wlan0".into())
        );
        assert_eq!(
            ipv4_primary(routes, &["utun3", "eth0"]),
            Some("eth0".into())
        );
        assert_eq!(ipv4_primary(routes, &["utun3"]), None);
    }

    #[test]
    fn malformed_non_default_rejected_and_down_routes_are_unavailable() {
        let routes = "malformed\n\
eth0 00000000 01020304 0000 0 0 0 00000000 0 0 0\n\
eth0 00000000 01020304 0201 0 0 0 00000000 0 0 0\n\
eth0 00000001 01020304 0003 0 0 0 FFFFFFFF 0 0 0\n";
        assert_eq!(ipv4_primary(routes, &["eth0"]), None);
    }

    #[test]
    fn ipv6_only_uplinks_use_a_live_physical_default_route() {
        let routes = "00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000001 00000000 00000000 00000003 tun0\n\
00000000000000000000000000000000 00 00000000000000000000000000000000 00 fe800000000000000000000000000001 00000400 00000000 00000000 00000003 eth0\n\
00000000000000000000000000000000 00 00000000000000000000000000000000 00 00000000000000000000000000000000 ffffffff 00000000 00000000 00200200 lo\n";
        assert_eq!(
            ipv6_primary(routes, &["tun0", "eth0", "lo"]),
            Some("eth0".into())
        );
        assert_eq!(ipv6_primary(routes, &["tun0", "lo"]), None);
        assert_eq!(ipv6_primary("malformed", &["eth0"]), None);
    }
}
