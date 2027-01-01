use super::*;

/// Lo que contesta `nmcli` con una red en uso que se ve por dos puntos de acceso, una abierta,
/// una oculta y un nombre con dos puntos.
const SEEN: &str = "\
*:Casa_5G:82:WPA2
 :Casa_5G:40:WPA2
 :Invitados:48:
 ::70:WPA2
 :Bar\\: terraza:35:WPA1 WPA2
 :Oficina:64:WPA2 802.1X
";

const SAVED: &str = "\
Casa_5G:802-11-wireless
Cable:802-3-ethernet
Oficina:802-11-wireless
docker0:bridge
";

#[test]
fn saved_wifi_connections_are_the_known_networks() {
    assert_eq!(known(SAVED), ["Casa_5G", "Oficina"]);
    assert_eq!(known(""), Vec::<String>::new());
}

#[test]
fn every_access_point_is_read_with_its_signal_and_security() {
    let seen = parse(SEEN, &known(SAVED));
    assert_eq!(seen.len(), 6);
    let home = &seen[0];
    assert!(home.connected && home.known && home.secured);
    assert_eq!((home.ssid.as_str(), home.signal), ("Casa_5G", 82));
    assert!(
        !seen[1].connected,
        "el otro punto de acceso de la misma red"
    );
    let guests = &seen[2];
    assert!(!guests.secured && !guests.known && guests.joins_directly());
    assert_eq!(seen[4].ssid, "Bar: terraza");
    assert!(seen[5].known && seen[5].secured);
}

#[test]
fn the_list_has_one_entry_per_network_and_no_hidden_ones() {
    let listed = networks::arrange(parse(SEEN, &known(SAVED)));
    let names: Vec<&str> = listed.iter().map(|network| network.ssid.as_str()).collect();
    assert_eq!(names, ["Casa_5G", "Oficina", "Invitados", "Bar: terraza"]);
    assert_eq!(listed[0].signal, 82, "la mejor señal de la red");
}

#[test]
fn garbage_is_not_a_network() {
    assert_eq!(parse("", &[]), Vec::new());
    assert_eq!(
        parse("Error: NetworkManager is not running.", &[]),
        Vec::new()
    );
    let odd = parse(" :Red:mucha:WPA2", &[]);
    assert_eq!(
        odd[0].signal, 0,
        "una señal que no es un número no es señal"
    );
}

#[test]
fn the_wifi_device_is_found_among_the_others() {
    let devices = "enp5s0:ethernet\nwlan0:wifi\np2p-dev-wlan0:wifi-p2p\nlo:loopback\n";
    assert_eq!(wifi_device(devices), Some("wlan0".to_string()));
    assert_eq!(wifi_device("enp5s0:ethernet\nlo:loopback"), None);
}

#[test]
fn a_name_that_reads_as_an_option_is_never_passed_on() {
    assert!(plain("--help").is_err());
    assert!(plain("").is_err());
    assert_eq!(plain("Casa_5G").ok(), Some("Casa_5G"));
}
