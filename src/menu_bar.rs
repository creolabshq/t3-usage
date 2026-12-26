#![allow(unsafe_code)]

use rune::{Tray, TrayError, TrayIcon};
use rune_objc::{
    RcBlock, Retained,
    app_kit::{NSAppearance, NSImage},
    class,
    foundation::NSRect,
    msg_send,
    runtime::{BOOL, objc_bool},
};
use rune_shell::tray::native::{
    DEFAULT_BAR_THICKNESS,
    menu::make_image,
    registry::{live_entry, reapply_highlight},
};

pub fn set_icon(tray: &Tray, [light, dark]: [TrayIcon; 2]) -> Result<(), TrayError> {
    let id = tray.native.id;
    let light = make_image(&light, DEFAULT_BAR_THICKNESS, "")?;
    let dark = make_image(&dark, DEFAULT_BAR_THICKNESS, "")?;
    let size = light.size();
    let draw = RcBlock::new(move |bounds: NSRect| -> BOOL {
        let image = if drawing_on_dark() { &dark } else { &light };
        image.draw_in_rect(bounds);
        objc_bool(true)
    });
    let image: *mut NSImage = unsafe {
        msg_send![
            class!(NSImage),
            imageWithSize: size,
            flipped: objc_bool(false),
            drawingHandler: draw.as_ptr(),
        ]
    };
    if let Some(image) = unsafe { Retained::retain_raw(image) }
        && let Some((host, _)) = live_entry(id)
    {
        host.set_image(&image);
        reapply_highlight(id);
    }
    Ok(())
}

fn drawing_on_dark() -> bool {
    let appearance: *mut NSAppearance =
        unsafe { msg_send![class!(NSAppearance), currentDrawingAppearance] };
    unsafe { Retained::retain_raw(appearance) }
        .is_some_and(|appearance| appearance.name().to_string_utf8().contains("Dark"))
}
