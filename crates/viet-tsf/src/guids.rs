//! COM CLSIDs, TSF profile GUIDs, Display Attribute GUID, LangBar GUID, and IPC constants for VNKR.

use windows::core::GUID;
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

/// COM CLSID for `VietTextService` (`{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}`).
pub const CLSID_VIET_RUST_IME: GUID = GUID::from_u128(0xa4c8e210_6f3b_4b91_9d2e_5c1a8f40e601);

/// TSF language profile GUID (`{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E602}`).
pub const GUID_PROFILE_VIET_RUST_IME: GUID =
    GUID::from_u128(0xa4c8e210_6f3b_4b91_9d2e_5c1a8f40e602);

/// TSF display attribute GUID (`{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E603}`) — no composition underline.
pub const GUID_DISPLAY_ATTR_VNKR: GUID = GUID::from_u128(0xa4c8e210_6f3b_4b91_9d2e_5c1a8f40e603);

/// TSF language bar item GUID (`{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E604}`) — balanced taskbar icon.
pub const GUID_LANGBAR_VNKR_MODE: GUID = GUID::from_u128(0xa4c8e210_6f3b_4b91_9d2e_5c1a8f40e604);

/// TSF preserved key GUID for `Alt + Z` toggle (`{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E605}`).
pub const GUID_PRESERVEDKEY_ALT_Z: GUID = GUID::from_u128(0xa4c8e210_6f3b_4b91_9d2e_5c1a8f40e605);

/// TSF preserved key GUID for `Alt + \`` toggle (`{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E606}`).
pub const GUID_PRESERVEDKEY_ALT_GRAVE: GUID = GUID::from_u128(0xa4c8e210_6f3b_4b91_9d2e_5c1a8f40e606);

/// TSF preserved key GUID for Selection Proofread hotkey (`{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E607}`).
pub const GUID_PRESERVEDKEY_PROOFREAD: GUID = GUID::from_u128(0xa4c8e210_6f3b_4b91_9d2e_5c1a8f40e607);

/// Vietnamese language identifier (`vi-VN`).
pub const LANGID_VIETNAMESE: u16 = 0x042A;

pub const IME_DISPLAY_NAME: &str = "VNKR";

/// Custom message posted to `vnkr-tray` (`wParam = 1` for Vi, `0` for En).
pub const WM_APP_MODE_CHANGED: u32 = WM_APP + 101;
/// Request `vnkr-tray` to execute safe 6-layer clipboard fallback proofread on a worker thread.
pub const WM_APP_RUN_PROOFREAD: u32 = WM_APP + 104;
/// Notify `vnkr-tray` to display a lightweight toast (`lParam = 1`: fixed `wParam` errors, `lParam = 2`: unchanged).
pub const WM_APP_PROOFREAD_TOAST: u32 = WM_APP + 105;

pub const TRAY_WINDOW_CLASS: &str = "VNKRTrayClass";

/// Format a `GUID` as uppercase braced string `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`.
pub fn format_guid_braced(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_formatting_matches_expected() {
        assert_eq!(
            format_guid_braced(&CLSID_VIET_RUST_IME),
            "{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}"
        );
        assert_eq!(
            format_guid_braced(&GUID_PROFILE_VIET_RUST_IME),
            "{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E602}"
        );
        assert_eq!(
            format_guid_braced(&GUID_DISPLAY_ATTR_VNKR),
            "{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E603}"
        );
        assert_eq!(
            format_guid_braced(&GUID_LANGBAR_VNKR_MODE),
            "{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E604}"
        );
        assert_eq!(
            format_guid_braced(&GUID_PRESERVEDKEY_ALT_Z),
            "{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E605}"
        );
        assert_eq!(
            format_guid_braced(&GUID_PRESERVEDKEY_ALT_GRAVE),
            "{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E606}"
        );
    }
}
