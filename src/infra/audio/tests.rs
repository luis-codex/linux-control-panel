use super::*;

const INFO: &str = r#"{"server_name":"PulseAudio (on PipeWire)","default_sink_name":"salida.analogica","default_source_name":"entrada.usb"}"#;

/// Una tarjeta con los cascos enchufados, una pantalla por HDMI y una salida sin puertos.
const SINKS: &str = r#"[
{"name":"salida.analogica","description":"Audio interno","active_port":"cascos",
 "ports":[{"name":"linea","type":"Line","availability":"not available"},{"name":"cascos","type":"Headphones","availability":"available"}],
 "properties":{"device.class":"sound","device.bus":"pci"}},
{"name":"salida.hdmi","description":"Pantalla","active_port":"hdmi-0",
 "ports":[{"name":"hdmi-0","type":"HDMI","availability":"available"}],"properties":{}},
{"name":"salida.red","description":"","properties":{"device.class":"sound"}}
]"#;

/// Lo que se oye por cada salida, que no es un micrófono, y dos micrófonos.
const SOURCES: &str = r#"[
{"name":"salida.analogica.monitor","description":"Monitor of Audio interno","properties":{"device.class":"monitor"}},
{"name":"entrada.analogica","description":"Micrófono interno","active_port":"micro",
 "ports":[{"name":"micro","type":"Mic","availability":"not available"}],"properties":{"device.class":"sound"}},
{"name":"entrada.usb","description":"Micrófono USB","active_port":"analogica",
 "ports":[{"name":"analogica","type":"Analog","availability":"availability unknown"}],"properties":{"device.class":"sound"}},
{"name":"salida.hdmi.monitor","description":"Monitor of Pantalla","properties":{}}
]"#;

#[test]
fn outputs_and_inputs_are_read_with_the_one_in_use() {
    let routes = parse(INFO, SINKS, SOURCES).expect("es lo que contesta pactl");
    let outputs: Vec<(&str, AudioKind, bool)> = routes
        .outputs
        .iter()
        .map(|device| (device.label.as_str(), device.kind, device.selected))
        .collect();
    assert_eq!(
        outputs,
        [
            ("Audio interno", AudioKind::Headphones, true),
            ("Pantalla", AudioKind::Display, false),
            // Sin descripción se enseña su nombre; sin puertos, es un altavoz.
            ("salida.red", AudioKind::Speaker, false),
        ]
    );
    let inputs: Vec<(&str, bool)> = routes
        .inputs
        .iter()
        .map(|device| (device.name.as_str(), device.selected))
        .collect();
    assert_eq!(
        inputs,
        [("entrada.analogica", false), ("entrada.usb", true)],
        "lo que se oye por las salidas no es un micrófono"
    );
    assert!(
        routes
            .inputs
            .iter()
            .all(|device| device.kind == AudioKind::Microphone)
    );
}

#[test]
fn what_is_not_a_reply_is_not_read() {
    assert_eq!(parse("", "[]", "[]"), None);
    assert_eq!(
        parse(INFO, "Connection failure: Connection refused", "[]"),
        None
    );
    assert_eq!(parse(INFO, "[]", "[]"), Some(Routes::default()));
}

#[test]
fn a_name_that_reads_as_an_option_is_never_passed_on() {
    assert!(PactlRoutes.select(Flow::Output, "--help").is_err());
    assert!(PactlRoutes.select(Flow::Input, "").is_err());
}
