//! El detalle de un control: qué enseña y qué le pide al sistema.

use std::sync::Arc;
use std::time::Duration;

use image::RgbImage;

use super::*;
use crate::domain::audio::RoutesPort;
use crate::domain::desktop::DesktopPort;
use crate::domain::detail::{Detail, Section};
use crate::domain::devices::{self, Device, DevicesPort};
use crate::domain::layout::Control;
use crate::domain::networks::{Network, NetworksPort, arrange};
use crate::domain::panels::Hold;
use crate::ui::shell::state::Signal;

fn open(cx: &mut TestAppContext, rig: &Rig, detail: Detail) -> Entity<Shell> {
    let shell = start(cx, rig.services(), Mode::Desktop);
    shell.update(cx, |shell, cx| shell.press_control(Some(detail), cx));
    cx.run_until_parked();
    shell
}

fn sections(cx: &mut TestAppContext, shell: &Entity<Shell>, detail: Detail) -> Vec<Section> {
    shell.read_with(cx, |shell, _| shell.sections(detail))
}

fn note(cx: &mut TestAppContext, shell: &Entity<Shell>, detail: Detail) -> Option<String> {
    shell.read_with(cx, |shell, _| {
        shell.detail_note(detail).map(|note| note.to_string())
    })
}

/// Los nombres de los renglones encendidos.
fn lit(sections: &[Section]) -> Vec<&str> {
    sections
        .iter()
        .flat_map(|section| &section.rows)
        .filter(|row| row.lit)
        .map(|row| row.title.as_str())
        .collect()
}

fn pick(cx: &mut TestAppContext, shell: &Entity<Shell>, id: &str) {
    shell.update(cx, |shell, cx| shell.pick(id, cx));
    cx.run_until_parked();
    // Lo que cambia en el sistema avisa, y el aviso tarda en leerse.
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
}

#[gpui::test]
fn the_wifi_detail_lists_what_is_in_the_air_and_looks_again(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    assert!(
        shell.read_with(cx, |shell, _| shell.state().networks.is_empty()),
        "al arrancar nadie las mira"
    );
    shell.update(cx, |shell, cx| shell.press_control(Some(Detail::Wifi), cx));
    assert_eq!(
        note(cx, &shell, Detail::Wifi).as_deref(),
        Some("Buscando redes…")
    );
    cx.run_until_parked();
    assert_eq!(
        shell.read_with(cx, |shell, _| (shell.detail(), shell.hold())),
        (Some(Detail::Wifi), Some(Hold::Pinned))
    );
    assert_eq!(rig.networks.rescans(), 1, "se pide buscar redes");
    let listed = sections(cx, &shell, Detail::Wifi);
    let headings: Vec<&str> = listed.iter().map(|section| section.heading).collect();
    assert_eq!(headings, ["Redes conocidas", "Otras redes"]);
    assert_eq!((listed[0].rows.len(), listed[1].rows.len()), (2, 0));
    assert_eq!(listed[1].fold, Some(false), "las demás esperan plegadas");
    assert_eq!(lit(&listed), ["Casa_5G"]);
    assert_eq!(note(cx, &shell, Detail::Wifi), None);

    shell.update(cx, |shell, cx| shell.fold_others(cx));
    let listed = sections(cx, &shell, Detail::Wifi);
    assert_eq!((listed[1].fold, listed[1].rows.len()), (Some(true), 3));
    assert!(listed[1].rows[1].locked && !listed[1].rows[0].locked);
    // Al volver a abrir el detalle están otra vez plegadas.
    shell.update(cx, |shell, cx| shell.show_detail(None, cx));
    shell.update(cx, |shell, cx| shell.show_detail(Some(Detail::Wifi), cx));
    assert_eq!(sections(cx, &shell, Detail::Wifi)[1].fold, Some(false));
}

#[gpui::test]
fn notices_in_a_row_ask_for_one_search_of_networks(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = open(cx, &rig, Detail::Wifi);
    assert_eq!(rig.networks.rescans(), 1);
    // Conectar avisa varias veces seguidas: con la búsqueda ya pedida solo se vuelve a leer.
    for _ in 0..3 {
        shell.update(cx, |shell, cx| shell.hear(Signal::Wifi, cx));
        cx.run_until_parked();
    }
    assert_eq!(rig.networks.rescans(), 1);
    // Pasado el rato de la búsqueda, un aviso nuevo la pide otra vez.
    cx.executor().advance_clock(Duration::from_secs(4));
    cx.run_until_parked();
    shell.update(cx, |shell, cx| shell.hear(Signal::Wifi, cx));
    cx.run_until_parked();
    assert_eq!(rig.networks.rescans(), 2);
    // Y con otro detalle a la vista, ninguna.
    shell.update(cx, |shell, cx| shell.show_detail(Some(Detail::Sound), cx));
    cx.executor().advance_clock(Duration::from_secs(4));
    cx.run_until_parked();
    shell.update(cx, |shell, cx| shell.hear(Signal::Wifi, cx));
    cx.run_until_parked();
    assert_eq!(rig.networks.rescans(), 2);
}

#[gpui::test]
fn picking_a_network_joins_it_and_picking_the_one_in_use_leaves_it(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = open(cx, &rig, Detail::Wifi);
    pick(cx, &shell, "Oficina");
    let link = Some("Oficina".to_string());
    assert_eq!(rig.wifi.read(), Ok(Radio::On { link: link.clone() }));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.state().wifi.clone()),
        Radio::On { link },
        "y el control del panel ya lo dice"
    );
    assert_eq!(lit(&sections(cx, &shell, Detail::Wifi)), ["Oficina"]);

    // Una abierta que no se conocía también entra con pulsarla.
    shell.update(cx, |shell, cx| shell.fold_others(cx));
    pick(cx, &shell, "Invitados");
    assert_eq!(lit(&sections(cx, &shell, Detail::Wifi)), ["Invitados"]);

    pick(cx, &shell, "Invitados");
    assert_eq!(rig.wifi.read(), Ok(Radio::On { link: None }));
    assert_eq!(lit(&sections(cx, &shell, Detail::Wifi)), Vec::<&str>::new());
}

#[gpui::test]
fn a_new_network_with_a_password_is_asked_for_in_a_terminal(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = open(cx, &rig, Detail::Wifi);
    shell.update(cx, |shell, cx| shell.fold_others(cx));
    pick(cx, &shell, "Vecinos_2G");
    let launched = rig.desktop.launched();
    assert_eq!(launched.len(), 1);
    assert_eq!(launched[0].command, ["nmtui-connect", "Vecinos_2G"]);
    assert!(launched[0].in_terminal);
    assert_eq!(
        rig.wifi.read(),
        Ok(demo::wifi()),
        "sigue en la red que estaba"
    );
    assert!(
        shell.read_with(cx, |shell, _| shell.open_panels().is_empty()),
        "el panel se quita de en medio"
    );
}

/// Un escritorio sin terminal en el que preguntar.
struct NoTerminal;

impl DesktopPort for NoTerminal {
    fn active_window(&self) -> Result<Option<String>, ServiceError> {
        Ok(None)
    }

    fn wallpaper(&self) -> Result<Option<Arc<RgbImage>>, ServiceError> {
        Ok(None)
    }

    fn launch(&self, _: &[String], _: bool) -> Result<(), ServiceError> {
        Err(ServiceError::Missing("un terminal".to_string()))
    }

    fn watch(&self, _: Changed) -> Result<Watch, ServiceError> {
        Ok(Watch::idle())
    }
}

/// Unas redes a las que no se consigue entrar.
struct ClosedNetworks;

impl NetworksPort for ClosedNetworks {
    fn list(&self) -> Result<Vec<Network>, ServiceError> {
        Ok(arrange(demo::networks()))
    }

    fn rescan(&self) -> Result<(), ServiceError> {
        Err(ServiceError::Missing("nmcli".to_string()))
    }

    fn connect(&self, _: &str) -> Result<(), ServiceError> {
        Err(ServiceError::Missing("nmcli".to_string()))
    }

    fn disconnect(&self, _: &str) -> Result<(), ServiceError> {
        Ok(())
    }
}

#[gpui::test]
fn what_cannot_be_done_is_said_in_the_detail(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let services = Services {
        desktop: Arc::new(NoTerminal),
        networks: Arc::new(ClosedNetworks),
        ..rig.services()
    };
    let shell = start(cx, services, Mode::Desktop);
    shell.update(cx, |shell, cx| shell.press_control(Some(Detail::Wifi), cx));
    cx.run_until_parked();
    assert_eq!(note(cx, &shell, Detail::Wifi), None);

    pick(cx, &shell, "Oficina");
    assert_eq!(
        note(cx, &shell, Detail::Wifi).as_deref(),
        Some("No se pudo conectar a la red")
    );
    pick(cx, &shell, "Vecinos_2G");
    assert_eq!(
        note(cx, &shell, Detail::Wifi).as_deref(),
        Some("Pide contraseña: conéctate con nmtui")
    );
    assert!(
        shell.read_with(cx, |shell, _| shell.is_open(Panel::ControlCenter)),
        "sin diálogo que enseñar, el panel sigue ahí"
    );
    // Volver a los controles se lleva el aviso.
    shell.update(cx, |shell, cx| shell.show_detail(None, cx));
    shell.update(cx, |shell, cx| shell.show_detail(Some(Detail::Wifi), cx));
    assert_eq!(note(cx, &shell, Detail::Wifi), None);
}

#[gpui::test]
fn turning_the_radio_off_empties_its_list_and_says_why(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = open(cx, &rig, Detail::Wifi);
    shell.update(cx, |shell, cx| shell.flip(Control::Wifi, cx));
    cx.run_until_parked();
    assert_eq!(sections(cx, &shell, Detail::Wifi), Vec::new());
    assert_eq!(
        note(cx, &shell, Detail::Wifi).as_deref(),
        Some("El Wi-Fi está desactivado")
    );
    // Este equipo de prueba no tiene Bluetooth.
    assert_eq!(
        note(cx, &shell, Detail::Bluetooth).as_deref(),
        Some("Este equipo no tiene Bluetooth")
    );

    shell.update(cx, |shell, cx| shell.flip(Control::Wifi, cx));
    cx.run_until_parked();
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    assert_eq!(
        lit(&sections(cx, &shell, Detail::Wifi)),
        ["Casa_5G"],
        "vuelve a su red"
    );
}

#[gpui::test]
fn paired_devices_connect_and_disconnect(cx: &mut TestAppContext) {
    let bluetooth = Arc::new(MemoryRadio::new(demo::bluetooth()));
    let rig = Rig {
        devices: Arc::new(MemoryDevices::new(demo::devices(), bluetooth.clone())),
        bluetooth,
        ..Rig::new()
    };
    let shell = open(cx, &rig, Detail::Bluetooth);
    let listed = sections(cx, &shell, Detail::Bluetooth);
    assert_eq!(listed.len(), 1);
    assert_eq!(lit(&listed), ["Teclado"]);
    assert_eq!(listed[0].rows[0].note.as_deref(), Some("Conectado · 80 %"));

    pick(cx, &shell, "auriculares");
    assert_eq!(
        lit(&sections(cx, &shell, Detail::Bluetooth)),
        ["Auriculares", "Teclado"]
    );
    let link = Some("Auriculares".to_string());
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.state().bluetooth.clone()),
        Radio::On { link },
        "el control del panel dice el primero"
    );
    pick(cx, &shell, "auriculares");
    pick(cx, &shell, "teclado");
    assert_eq!(
        lit(&sections(cx, &shell, Detail::Bluetooth)),
        Vec::<&str>::new()
    );
    assert_eq!(rig.bluetooth.read(), Ok(Radio::On { link: None }));
}

#[gpui::test]
fn the_sound_detail_chooses_the_output_and_the_input(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = open(cx, &rig, Detail::Sound);
    let listed = sections(cx, &shell, Detail::Sound);
    assert_eq!(lit(&listed), ["Altavoces", "Micrófono interno"]);
    shell.update(cx, |shell, cx| shell.pick("out:pantalla", cx));
    assert_eq!(
        lit(&sections(cx, &shell, Detail::Sound)),
        ["Pantalla", "Micrófono interno"],
        "se ve al momento"
    );
    cx.run_until_parked();
    pick(cx, &shell, "in:micro-usb");
    let routes = rig.routes.read().expect("en memoria no falla");
    assert!(routes.outputs[2].selected && routes.inputs[1].selected);
    assert_eq!(
        lit(&sections(cx, &shell, Detail::Sound)),
        ["Pantalla", "Micrófono USB"]
    );
    // Un renglón que no es de nadie no hace nada.
    pick(cx, &shell, "pantalla");
    assert_eq!(note(cx, &shell, Detail::Sound), None);
}

#[gpui::test]
fn each_bar_icon_opens_its_own_detail(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let shell = start(cx, rig.services(), Mode::Desktop);
    let seen = |cx: &mut TestAppContext| {
        shell.read_with(cx, |shell, _| {
            (
                shell.is_open(Panel::ControlCenter),
                shell.detail(),
                shell.hold(),
            )
        })
    };
    let aim = |cx: &mut TestAppContext, source, target, over| {
        shell.update(cx, |shell, cx| shell.aim_control(source, target, over, cx));
    };
    let press = |cx: &mut TestAppContext, target| {
        shell.update(cx, |shell, cx| shell.press_control(target, cx));
        cx.run_until_parked();
    };

    // Con el puntero quieto sobre el Wi-Fi se abre su detalle, no los controles.
    aim(cx, "bar-wifi", Some(Detail::Wifi), true);
    assert!(!seen(cx).0, "todavía no");
    cx.executor().advance_clock(DWELL * 2);
    cx.run_until_parked();
    assert_eq!(seen(cx), (true, Some(Detail::Wifi), Some(Hold::Hover)));
    assert_eq!(rig.networks.rescans(), 1);

    // Abierto con el puntero, sigue al icono sobre el que pase.
    aim(cx, "bar-sound", Some(Detail::Sound), true);
    aim(cx, "bar-wifi", Some(Detail::Wifi), false);
    assert_eq!(seen(cx), (true, Some(Detail::Sound), Some(Hold::Hover)));
    aim(cx, "bar-control-center", None, true);
    assert_eq!(seen(cx), (true, None, Some(Hold::Hover)));

    // Un clic lo fija, y fijo ya no cambia por rozar otro icono.
    press(cx, None);
    aim(cx, "bar-sound", Some(Detail::Sound), true);
    assert_eq!(seen(cx), (true, None, Some(Hold::Pinned)));
    // Pero sí al pulsarlo: cambia de contenido sin cerrarse.
    press(cx, Some(Detail::Sound));
    assert_eq!(seen(cx), (true, Some(Detail::Sound), Some(Hold::Pinned)));
    press(cx, Some(Detail::Sound));
    assert!(!seen(cx).0, "pulsar el que ya enseña lo cierra");

    // Pedido desde fuera, el panel sale con sus controles.
    shell.update(cx, |shell, cx| shell.toggle_panel(Panel::ControlCenter, cx));
    assert_eq!(seen(cx), (true, None, Some(Hold::Pinned)));
}

/// Unos dispositivos emparejados que no contestan cuando se les pide conectarse.
struct DeafDevices;

impl DevicesPort for DeafDevices {
    fn list(&self) -> Result<Vec<Device>, ServiceError> {
        Ok(devices::arrange(demo::devices()))
    }

    fn connect(&self, _: &str) -> Result<(), ServiceError> {
        Err(ServiceError::Failed {
            command: "org.bluez.Device1.Connect".to_string(),
            detail: "el dispositivo no contesta".to_string(),
        })
    }

    fn disconnect(&self, _: &str) -> Result<(), ServiceError> {
        Ok(())
    }
}

/// Conectar un dispositivo tarda. Si el fallo llega con otro detalle ya a la vista, no se dice
/// bajo la lista de ese otro.
#[gpui::test]
fn a_failure_that_arrives_late_is_not_told_under_another_detail(cx: &mut TestAppContext) {
    let rig = Rig {
        bluetooth: Arc::new(MemoryRadio::new(demo::bluetooth())),
        ..Rig::new()
    };
    let services = Services {
        devices: Arc::new(DeafDevices),
        ..rig.services()
    };
    let shell = start(cx, services, Mode::Desktop);
    shell.update(cx, |shell, cx| {
        shell.press_control(Some(Detail::Bluetooth), cx)
    });
    cx.run_until_parked();
    assert_eq!(note(cx, &shell, Detail::Bluetooth), None);
    // Se pide conectar y, antes de que conteste, se vuelve a los controles y se abre el Wi-Fi.
    shell.update(cx, |shell, cx| {
        shell.pick("auriculares", cx);
        shell.show_detail(None, cx);
        shell.show_detail(Some(Detail::Wifi), cx);
    });
    cx.run_until_parked();
    assert_eq!(
        lit(&sections(cx, &shell, Detail::Wifi)),
        ["Casa_5G"],
        "las redes están a la vista, y la de siempre en uso"
    );
    assert_eq!(note(cx, &shell, Detail::Wifi), None);
}

/// Unas redes como las de la demostración, salvo que en una no se consigue entrar.
struct OneClosedNetwork {
    networks: Arc<MemoryNetworks>,
    closed: &'static str,
}

impl NetworksPort for OneClosedNetwork {
    fn list(&self) -> Result<Vec<Network>, ServiceError> {
        self.networks.list()
    }

    fn rescan(&self) -> Result<(), ServiceError> {
        self.networks.rescan()
    }

    fn connect(&self, ssid: &str) -> Result<(), ServiceError> {
        if ssid == self.closed {
            return Err(ServiceError::Failed {
                command: "nmcli device wifi connect".to_string(),
                detail: "la red no contesta".to_string(),
            });
        }
        self.networks.connect(ssid)
    }

    fn disconnect(&self, ssid: &str) -> Result<(), ServiceError> {
        self.networks.disconnect(ssid)
    }
}

/// Bajo la lista se dice que falló lo último que se pidió. Si se pulsa una red y, sin esperar a
/// que conteste, otra en la que sí se entra, no queda dicho que no se pudo. Se prueba con las
/// tareas en muchos órdenes distintos.
#[gpui::test(iterations = 10)]
fn the_failure_of_an_earlier_pick_is_not_told_once_a_later_one_worked(cx: &mut TestAppContext) {
    let rig = Rig::new();
    let services = Services {
        networks: Arc::new(OneClosedNetwork {
            networks: rig.networks.clone(),
            closed: "Oficina",
        }),
        ..rig.services()
    };
    let shell = start(cx, services, Mode::Desktop);
    shell.update(cx, |shell, cx| shell.press_control(Some(Detail::Wifi), cx));
    cx.run_until_parked();
    shell.update(cx, |shell, cx| {
        shell.fold_others(cx);
        shell.pick("Oficina", cx);
        shell.pick("Invitados", cx);
    });
    cx.run_until_parked();
    cx.executor().advance_clock(SETTLE);
    cx.run_until_parked();
    let link = Some("Invitados".to_string());
    assert_eq!(rig.wifi.read(), Ok(Radio::On { link }));
    assert_eq!(lit(&sections(cx, &shell, Detail::Wifi)), ["Invitados"]);
    assert_eq!(note(cx, &shell, Detail::Wifi), None);
}
