use super::*;

/// Lo que contesta BlueZ con un adaptador, unos cascos conectados con batería, un teclado
/// emparejado sin conectar y un dispositivo visto pero sin emparejar.
const OBJECTS: &str = r#"{"type":"a{oa{sa{sv}}}","data":[{
"/org/bluez":{"org.bluez.AgentManager1":{}},
"/org/bluez/hci0":{"org.bluez.Adapter1":{"Powered":{"type":"b","data":true},"Alias":{"type":"s","data":"equipo"}}},
"/org/bluez/hci0/dev_00_11_22_33_44_55":{
  "org.bluez.Device1":{"Address":{"type":"s","data":"00:11:22:33:44:55"},"Alias":{"type":"s","data":"Cascos"},"Name":{"type":"s","data":"WH-0000"},"Icon":{"type":"s","data":"audio-headset"},"Paired":{"type":"b","data":true},"Connected":{"type":"b","data":true}},
  "org.bluez.Battery1":{"Percentage":{"type":"y","data":80}}},
"/org/bluez/hci0/dev_66_77_88_99_AA_BB":{
  "org.bluez.Device1":{"Address":{"type":"s","data":"66:77:88:99:AA:BB"},"Alias":{"type":"s","data":"66-77-88-99-AA-BB"},"Icon":{"type":"s","data":"input-keyboard"},"Paired":{"type":"b","data":true},"Connected":{"type":"b","data":false}}},
"/org/bluez/hci0/dev_CC_DD_EE_FF_00_11":{
  "org.bluez.Device1":{"Address":{"type":"s","data":"CC:DD:EE:FF:00:11"},"Alias":{"type":"s","data":"Tele del vecino"},"Paired":{"type":"b","data":false},"Connected":{"type":"b","data":false}}}
}]}"#;

#[test]
fn only_paired_devices_are_listed_with_what_bluez_knows_of_them() {
    let devices = devices::arrange(parse(OBJECTS).expect("es una respuesta de BlueZ"));
    assert_eq!(devices.len(), 2, "el que no está emparejado no sale");
    let headset = &devices[0];
    assert_eq!(headset.name, "Cascos", "el alias que le puso el usuario");
    assert_eq!(headset.kind, DeviceKind::Headphones);
    assert_eq!((headset.connected, headset.battery), (true, Some(80)));
    assert_eq!(headset.id, "/org/bluez/hci0/dev_00_11_22_33_44_55");
    let keyboard = &devices[1];
    assert_eq!(keyboard.kind, DeviceKind::Keyboard);
    assert_eq!((keyboard.connected, keyboard.battery), (false, None));
}

#[test]
fn a_machine_without_devices_has_an_empty_list() {
    let bare = r#"{"type":"a{oa{sa{sv}}}","data":[{"/org/bluez":{"org.bluez.AgentManager1":{}}}]}"#;
    assert_eq!(parse(bare), Some(Vec::new()));
    assert_eq!(
        parse(r#"{"type":"a{oa{sa{sv}}}","data":[{}]}"#),
        Some(Vec::new())
    );
}

#[test]
fn what_is_not_a_reply_is_not_read() {
    assert_eq!(parse(""), None);
    assert_eq!(
        parse("Failed to call method: The name is not activatable"),
        None
    );
    assert_eq!(parse(r#"{"data":"otra cosa"}"#), None);
}

#[test]
fn only_objects_of_bluez_are_ever_called() {
    assert!(call("/org/freedesktop/login1", "Connect").is_err());
    assert!(call("--help", "Connect").is_err());
    assert!(call("", "Disconnect").is_err());
}
