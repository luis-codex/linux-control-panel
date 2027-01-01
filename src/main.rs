//! Centro de control para Linux: barra de menús, panel de control y buscador, con el diseño de
//! macOS Tahoe.
//!
//! `linux-control-panel` pone la barra en lo alto de la pantalla. El resto de órdenes están en
//! `linux-control-panel --help`.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use anyhow::{Context as _, Result, bail};
use gpui::{
    App, AppContext as _, Bounds, Entity, Global, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};
use image::RgbImage;
use linux_control_panel::domain::clock::ClockPort;
use linux_control_panel::domain::desktop::DesktopPort;
use linux_control_panel::domain::memory::MemorySettings;
use linux_control_panel::domain::settings::{Settings, SettingsStore};
use linux_control_panel::domain::theme::Appearance;
use linux_control_panel::domain::wallpaper;
use linux_control_panel::infra::audio::PactlRoutes;
use linux_control_panel::infra::bluetooth::BluezBluetooth;
use linux_control_panel::infra::clock::SystemClock;
use linux_control_panel::infra::color_scheme::GsettingsColorScheme;
use linux_control_panel::infra::desktop::HyprlandDesktop;
use linux_control_panel::infra::devices::BluezDevices;
use linux_control_panel::infra::hex::HexVoice;
use linux_control_panel::infra::launcher::XdgApps;
use linux_control_panel::infra::media::PlayerctlMedia;
use linux_control_panel::infra::motion;
use linux_control_panel::infra::networks::NmNetworks;
use linux_control_panel::infra::notifications::DbusNotifications;
use linux_control_panel::infra::power::SystemdPower;
use linux_control_panel::infra::previews::WaylandPreviews;
use linux_control_panel::infra::recorder::GsrRecorder;
use linux_control_panel::infra::screen::GrimScreen;
use linux_control_panel::infra::settings::FileSettings;
use linux_control_panel::infra::sound::WpctlSound;
use linux_control_panel::infra::system;
use linux_control_panel::infra::vitals::SystemVitals;
use linux_control_panel::infra::wifi::NmWifi;
use linux_control_panel::infra::workspaces::HyprlandWorkspaces;
use linux_control_panel::ui::demo::{self, DemoView};
use linux_control_panel::ui::desktop::Desktop;
use linux_control_panel::ui::shell::{Mode, Services, Shell, State};

mod allocator;
mod cli;
mod remote;
mod shot;
mod status;

use cli::{Args, Command};
use remote::Order;

const NAME: &str = "linux-control-panel";

/// Mantiene vivas las superficies del escritorio mientras dura el programa.
struct Running(#[allow(dead_code)] Entity<Desktop>);

impl Global for Running {}

fn main() -> Result<()> {
    // Antes de crear ningún hilo.
    allocator::return_large_blocks();
    let args = cli::parse(std::env::args().skip(1))?;
    match &args.command {
        Command::Help => {
            println!("{}", cli::USAGE);
            Ok(())
        }
        Command::Version => {
            println!("{NAME} {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Command::Bar => run_bar(&args),
        Command::Demo => run_demo(&args),
        Command::Shot(folder) => {
            for path in shot::capture_all(folder, args.size, demo_wallpaper(&args)?)? {
                println!("{}", path.display());
            }
            Ok(())
        }
        Command::Status => {
            print!("{}", status::report(&system_services(&args)));
            Ok(())
        }
        Command::Toggle(panel) => order(Order::Toggle(*panel)),
        Command::Volume(nudge) => order(Order::Volume(*nudge)),
        Command::Quit => order(Order::Quit),
        Command::State => order(Order::State),
    }
}

/// La barra de verdad: una capa en lo alto de la pantalla, hasta que se le pida salir.
fn run_bar(args: &Args) -> Result<()> {
    let socket = remote::socket_path();
    let listener = match socket.as_deref().map(remote::listen) {
        Some(Ok(Some(listener))) => Some(listener),
        Some(Ok(None)) => {
            println!("{NAME}: la barra ya está en marcha");
            return Ok(());
        }
        Some(Err(error)) => {
            eprintln!("{NAME}: sin mando a distancia: {error}");
            None
        }
        None => None,
    };
    // Al cerrar se borra el socket, pero solo el propio: el de otra barra no es de esta.
    let owns_socket = listener.is_some();
    let services = if args.demo {
        let mut services =
            Services::demo(demo_wallpaper(args)?, Settings::default(), Appearance::Dark);
        if let Some(path) = &args.settings {
            services.settings = Arc::new(FileSettings::new(path.clone()));
        }
        // Los avisos, de mentira, salvo que se diga en qué bus atenderlos: nunca el de la sesión.
        if let Some(bus) = &args.bus {
            services.notifications = Arc::new(DbusNotifications::new(Some(bus.clone())));
        }
        // La barra está en una pantalla de verdad: el cristal de los paneles la mira, y las
        // capturas se quedan en la carpeta temporal. Grabar, en cambio, sigue de mentira: el
        // grabador de verdad no mira esta pantalla, sino la del equipo.
        services.screen = Arc::new(GrimScreen::new(
            std::env::temp_dir().join(format!("{NAME}-demo")),
            services.clock.clone(),
        ));
        services
    } else {
        system_services(args)
    };
    let (state, problems) = State::read(&services);
    for problem in problems {
        eprintln!("{NAME}: {problem}");
    }
    let still = motion::reduced();
    gpui_platform::application().run(move |cx: &mut App| {
        // Quien pide menos movimiento ve las piezas fundirse sin moverse.
        cx.set_reduce_motion(still);
        let shell = cx.new(|cx| Shell::new(services, state, Mode::Desktop, cx));
        match Desktop::start(shell.clone(), cx) {
            Ok(desktop) => cx.set_global(Running(desktop)),
            Err(error) => {
                eprintln!("{NAME}: {error}");
                std::process::exit(1);
            }
        }
        let Some(listener) = listener else {
            return;
        };
        // Cada orden llega con el canal por el que el hilo del mando espera su respuesta, y con
        // la marca de que ya no la espera.
        type Asked = (Order, mpsc::Sender<String>, Arc<AtomicBool>);
        let (sender, orders) = async_channel::unbounded::<Asked>();
        let served = remote::serve(listener, move |order| {
            let (reply, answered) = mpsc::channel();
            let given_up = Arc::new(AtomicBool::new(false));
            sender
                .try_send((order, reply, given_up.clone()))
                .map_err(|_| "la barra se está cerrando".to_string())?;
            answered.recv_timeout(remote::PATIENCE).map_err(|_| {
                // A quien la mandó se le dice que no: que no se cumpla luego, cuando no la espera.
                given_up.store(true, Ordering::Relaxed);
                "la barra no contesta".to_string()
            })
        });
        if let Err(error) = served {
            eprintln!("{NAME}: sin mando a distancia: {error}");
            return;
        }
        let shell = shell.downgrade();
        cx.spawn(async move |cx| {
            while let Ok((order, reply, given_up)) = orders.recv().await {
                if given_up.load(Ordering::Relaxed) {
                    continue;
                }
                let answer = shell.update(cx, |shell, cx| match order {
                    Order::Toggle(panel) => {
                        shell.toggle_panel(panel, cx);
                        String::new()
                    }
                    Order::Volume(nudge) => {
                        shell.nudge_volume(nudge, cx);
                        String::new()
                    }
                    Order::Quit => {
                        shell.quit(cx);
                        String::new()
                    }
                    Order::State => status::running(shell),
                });
                let Ok(answer) = answer else {
                    break;
                };
                // Si quien preguntaba ya se fue, no hay a quién contestar.
                let _ = reply.send(answer);
            }
        })
        .detach();
    });
    if let Some(path) = socket.filter(|_| owns_socket) {
        // Si no se puede borrar, la próxima barra lo encuentra sin dueño y se lo queda.
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}

/// Una ventana con todas las piezas a la vez, sobre servicios en memoria.
fn run_demo(args: &Args) -> Result<()> {
    let settings: Arc<dyn SettingsStore> = match &args.settings {
        Some(path) => Arc::new(FileSettings::new(path.clone())),
        None => Arc::new(MemorySettings::new(Settings::default())),
    };
    let mut services = Services::demo(demo_wallpaper(args)?, Settings::default(), Appearance::Dark);
    services.settings = settings;
    let (state, problems) = State::read(&services);
    for problem in problems {
        eprintln!("{NAME}: {problem}");
    }
    let (width, height) = (args.size.0.min(1280) as f32, args.size.1.min(800) as f32);
    gpui_platform::application().run(move |cx: &mut App| {
        demo::bind_keys(cx);
        let shell = cx.new(|cx| Shell::new(services, state, Mode::Demo, cx));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(width), px(height)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some("Centro de control: demostración".into()),
                ..Default::default()
            }),
            app_id: Some(format!("{NAME}-demo")),
            window_min_size: Some(size(px(1100.0), px(720.0))),
            ..Default::default()
        };
        let opened = cx.open_window(options, move |window, cx| {
            cx.new(|cx| DemoView::new(shell, window, cx))
        });
        match opened {
            Ok(_) => cx.activate(true),
            Err(error) => {
                eprintln!("{NAME}: no se pudo abrir la ventana: {error:#}");
                cx.quit();
            }
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
    });
    Ok(())
}

fn order(order: Order) -> Result<()> {
    let path =
        remote::socket_path().context("no hay XDG_RUNTIME_DIR: no sé dónde está la barra")?;
    if !path.exists() {
        bail!("la barra no está en marcha: arráncala con «{NAME}»");
    }
    let reply = remote::send(&path, order)
        .with_context(|| format!("la barra no contesta en {}", path.display()))?;
    if !reply.is_empty() {
        println!("{reply}");
    }
    Ok(())
}

/// Los servicios de verdad: lo que hay instalado en un escritorio Hyprland.
fn system_services(args: &Args) -> Services {
    let clock: Arc<dyn ClockPort> = Arc::new(SystemClock);
    let settings: Arc<dyn SettingsStore> =
        match args.settings.clone().or_else(FileSettings::default_path) {
            Some(path) => Arc::new(FileSettings::new(path)),
            None => {
                eprintln!("{NAME}: sin carpeta de configuración: el tema no se guardará");
                Arc::new(MemorySettings::new(Settings::default()))
            }
        };
    Services {
        sound: Arc::new(WpctlSound),
        wifi: Arc::new(NmWifi),
        bluetooth: Arc::new(BluezBluetooth),
        media: Arc::new(PlayerctlMedia),
        color_scheme: Arc::new(GsettingsColorScheme),
        screen: Arc::new(GrimScreen::new(GrimScreen::default_folder(), clock.clone())),
        recorder: Arc::new(GsrRecorder::new(
            GsrRecorder::default_folder(),
            clock.clone(),
        )),
        desktop: Arc::new(HyprlandDesktop::new(args.wallpaper.clone())),
        apps: Arc::new(XdgApps::from_env()),
        clock,
        settings,
        power: Arc::new(SystemdPower),
        workspaces: Arc::new(HyprlandWorkspaces::default()),
        previews: Arc::new(WaylandPreviews),
        networks: Arc::new(NmNetworks),
        devices: Arc::new(BluezDevices),
        routes: Arc::new(PactlRoutes),
        notifications: Arc::new(DbusNotifications::new(args.bus.clone())),
        vitals: Arc::new(SystemVitals::new()),
        voice: Arc::new(HexVoice::new()),
        system: system::read(),
    }
}

/// El fondo de la demostración: el pedido, o el del escritorio, o uno generado si no hay.
fn demo_wallpaper(args: &Args) -> Result<Arc<RgbImage>> {
    let generated = || Arc::new(wallpaper::generated(args.size.0, args.size.1));
    if args.generated {
        return Ok(generated());
    }
    match HyprlandDesktop::new(args.wallpaper.clone()).wallpaper() {
        Ok(Some(image)) => Ok(image),
        Ok(None) => Ok(generated()),
        Err(error) => match &args.wallpaper {
            Some(path) => Err(error).with_context(|| format!("el fondo {}", shown(path))),
            None => {
                eprintln!("{NAME}: {error}; uso un fondo generado");
                Ok(generated())
            }
        },
    }
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}
