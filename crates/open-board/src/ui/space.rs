/// Spacing and sizing tokens on the 4 px Linux desktop grid.
/// Raw margins, paddings, and spacings outside this file must be 0, 1, 2, or multiples of 4.
pub struct Space;

#[allow(dead_code)]
impl Space {
    pub const XS: i32 = 4;
    pub const SM: i32 = 8;
    pub const MD: i32 = 12;
    pub const LG: i32 = 16;
    pub const XL: i32 = 24;
    pub const XXL: i32 = 36;
    pub const SECTION: i32 = 48;

    pub const PAGE_MARGIN: i32 = 24;
    pub const CARD_PADDING: i32 = 16;
    pub const LANE_MIN_WIDTH: i32 = 172;
    pub const SIDEBAR_WIDTH: i32 = 208;
    pub const INSPECTOR_WIDTH: i32 = 296;

    pub const WINDOW_WIDTH: i32 = 1360;
    pub const WINDOW_HEIGHT: i32 = 780;
    // Compact minimum bounds so Hyprland half-screen and quarter-screen tiles never clip!
    pub const WINDOW_MIN_WIDTH: i32 = 360;
    pub const WINDOW_MIN_HEIGHT: i32 = 420;
}
