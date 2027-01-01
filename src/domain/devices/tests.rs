use super::*;

fn device(name: &str, icon: &str, connected: bool) -> Device {
    Device {
        id: format!("dispositivo-{name}"),
        name: name.to_string(),
        kind: DeviceKind::from_icon(icon),
        connected,
        battery: None,
    }
}

#[test]
fn the_kind_comes_from_the_icon_bluez_gives() {
    assert_eq!(
        DeviceKind::from_icon("audio-headset"),
        DeviceKind::Headphones
    );
    assert_eq!(
        DeviceKind::from_icon("input-keyboard"),
        DeviceKind::Keyboard
    );
    assert_eq!(DeviceKind::from_icon("audio-card"), DeviceKind::Speaker);
    assert_eq!(DeviceKind::from_icon("algo-nuevo"), DeviceKind::Other);
}

#[test]
fn connected_devices_go_first_and_say_their_battery() {
    let devices = arrange(vec![
        device("teclado", "input-keyboard", false),
        Device {
            battery: Some(80),
            ..device("Cascos", "audio-headset", true)
        },
        device("Altavoz", "audio-card", false),
    ]);
    let names: Vec<&str> = devices.iter().map(|device| device.name.as_str()).collect();
    assert_eq!(names, ["Cascos", "Altavoz", "teclado"]);
    let listed = sections(&devices, Some(devices[2].id.as_str()));
    assert_eq!(listed.len(), 1);
    let rows = &listed[0].rows;
    assert!(rows[0].lit && rows[0].glyph == Glyph::Headphones);
    assert_eq!(rows[0].note.as_deref(), Some("Conectado · 80 %"));
    assert_eq!(rows[1].note, None);
    assert_eq!(rows[2].note.as_deref(), Some(WORKING));
    assert!(sections(&[], None).is_empty());
}
