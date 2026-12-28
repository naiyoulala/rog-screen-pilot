#![windows_subsystem = "windows"]
mod control;
mod monitor;
mod panel;
mod shell;

use gpui::{App, AppContext, Application, WindowKind, WindowOptions};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0},
    System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
};

enum Action {
    Open,
    Toggle(i32, i32),
    Quit,
}

fn launch(
    cx: &mut App,
    actions: async_channel::Sender<Action>,
    events: async_channel::Receiver<Action>,
) -> gpui::Result<()> {
    let menu = Menu::new();
    let quit = MenuItem::new("退出 ROG Screen Pilot", true, None);
    menu.append(&quit)?;
    let tray = TrayIconBuilder::new()
        .with_icon(Icon::from_resource(101, Some((32, 32)))?)
        .with_tooltip("ROG Screen Pilot  ·  XG27UCS")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;
    let exit = actions.clone();
    MenuEvent::set_event_handler(Some(move |_: MenuEvent| {
        let _ = exit.try_send(Action::Quit);
    }));
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            position,
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = actions.try_send(Action::Toggle(position.x as i32, position.y as i32));
        }
    }));

    let (send, recv) = async_channel::unbounded();
    let tx = control::start(send);
    let popup = cx.open_window(
        WindowOptions {
            kind: WindowKind::PopUp,
            show: false,
            focus: false,
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("ROG Screen Pilot".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            is_resizable: false,
            is_minimizable: false,
            is_movable: false,
            ..Default::default()
        },
        move |window, cx| cx.new(|cx| panel::Panel::new(tx, window, cx)),
    )?;

    cx.spawn(async move |cx| {
        while let Ok(reply) = recv.recv().await {
            if popup
                .update(cx, |panel, _, cx| panel.receive(reply, cx))
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let _tray = tray;
        while let Ok(action) = events.recv().await {
            let at = match action {
                Action::Open => None,
                Action::Toggle(x, y) => Some((x, y)),
                Action::Quit => {
                    let _ = cx.update(|cx| cx.quit());
                    break;
                }
            };
            let _ = popup.update(cx, |panel, window, cx| panel.toggle(at, window, cx));
        }
    })
    .detach();
    Ok(())
}

fn main() {
    // Auto-reset event doubles as a single-instance guard and a shortcut activation signal.
    let event = unsafe {
        CreateEventW(
            std::ptr::null(),
            0,
            0,
            windows_sys::w!("Local\\ROGScreenPilot.Show"),
        )
    };
    if event.is_null() {
        shell::error("无法初始化应用实例。");
        return;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            SetEvent(event);
        }
        return;
    }
    let (actions, events) = async_channel::unbounded();
    let open = actions.clone();
    let event = event as usize;
    std::thread::spawn(move || {
        while unsafe { WaitForSingleObject(event as HANDLE, INFINITE) } == WAIT_OBJECT_0 {
            if open.try_send(Action::Open).is_err() {
                break;
            }
        }
    });
    if std::env::args().any(|a| a == "--show") {
        let _ = actions.try_send(Action::Open);
    }
    Application::new()
        .with_assets(panel::Assets)
        .run(move |cx| {
            if let Err(err) = launch(cx, actions, events) {
                shell::error(&format!("无法启动 ROG Screen Pilot\n{err:#}"));
                cx.quit();
            }
        });
}
