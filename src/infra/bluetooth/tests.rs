use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use super::*;
use crate::domain::settings::Settings;
use crate::domain::theme::Appearance;
use crate::domain::wallpaper;
use crate::ui::shell::{Services, State};

const SHOWN: &str = "\
Controller AA:BB:CC:DD:EE:FF (public)
	Manufacturer: 0x005d (93)
	Name: equipo
	Alias: equipo
	Powered: no
	PowerState: off
	Discoverable: no
";

#[test]
fn the_power_is_read_from_bluetoothctl() {
    assert_eq!(powered(SHOWN), Some(false));
    assert_eq!(
        powered(&SHOWN.replace("Powered: no", "Powered: yes")),
        Some(true)
    );
    assert_eq!(powered("No default controller available"), None);
}

#[test]
fn the_link_is_the_first_connected_device() {
    let devices = "Device 11:22:33:44:55:66 Auriculares de Ana\nDevice AA:BB:CC:DD:EE:FF Ratón\n";
    assert_eq!(
        first_device(devices),
        Some("Auriculares de Ana".to_string())
    );
    assert_eq!(first_device(""), None);
    assert_eq!(first_device("Device 11:22:33:44:55:66"), None, "sin nombre");
}

#[test]
fn property_changes_and_devices_coming_and_going_matter() {
    let powered = "/org/bluez/hci0: org.freedesktop.DBus.Properties.PropertiesChanged \
                   ('org.bluez.Adapter1', {'Powered': <true>}, @as [])";
    assert!(concerns_state(powered));
    assert!(concerns_state(
        "/: org.freedesktop.DBus.ObjectManager.InterfacesAdded (objectpath '/org/bluez/hci0/dev_11')"
    ));
    assert!(concerns_state(""));
    assert!(!concerns_state(
        "Monitoring signals from all objects owned by org.bluez"
    ));
    assert!(!concerns_state("The name org.bluez is owned by :1.5"));
}

/// Si una herramienta no contesta, su control sale como «No disponible» y el resto funciona. La
/// barra lee todos sus servicios antes de pintarse, uno detrás de otro, y `bluetoothctl show` no
/// acaba nunca cuando bluetoothd no está en marcha: se queda esperándolo.
#[test]
fn the_bar_starts_even_if_bluetoothctl_never_answers() {
    const NAME: &str = "infra::bluetooth::tests::the_bar_starts_even_if_bluetoothctl_never_answers";
    const INSIDE: &str = "LCP_BLUETOOTHCTL_DE_MENTIRA";
    // Un `bluetoothctl` que se queda esperando, como el de verdad sin bluetoothd.
    const NEVER_ANSWERS: &str = "#!/bin/sh\nPATH=/usr/bin:/bin\nexec sleep 20\n";
    // Lo que se aguanta, como mucho, a que la barra lea sus servicios para arrancar.
    const DEADLINE: Duration = Duration::from_secs(10);
    let Some(folder) = std::env::var_os(INSIDE).map(PathBuf::from) else {
        // A `bluetoothctl` se le busca en `PATH`. La prueba corre otra vez en un proceso aparte,
        // con un `PATH` en el que solo está el de mentira: así no se lo cambia a las demás, que
        // corren a la vez, ni se llama nunca al de verdad.
        let folder = std::env::temp_dir().join(format!("lcp-b{}", std::process::id()));
        fs::create_dir_all(&folder).expect("la carpeta del programa");
        let again = Command::new(std::env::current_exe().expect("este binario de pruebas"))
            .args(["--exact", NAME, "--nocapture"])
            .env(INSIDE, &folder)
            .env("PATH", &folder)
            .output()
            .expect("lanzar la prueba");
        let _ = fs::remove_dir_all(folder);
        let said = String::from_utf8_lossy(&again.stderr);
        assert!(again.status.success(), "{}", said.trim());
        return;
    };
    let program = folder.join("bluetoothctl");
    fs::write(&program, NEVER_ANSWERS).expect("escribir el programa");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("darle permiso");
    // La barra, con sus servicios de mentira menos el Bluetooth, que es el de verdad.
    let mut services = Services::demo(
        Arc::new(wallpaper::generated(64, 36)),
        Settings::default(),
        Appearance::Dark,
    );
    services.bluetooth = Arc::new(BluezBluetooth);
    let (sender, read) = mpsc::channel();
    let started = Instant::now();
    thread::spawn(move || {
        // Lo que hace la barra antes de pintarse, y `linux-control-panel status`.
        let (state, _) = State::read(&services);
        let _ = sender.send(state.bluetooth);
    });
    let bluetooth = read.recv_timeout(DEADLINE);
    assert_eq!(
        bluetooth,
        Ok(Radio::Unavailable),
        "tras {:?} leyendo los servicios para arrancar",
        started.elapsed()
    );
}
