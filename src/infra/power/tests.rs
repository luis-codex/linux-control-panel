use super::*;

/// Solo se mira qué orden se lanzaría: aquí no se apaga nada.
#[test]
fn each_action_is_one_systemctl_order() {
    assert_eq!(
        command(PowerAction::Restart),
        ("systemctl", &["reboot"][..])
    );
    assert_eq!(
        command(PowerAction::ShutDown),
        ("systemctl", &["poweroff"][..])
    );
}
