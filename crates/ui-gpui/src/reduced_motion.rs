//! Sigue el ajuste de animaciones de Windows: apagadas allí, la interfaz tampoco se mueve (AD-198).
#![cfg(target_os = "windows")]
#![allow(unsafe_code)]

use gpui::{App, Context, Window};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};
use windows_sys::core::BOOL;

/// Aplica el ajuste ahora y cada vez que la ventana gana o pierde el foco: para cambiarlo hay que
/// salir de la aplicación.
pub(crate) fn follow<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    apply(animations(), cx);
    cx.observe_window_activation(window, |_, _, cx| apply(animations(), cx))
        .detach();
}

/// Si no se puede leer, queda como estaba.
fn apply(animations: Option<bool>, cx: &mut App) {
    if let Some(on) = animations {
        cx.set_reduce_motion(!on);
    }
}

/// Si Windows tiene las animaciones encendidas.
fn animations() -> Option<bool> {
    let mut on: BOOL = 0;
    // SAFETY: esta consulta escribe un `BOOL` en el puntero, que es local y vive toda la llamada.
    let read =
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    (read != 0).then_some(on != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn motion_follows_the_system_and_a_failed_read_changes_nothing(cx: &mut TestAppContext) {
        cx.update(|cx| {
            for (animations, reduced) in [
                (Some(false), true),
                (None, true),
                (Some(true), false),
                (None, false),
            ] {
                apply(animations, cx);
                assert_eq!(cx.reduce_motion(), reduced, "{animations:?}");
            }
        });
    }
}
