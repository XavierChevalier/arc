use cef::{ContentSettingTypes, MediaAccessPermissionTypes, PermissionRequestTypes};
use solstice_domain::permissions::PermissionKind;

/// Permissions asked through a prompt. Kinds we do not offer (virtual reality, sensors…) are left
/// out: a prompt made only of those is refused without asking.
pub(crate) fn prompted(mask: u32) -> Vec<PermissionKind> {
    let table = [
        (
            PermissionRequestTypes::CAMERA_STREAM,
            PermissionKind::Camera,
        ),
        (
            PermissionRequestTypes::CAMERA_PAN_TILT_ZOOM,
            PermissionKind::Camera,
        ),
        (
            PermissionRequestTypes::MIC_STREAM,
            PermissionKind::Microphone,
        ),
        (
            PermissionRequestTypes::GEOLOCATION,
            PermissionKind::Geolocation,
        ),
        (
            PermissionRequestTypes::NOTIFICATIONS,
            PermissionKind::Notifications,
        ),
        (
            PermissionRequestTypes::CLIPBOARD,
            PermissionKind::ClipboardRead,
        ),
        (
            PermissionRequestTypes::MIDI_SYSEX,
            PermissionKind::MidiSysex,
        ),
        (
            PermissionRequestTypes::POINTER_LOCK,
            PermissionKind::PointerLock,
        ),
        (
            PermissionRequestTypes::KEYBOARD_LOCK,
            PermissionKind::KeyboardLock,
        ),
        (
            PermissionRequestTypes::IDLE_DETECTION,
            PermissionKind::IdleDetection,
        ),
        (
            PermissionRequestTypes::STORAGE_ACCESS,
            PermissionKind::StorageAccess,
        ),
        (
            PermissionRequestTypes::TOP_LEVEL_STORAGE_ACCESS,
            PermissionKind::StorageAccess,
        ),
        (
            PermissionRequestTypes::LOCAL_FONTS,
            PermissionKind::LocalFonts,
        ),
        (
            PermissionRequestTypes::WINDOW_MANAGEMENT,
            PermissionKind::WindowManagement,
        ),
        (
            PermissionRequestTypes::PROTECTED_MEDIA_IDENTIFIER,
            PermissionKind::ProtectedMedia,
        ),
        (
            PermissionRequestTypes::MULTIPLE_DOWNLOADS,
            PermissionKind::MultipleDownloads,
        ),
    ];
    collect(
        table.into_iter().map(|(bit, kind)| (bit.get_raw(), kind)),
        mask,
    )
}

/// Devices asked through `getUserMedia` and `getDisplayMedia`.
pub(crate) fn captured(mask: u32) -> Vec<PermissionKind> {
    let table = [
        (
            MediaAccessPermissionTypes::DEVICE_VIDEO_CAPTURE,
            PermissionKind::Camera,
        ),
        (
            MediaAccessPermissionTypes::DEVICE_AUDIO_CAPTURE,
            PermissionKind::Microphone,
        ),
        (
            MediaAccessPermissionTypes::DESKTOP_VIDEO_CAPTURE,
            PermissionKind::ScreenCapture,
        ),
        (
            MediaAccessPermissionTypes::DESKTOP_AUDIO_CAPTURE,
            PermissionKind::ScreenCapture,
        ),
    ];
    collect(
        table.into_iter().map(|(bit, kind)| (bit.get_raw(), kind)),
        mask,
    )
}

/// Where Chromium remembers an accepted prompt. We forget it after use: the application is the
/// only one to remember what the user decided.
pub(crate) fn remembered_as(kind: PermissionKind) -> Option<ContentSettingTypes> {
    Some(match kind {
        PermissionKind::Camera => ContentSettingTypes::MEDIASTREAM_CAMERA,
        PermissionKind::Microphone => ContentSettingTypes::MEDIASTREAM_MIC,
        PermissionKind::Geolocation => ContentSettingTypes::GEOLOCATION,
        PermissionKind::Notifications => ContentSettingTypes::NOTIFICATIONS,
        PermissionKind::ClipboardRead => ContentSettingTypes::CLIPBOARD_READ_WRITE,
        PermissionKind::MidiSysex => ContentSettingTypes::MIDI_SYSEX,
        PermissionKind::PointerLock => ContentSettingTypes::POINTER_LOCK,
        PermissionKind::KeyboardLock => ContentSettingTypes::KEYBOARD_LOCK,
        PermissionKind::IdleDetection => ContentSettingTypes::IDLE_DETECTION,
        PermissionKind::LocalFonts => ContentSettingTypes::LOCAL_FONTS,
        PermissionKind::WindowManagement => ContentSettingTypes::WINDOW_MANAGEMENT,
        PermissionKind::ProtectedMedia => ContentSettingTypes::PROTECTED_MEDIA_IDENTIFIER,
        PermissionKind::MultipleDownloads => ContentSettingTypes::AUTOMATIC_DOWNLOADS,
        PermissionKind::ScreenCapture
        | PermissionKind::StorageAccess
        | PermissionKind::OpenExternalApp => return None,
    })
}

fn collect(table: impl Iterator<Item = (u32, PermissionKind)>, mask: u32) -> Vec<PermissionKind> {
    let mut kinds = Vec::new();
    for (bit, kind) in table {
        if mask & bit != 0 && !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_call_asks_for_both_devices() {
        let mask = MediaAccessPermissionTypes::DEVICE_VIDEO_CAPTURE.get_raw()
            | MediaAccessPermissionTypes::DEVICE_AUDIO_CAPTURE.get_raw();
        assert_eq!(
            captured(mask),
            [PermissionKind::Camera, PermissionKind::Microphone]
        );
    }

    #[test]
    fn a_prompt_we_do_not_offer_names_no_permission() {
        assert!(prompted(PermissionRequestTypes::VR_SESSION.get_raw()).is_empty());
    }

    proptest! {
        #[test]
        fn a_permission_is_never_asked_twice(mask in any::<u32>()) {
            for kinds in [prompted(mask), captured(mask)] {
                let mut unique = kinds.clone();
                unique.sort_unstable();
                unique.dedup();
                prop_assert_eq!(unique.len(), kinds.len());
            }
        }
    }
}
