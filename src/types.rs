// See LICENSE for more information on use

use x11::xlib::{Window, KeySym, KeyCode, Display};

pub const TWMX_VERSION: &str = "twmx ver. 1.7 (Rust)";
pub const TWMX_AUTHOR: &str = "(C) Artur Waz 2025";
pub const TWMX_LICINFO: &str = "See LICENSE for more info";

// Mask constants (from X11)
pub const ALT: u32 = x11::xlib::Mod1Mask;
pub const SUPER: u32 = x11::xlib::Mod4Mask;
pub const SHIFT: u32 = x11::xlib::ShiftMask;

// Workspace configuration
pub const NUM_WORKSPACES: usize = 9;
pub const WORKSPACE_NAMES: [&str; NUM_WORKSPACES] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

// Limits and constants
pub const MAX_MONITORS: usize = 32;
pub const MAX_CLIENTS: usize = 99;
pub const MAX_SCRATCHPADS: usize = 32;
pub const MIN_WINDOW_SIZE: i32 = 20;
pub const MAX_ITEMS: usize = 256;
pub const MAX_BINDS: usize = 256;

// Master fraction limits
pub const MF_MIN: f32 = 0.05;
pub const MF_MAX: f32 = 0.95;

// Action types
pub const TYPE_WS_CHANGE: i32 = 0;
pub const TYPE_WS_MOVE: i32 = 1;
pub const TYPE_FUNC: i32 = 2;
pub const TYPE_CMD: i32 = 3;
pub const TYPE_SP_REMOVE: i32 = 4;
pub const TYPE_SP_TOGGLE: i32 = 5;
pub const TYPE_SP_CREATE: i32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragMode {
    None,
    Move,
    Resize,
    Swap,
}

pub type EventHandler = fn(&mut x11::xlib::XEvent);

#[derive(Clone)]
pub enum Action {
    Cmd(Vec<String>),
    Func(fn()),
    Workspace(i32),
    Scratchpad(i32),
}

#[derive(Clone)]
pub struct Binding {
    pub mods: u32,
    pub keysym: KeySym,
    pub keycode: KeyCode,
    pub action: Action,
    pub action_type: i32,
}

impl Binding {
    pub fn new() -> Self {
        Self {
            mods: 0,
            keysym: 0,
            keycode: 0,
            action: Action::Func(|| {}),
            action_type: -1,
        }
    }
}

pub struct Client {
    pub win: Window,
    pub x: i32,
    pub y: i32,
    pub h: i32,
    pub w: i32,
    pub orig_x: i32,
    pub orig_y: i32,
    pub orig_w: i32,
    pub orig_h: i32,
    pub custom_stack_height: i32,
    pub mon: usize,
    pub ws: usize,
    pub fixed: bool,
    pub floating: bool,
    pub fullscreen: bool,
    pub mapped: bool,
    pub pid: i32,
    pub next: Option<Box<Client>>,
    pub swallowed: Option<Box<Client>>,
    pub swallower: Option<*mut Client>,
}

impl Client {
    pub fn new(win: Window, ws: usize) -> Self {
        Self {
            win,
            x: 0,
            y: 0,
            h: 0,
            w: 0,
            orig_x: 0,
            orig_y: 0,
            orig_w: 0,
            orig_h: 0,
            custom_stack_height: 0,
            mon: 0,
            ws,
            fixed: false,
            floating: false,
            fullscreen: false,
            mapped: true,
            pid: 0,
            next: None,
            swallowed: None,
            swallower: None,
        }
    }
}

pub struct Config {
    pub modkey: u32,
    pub gaps: i32,
    pub border_width: i32,
    pub border_foc_col: i64,
    pub border_ufoc_col: i64,
    pub border_swap_col: i64,
    pub master_width: [f32; MAX_MONITORS],
    pub motion_throttle: i32,
    pub resize_master_amt: i32,
    pub resize_stack_amt: i32,
    pub snap_distance: i32,
    pub n_binds: usize,
    pub move_window_amt: i32,
    pub resize_window_amt: i32,
    pub new_win_focus: bool,
    pub warp_cursor: bool,
    pub new_win_master: bool,
    pub binds: Vec<Binding>,
    pub should_float: Vec<Vec<String>>,
    pub start_fullscreen: Vec<Vec<String>>,
    pub can_swallow: Vec<Vec<String>>,
    pub can_be_swallowed: Vec<Vec<String>>,
    pub scratchpads: Vec<Vec<String>>,
    pub open_in_workspace: Vec<Vec<String>>,
    pub to_run: Vec<String>,
}

impl Config {
    pub fn new() -> Self {
        Self {
            modkey: SUPER,
            gaps: 10,
            border_width: 1,
            border_foc_col: 0xc0cbff,
            border_ufoc_col: 0x555555,
            border_swap_col: 0xfff4c0,
            master_width: [0.6; MAX_MONITORS],
            motion_throttle: 60,
            resize_master_amt: 1,
            resize_stack_amt: 20,
            snap_distance: 5,
            n_binds: 0,
            move_window_amt: 10,
            resize_window_amt: 10,
            new_win_focus: true,
            warp_cursor: true,
            new_win_master: false,
            binds: Vec::new(),
            should_float: Vec::new(),
            start_fullscreen: Vec::new(),
            can_swallow: Vec::new(),
            can_be_swallowed: Vec::new(),
            scratchpads: Vec::new(),
            open_in_workspace: Vec::new(),
            to_run: Vec::new(),
        }
    }
}

pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub reserve_left: i32,
    pub reserve_right: i32,
    pub reserve_top: i32,
    pub reserve_bottom: i32,
}

impl Monitor {
    pub fn new() -> Self {
        Self {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            reserve_left: 0,
            reserve_right: 0,
            reserve_top: 0,
            reserve_bottom: 0,
        }
    }
}

pub struct Scratchpad {
    pub client_win: Option<Window>,  // Use Window ID instead of raw pointer
    pub enabled: bool,
}

impl Scratchpad {
    pub fn new() -> Self {
        Self {
            client_win: None,
            enabled: false,
        }
    }
}

// EWMH Atoms
pub struct Atoms {
    pub net_active_window: u64,
    pub net_current_desktop: u64,
    pub net_supported: u64,
    pub net_wm_state: u64,
    pub net_wm_state_fullscreen: u64,
    pub wm_state: u64,
    pub net_wm_window_type: u64,
    pub net_workarea: u64,
    pub wm_delete_window: u64,
    pub net_wm_strut: u64,
    pub net_wm_strut_partial: u64,
    pub net_supporting_wm_check: u64,
    pub net_wm_name: u64,
    pub utf8_string: u64,
    pub net_wm_desktop: u64,
    pub net_client_list: u64,
    pub net_frame_extents: u64,
    pub net_number_of_desktops: u64,
    pub net_desktop_names: u64,
    pub net_wm_pid: u64,
    pub net_wm_window_type_dock: u64,
    pub net_wm_window_type_utility: u64,
    pub net_wm_window_type_dialog: u64,
    pub net_wm_window_type_toolbar: u64,
    pub net_wm_window_type_splash: u64,
    pub net_wm_window_type_popup_menu: u64,
    pub net_wm_window_type_menu: u64,
    pub net_wm_window_type_dropdown_menu: u64,
    pub net_wm_window_type_tooltip: u64,
    pub net_wm_window_type_notification: u64,
    pub net_wm_state_modal: u64,
    pub wm_take_focus: u64,
    pub wm_protocols: u64,
}

pub struct CommandEntry {
    pub name: &'static str,
    pub func: fn(),
}
