use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

use super::*;

/// Socket nuevo para cada test.
fn scratch() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "lcp-remote-{}-{}.sock",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    std::env::temp_dir().join(name)
}

/// Quita el socket de un test y el cerrojo que quedó a su lado.
fn clean(path: &Path) {
    for left in [path.to_path_buf(), lock_path(path)] {
        // Puede no estar ya: lo borra quien simula una barra que se cierra.
        let _ = std::fs::remove_file(left);
    }
}

#[test]
fn every_order_survives_the_wire() {
    let orders = [
        Order::Quit,
        Order::State,
        Order::Toggle(Panel::ControlCenter),
        Order::Toggle(Panel::Spotlight),
        Order::Toggle(Panel::SystemMenu),
        Order::Toggle(Panel::Workspaces),
        Order::Toggle(Panel::Notifications),
        Order::Toggle(Panel::Monitor),
        Order::Volume(Nudge::Up),
        Order::Volume(Nudge::Down),
        Order::Volume(Nudge::Mute),
    ];
    for order in orders {
        assert_eq!(Order::decode(&order.encode()), Some(order));
    }
    assert_eq!(
        Order::decode("toggle spotlight\n"),
        Some(Order::Toggle(Panel::Spotlight))
    );
    for junk in [
        "",
        "toggle",
        "toggle dock",
        "quit now",
        "toggle spotlight x",
        "volume",
        "volume louder",
        "volume up now",
        "salir",
    ] {
        assert_eq!(Order::decode(junk), None, "{junk:?}");
    }
}

#[test]
fn an_order_sent_reaches_the_running_bar() {
    let path = scratch();
    let listener = listen(&path).expect("escuchar").expect("está libre");
    let (sender, received) = mpsc::channel();
    serve(listener, move |order| {
        let _ = sender.send(order);
        match order {
            Order::State => Ok("panels=none\ntheme=vibrancy".to_string()),
            Order::Quit => Err("ahora no".to_string()),
            Order::Toggle(_) | Order::Volume(_) => Ok(String::new()),
        }
    })
    .expect("atender");

    assert_eq!(
        send(&path, Order::Toggle(Panel::Spotlight)).expect("enviar"),
        ""
    );
    assert_eq!(
        send(&path, Order::State).expect("preguntar"),
        "panels=none theme=vibrancy",
        "la respuesta llega en una línea"
    );
    let refused = send(&path, Order::Quit).expect_err("la barra dijo que no");
    assert!(refused.to_string().contains("ahora no"), "{refused}");
    assert_eq!(
        received.recv_timeout(PATIENCE),
        Ok(Order::Toggle(Panel::Spotlight))
    );
    assert_eq!(received.recv_timeout(PATIENCE), Ok(Order::State));

    assert_eq!(received.recv_timeout(PATIENCE), Ok(Order::Quit));
    clean(&path);
}

#[test]
fn a_second_bar_finds_the_socket_taken() {
    let path = scratch();
    let listener = listen(&path).expect("escuchar").expect("está libre");
    serve(listener, |_| Ok(String::new())).expect("atender");
    assert!(listen(&path).expect("mirar").is_none(), "ya hay una barra");
    // Mirar si hay alguien no cuenta como orden: la barra sigue atendiendo.
    send(&path, Order::State).expect("sigue viva");
    clean(&path);
}

#[test]
fn a_socket_left_by_a_dead_bar_is_taken_over() {
    let path = scratch();
    drop(listen(&path).expect("escuchar").expect("está libre"));
    assert!(path.exists(), "el archivo se queda aunque ya nadie escuche");
    assert!(
        send(&path, Order::Quit).is_err(),
        "no hay barra que conteste"
    );
    assert!(listen(&path).expect("retomar").is_some());
    clean(&path);
}

#[test]
fn the_socket_is_one_per_wayland_session() {
    // Solo se mira la forma del nombre: el entorno es el del test.
    if let Some(path) = socket_path() {
        let name = path
            .file_name()
            .expect("nombre")
            .to_string_lossy()
            .into_owned();
        assert!(
            name.starts_with("linux-control-panel-") && name.ends_with(".sock"),
            "{name}"
        );
    }
}

/// Lo que `install.sh` dice que se teclee para cambiar de binario es
/// `linux-control-panel quit && setsid -f linux-control-panel`: la barra nueva arranca en cuanto
/// «quit» vuelve. La vieja aún tarda unas decenas de milisegundos en cerrar y soltar el socket:
/// la nueva no puede tomarla por una barra en marcha y rendirse.
#[test]
fn a_bar_started_as_soon_as_quit_returns_gets_the_socket() {
    let path = scratch();
    let listener = listen(&path).expect("escuchar").expect("está libre");
    let closing = path.clone();
    serve(listener, move |order| {
        if order == Order::Quit {
            // Como la barra de verdad: contesta en cuanto pide cerrar, y el socket lo borra al
            // acabar de cerrar, que en el banco de pruebas es de 30 a 70 ms después.
            let path = closing.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(50));
                let _ = std::fs::remove_file(path);
            });
        }
        Ok(String::new())
    })
    .expect("atender");

    send(&path, Order::Quit).expect("la barra dijo que sí");
    let next = listen(&path).expect("arrancar la siguiente");
    assert!(
        next.is_some(),
        "«quit» ya volvió con «ok», y la barra que arranca detrás ve el socket con dueño y se \
         rinde («la barra ya está en marcha»): al acabar de cerrarse la vieja no queda ninguna"
    );
    drop(next);
    clean(&path);
}

/// Tras un cierre brusco queda el socket sin dueño. Si entonces arrancan dos barras a la vez, una
/// se lo queda y la otra ve que ya hay barra: ni se lo quedan las dos ni falla una de ellas, que
/// en `main.rs` es seguir adelante sin mando a distancia.
#[test]
fn two_bars_starting_at_once_over_a_dead_socket_leave_one_owner() {
    use std::sync::{Arc, Barrier};

    const ROUNDS: usize = 50;
    let mut wrong = Vec::new();
    for round in 0..ROUNDS {
        let path = scratch();
        drop(listen(&path).expect("escuchar").expect("está libre"));
        let gate = Arc::new(Barrier::new(2));
        let starting: Vec<_> = (0..2)
            .map(|_| {
                let (path, gate) = (path.clone(), gate.clone());
                thread::spawn(move || {
                    gate.wait();
                    listen(&path)
                })
            })
            .collect();
        // Cada barra conserva lo que consiguió hasta que la otra ha terminado de arrancar.
        let got: Vec<_> = starting
            .into_iter()
            .map(|bar| bar.join().expect("arrancar"))
            .collect();
        let told: Vec<String> = got
            .iter()
            .map(|got| match got {
                Ok(Some(_)) => "se queda el socket".to_string(),
                Ok(None) => "ve que ya hay barra".to_string(),
                Err(error) => format!("sigue sin mando ({error})"),
            })
            .collect();
        let owners = got.iter().filter(|got| matches!(got, Ok(Some(_)))).count();
        let yielded = got.iter().filter(|got| matches!(got, Ok(None))).count();
        if (owners, yielded) != (1, 1) {
            wrong.push(format!(
                "ronda {round}: una {}; la otra {}",
                told[0], told[1]
            ));
        }
        drop(got);
        clean(&path);
    }
    assert!(
        wrong.is_empty(),
        "en {} de {ROUNDS} rondas no quedó una barra con el socket y la otra rendida:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(6)].join("\n")
    );
}

/// Una orden que su cliente ya dio por perdida («la barra no contesta», código 1) no se cumple
/// después: quien la mandó ya ha hecho otra cosa, y las órdenes son conmutadores.
#[test]
fn an_order_its_caller_gave_up_on_is_not_carried_out_later() {
    let path = scratch();
    // La barra mientras arranca: ya tiene el socket (`remote::listen`, lo primero que hace
    // `main.rs`) y todavía no lo atiende (`remote::serve` llega con GPUI en marcha).
    let listener = listen(&path).expect("escuchar").expect("está libre");
    let gave_up = send(&path, Order::Toggle(Panel::Spotlight))
        .expect_err("nadie contesta todavía: el cliente sale con error");

    let (sender, received) = mpsc::channel();
    serve(listener, move |order| {
        let _ = sender.send(order);
        Ok(String::new())
    })
    .expect("atender");
    let late = received.recv_timeout(Duration::from_millis(500));
    clean(&path);
    assert_eq!(
        late,
        Err(mpsc::RecvTimeoutError::Timeout),
        "el cliente salió con «{gave_up}» y la barra cumple la orden en cuanto empieza a atender"
    );
}

/// «Quien llama y se queda mudo […] no detiene a los demás»: con dos conexiones mudas por
/// delante, la orden que llega detrás se cumple igual.
#[test]
fn callers_that_stay_silent_do_not_hold_up_the_next_order() {
    use std::time::Instant;

    let path = scratch();
    let listener = listen(&path).expect("escuchar").expect("está libre");
    serve(listener, |_| Ok("panels=none".to_string())).expect("atender");
    let silent = [
        UnixStream::connect(&path).expect("conectar"),
        UnixStream::connect(&path).expect("conectar"),
    ];
    let asked = Instant::now();
    let answer = send(&path, Order::State);
    let took = asked.elapsed();
    drop(silent);
    clean(&path);
    assert!(
        answer.is_ok(),
        "con dos conexiones mudas abiertas, «state» acabó a los {took:.1?} con {answer:?}"
    );
}
