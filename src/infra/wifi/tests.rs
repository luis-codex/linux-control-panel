use super::*;

/// Lo que contesta `nmcli` en un equipo con Wi-Fi, Docker y un dispositivo P2P.
const DEVICES: &str = "\
wifi:connected:Casa_5G
wifi-p2p:disconnected:
bridge:connected (externally):docker0
loopback:connected (externally):lo
";

#[test]
fn the_network_is_the_connection_of_the_wifi_device() {
    assert_eq!(wifi_link(DEVICES), Some(Some("Casa_5G".to_string())));
}

#[test]
fn wifi_without_a_connection_is_still_wifi() {
    assert_eq!(
        wifi_link("wifi:disconnected:\nethernet:connected:Cable"),
        Some(None)
    );
    assert_eq!(
        wifi_link("wifi:unavailable:"),
        Some(None),
        "con la radio apagada"
    );
    assert_eq!(wifi_link("wifi:connecting (configuring):Casa"), Some(None));
}

#[test]
fn a_machine_without_wifi_says_so() {
    assert_eq!(
        wifi_link("ethernet:connected:Cable\nwifi-p2p:disconnected:"),
        None
    );
    assert_eq!(wifi_link(""), None);
}

#[test]
fn a_colon_inside_a_name_is_not_a_separator() {
    assert_eq!(
        wifi_link(r"wifi:connected:Casa\: 5G"),
        Some(Some("Casa: 5G".to_string()))
    );
}
