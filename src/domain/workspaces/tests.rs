use super::*;

fn space(id: u32) -> Workspace {
    Workspace {
        id,
        windows: Vec::new(),
    }
}

#[test]
fn the_list_comes_out_in_order_whatever_order_it_came_in() {
    let spaces = Workspaces::new(vec![space(3), space(1), space(2), space(1)], Some(2));
    let ids: Vec<u32> = spaces.list().iter().map(|space| space.id).collect();
    assert_eq!(ids, [1, 2, 3]);
    assert!(spaces.is_active(2) && !spaces.is_active(1));
}

/// Hyprland crea un espacio al ir a él: mientras lo hace ya se enseña.
#[test]
fn switching_to_a_space_that_does_not_exist_yet_shows_it() {
    let spaces = Workspaces::new(vec![space(1), space(4)], Some(1)).switched_to(2);
    let ids: Vec<u32> = spaces.list().iter().map(|space| space.id).collect();
    assert_eq!(ids, [1, 2, 4]);
    assert_eq!(spaces.active(), Some(2));
    assert_eq!(
        spaces.clone().switched_to(4).list().len(),
        3,
        "el que ya está no se repite"
    );
}
