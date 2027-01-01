use super::*;
use crate::domain::memory::demo;

#[test]
fn the_network_in_use_is_the_link_of_the_radio() {
    let radio = Arc::new(MemoryRadio::new(demo::wifi()));
    let networks = MemoryNetworks::new(demo::networks(), radio.clone());
    let listed = networks.list().expect("en memoria no falla");
    assert_eq!(listed[0].ssid, "Casa_5G");
    assert!(listed[0].connected && !listed[1].connected);

    networks.connect("Invitados").expect("es abierta");
    let link = Some("Invitados".to_string());
    assert_eq!(radio.read(), Ok(Radio::On { link: link.clone() }));
    let listed = networks.list().expect("en memoria no falla");
    assert_eq!(listed[0].ssid, "Invitados");
    assert!(listed[0].connected && listed[0].known, "ya es conocida");

    assert!(networks.connect("Vecinos_2G").is_err(), "pide contraseña");
    assert!(networks.connect("Nadie").is_err(), "no está al alcance");
    assert_eq!(radio.read(), Ok(Radio::On { link }), "sigue donde estaba");

    networks
        .disconnect("Invitados")
        .expect("en memoria no falla");
    assert_eq!(radio.read(), Ok(Radio::On { link: None }));
    radio.set_enabled(false).expect("en memoria no falla");
    assert_eq!(networks.list(), Ok(Vec::new()), "apagada no ve redes");
}

#[test]
fn connecting_a_device_links_the_radio_to_it() {
    let radio = Arc::new(MemoryRadio::new(demo::bluetooth()));
    let devices = MemoryDevices::new(demo::devices(), radio.clone());
    devices.disconnect("teclado").expect("está emparejado");
    assert_eq!(radio.read(), Ok(Radio::On { link: None }));
    devices.connect("raton").expect("está emparejado");
    devices.connect("auriculares").expect("está emparejado");
    let link = Some("Auriculares".to_string());
    assert_eq!(
        radio.read(),
        Ok(Radio::On { link }),
        "el primero por nombre"
    );
    let listed = devices.list().expect("en memoria no falla");
    let connected: Vec<&str> = listed
        .iter()
        .filter(|device| device.connected)
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(connected, ["Auriculares", "Ratón"]);
    assert!(devices.connect("nadie").is_err());
    radio.set_enabled(false).expect("en memoria no falla");
    let listed = devices.list().expect("en memoria no falla");
    assert!(listed.iter().all(|device| !device.connected), "apagada");
}

#[test]
fn choosing_an_audio_device_moves_the_mark() {
    let routes = MemoryRoutes::new(demo::routes());
    routes.select(Flow::Output, "pantalla").expect("existe");
    let now = routes.read().expect("en memoria no falla");
    let selected: Vec<&str> = now
        .outputs
        .iter()
        .filter(|device| device.selected)
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(selected, ["pantalla"]);
    assert!(now.inputs[0].selected, "la entrada no cambia");
    assert!(
        routes.select(Flow::Input, "pantalla").is_err(),
        "no es una entrada"
    );
    routes
        .select(Flow::Output, "pantalla")
        .expect("elegir lo ya elegido no es un error");
}
