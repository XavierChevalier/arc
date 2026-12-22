use crate::private::is_private;
use crate::windows::icon;
use solstice_application::ports::system::{Clipboard, ClipboardContent};
use solstice_platform::SystemClipboard;

#[test]
#[ignore = "run by another test, in a session of its own"]
fn what_is_copied_can_be_pasted() {
    if !is_private() {
        return;
    }
    let mut clipboard = SystemClipboard::new();
    assert_eq!(clipboard.read_text(), Ok(None));

    clipboard
        .write(ClipboardContent::Text("héllo".into()))
        .unwrap();
    assert_eq!(clipboard.read_text(), Ok(Some("héllo".into())));
    assert_eq!(clipboard.read_image(), Ok(None));

    clipboard
        .write(ClipboardContent::Html {
            html: "<b>bold</b>".into(),
            text: "bold".into(),
        })
        .unwrap();
    assert!(
        clipboard
            .read_html()
            .unwrap()
            .unwrap()
            .contains("<b>bold</b>")
    );
    assert_eq!(clipboard.read_text(), Ok(Some("bold".into())));

    let icon = icon();
    clipboard
        .write(ClipboardContent::Image(icon.clone()))
        .unwrap();
    let pasted = clipboard.read_image().unwrap().unwrap();
    assert_eq!(pixels(&pasted), pixels(&icon));

    clipboard.write_secret("hunter2").unwrap();
    assert_eq!(clipboard.read_text(), Ok(Some("hunter2".into())));
}

fn pixels(png: &[u8]) -> image::RgbaImage {
    image::load_from_memory(png).unwrap().into_rgba8()
}
