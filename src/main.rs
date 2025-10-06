/*  See LICENSE for more info
 *
 *  tiling window manager for x11:
 *  twmx is a user-friendly, easily configurable yet powerful
 *  tiling window manager inspired by window managers such as
 *  DWM and i3.
 *
 *  (C) Artur Waz 2025
*/

mod types;
mod parser;

use std::cmp::{max, min};
use std::collections::HashMap;
use std::env;
use std::ffi::CString;
use std::os::unix::process::CommandExt;
use std::process;
use std::ptr;
use types::*;
use parser::parse_config;

use x11::xlib::*;
use x11::xinerama::*;

const MF_MIN: f32 = 0.05;
const MF_MAX: f32 = 0.95;

fn main() {
    let args: Vec<String> = env::args().collect();

    // Parse command line arguments
    for arg in &args[1..] {
        match arg.as_str() {
            "-v" | "--version" => {
                println!("{}", TWMX_VERSION);
                println!("{}", TWMX_AUTHOR);
                println!("{}", TWMX_LICINFO);
                process::exit(0);
            }
            "-b" | "--backup" => {
                eprintln!("Backup binds mode not yet implemented in Rust version");
            }
            "-h" | "--help" => {
                println!("Usage: twmx [OPTIONS]");
                println!("Options:");
                println!("  -v, --version    Show version information");
                println!("  -b, --backup     Use backup keybinds");
                println!("  -h, --help       Show this help message");
                process::exit(0);
            }
            _ => {
                eprintln!("Unknown option: {}", arg);
                eprintln!("Use -h or --help for usage information");
                process::exit(1);
            }
        }
    }

    // Initialize window manager
    let wm = WindowManager::new();
    match wm {
        Ok(mut wm) => {
            println!("twmx (Rust) starting...");
            wm.run();
        }
        Err(e) => {
            eprintln!("Failed to initialize window manager: {}", e);
            process::exit(1);
        }
    }
}

struct WindowManager {
    display: *mut Display,
    root: Window,
    config: Config,
    atoms: Atoms,
    workspaces: [Option<Box<Client>>; NUM_WORKSPACES],
    current_ws: usize,
    focused: Option<Window>,
    running: bool,
    monitors: Vec<Monitor>,
    n_mons: usize,
    current_mon: usize,
    scratchpads: [Scratchpad; MAX_SCRATCHPADS],
    global_floating: bool,
    drag_mode: DragMode,
    drag_client: Option<Window>,
    drag_start_x: i32,
    drag_start_y: i32,
    drag_orig_x: i32,
    drag_orig_y: i32,
    drag_orig_w: i32,
    drag_orig_h: i32,
    clients_by_window: HashMap<Window, *mut Client>,
}

impl WindowManager {
    fn new() -> Result<Self, String> {
        unsafe {
            // Open display
            let display = XOpenDisplay(ptr::null());
            if display.is_null() {
                return Err("Cannot open display".to_string());
            }

            let screen = XDefaultScreen(display);
            let root = XRootWindow(display, screen);

            // Check for another window manager
            XSetErrorHandler(Some(Self::other_wm_error_handler));
            XSelectInput(display, root,
                SubstructureRedirectMask | SubstructureNotifyMask |
                ButtonPressMask | PointerMotionMask |
                EnterWindowMask | LeaveWindowMask |
                StructureNotifyMask | PropertyChangeMask
            );
            XSync(display, 0);
            XSetErrorHandler(Some(Self::error_handler));

            // Load configuration
            let mut config = Config::new();
            if let Err(e) = parse_config(&mut config) {
                eprintln!("Warning: {}", e);
                eprintln!("Using default configuration");
            }

            // Initialize atoms
            let atoms = Self::init_atoms(display);

            let mut wm = WindowManager {
                display,
                root,
                config,
                atoms,
                workspaces: Default::default(),
                current_ws: 0,
                focused: None,
                running: true,
                monitors: Vec::new(),
                n_mons: 0,
                current_mon: 0,
                scratchpads: [Scratchpad::new(); MAX_SCRATCHPADS],
                global_floating: false,
                drag_mode: DragMode::None,
                drag_client: None,
                drag_start_x: 0,
                drag_start_y: 0,
                drag_orig_x: 0,
                drag_orig_y: 0,
                drag_orig_w: 0,
                drag_orig_h: 0,
                clients_by_window: HashMap::new(),
            };

            // Initialize monitors
            wm.update_monitors();

            Ok(wm)
        }
    }

    unsafe fn init_atoms(dpy: *mut Display) -> Atoms {
        macro_rules! intern_atom {
            ($name:expr) => {
                XInternAtom(dpy, concat!($name, "\0").as_ptr() as *const i8, 0)
            };
        }

        Atoms {
            net_active_window: intern_atom!("_NET_ACTIVE_WINDOW"),
            net_current_desktop: intern_atom!("_NET_CURRENT_DESKTOP"),
            net_supported: intern_atom!("_NET_SUPPORTED"),
            net_wm_state: intern_atom!("_NET_WM_STATE"),
            net_wm_state_fullscreen: intern_atom!("_NET_WM_STATE_FULLSCREEN"),
            wm_state: intern_atom!("WM_STATE"),
            net_wm_window_type: intern_atom!("_NET_WM_WINDOW_TYPE"),
            net_workarea: intern_atom!("_NET_WORKAREA"),
            wm_delete_window: intern_atom!("WM_DELETE_WINDOW"),
            net_wm_strut: intern_atom!("_NET_WM_STRUT"),
            net_wm_strut_partial: intern_atom!("_NET_WM_STRUT_PARTIAL"),
            net_supporting_wm_check: intern_atom!("_NET_SUPPORTING_WM_CHECK"),
            net_wm_name: intern_atom!("_NET_WM_NAME"),
            utf8_string: intern_atom!("UTF8_STRING"),
            net_wm_desktop: intern_atom!("_NET_WM_DESKTOP"),
            net_client_list: intern_atom!("_NET_CLIENT_LIST"),
            net_frame_extents: intern_atom!("_NET_FRAME_EXTENTS"),
            net_number_of_desktops: intern_atom!("_NET_NUMBER_OF_DESKTOPS"),
            net_desktop_names: intern_atom!("_NET_DESKTOP_NAMES"),
            net_wm_pid: intern_atom!("_NET_WM_PID"),
            net_wm_window_type_dock: intern_atom!("_NET_WM_WINDOW_TYPE_DOCK"),
            net_wm_window_type_utility: intern_atom!("_NET_WM_WINDOW_TYPE_UTILITY"),
            net_wm_window_type_dialog: intern_atom!("_NET_WM_WINDOW_TYPE_DIALOG"),
            net_wm_window_type_toolbar: intern_atom!("_NET_WM_WINDOW_TYPE_TOOLBAR"),
            net_wm_window_type_splash: intern_atom!("_NET_WM_WINDOW_TYPE_SPLASH"),
            net_wm_window_type_popup_menu: intern_atom!("_NET_WM_WINDOW_TYPE_POPUP_MENU"),
            net_wm_window_type_menu: intern_atom!("_NET_WM_WINDOW_TYPE_MENU"),
            net_wm_window_type_dropdown_menu: intern_atom!("_NET_WM_WINDOW_TYPE_DROPDOWN_MENU"),
            net_wm_window_type_tooltip: intern_atom!("_NET_WM_WINDOW_TYPE_TOOLTIP"),
            net_wm_window_type_notification: intern_atom!("_NET_WM_WINDOW_TYPE_NOTIFICATION"),
            net_wm_state_modal: intern_atom!("_NET_WM_STATE_MODAL"),
            wm_take_focus: intern_atom!("WM_TAKE_FOCUS"),
            wm_protocols: intern_atom!("WM_PROTOCOLS"),
        }
    }

    unsafe fn other_wm_error_handler(_display: *mut Display, _ee: *mut XErrorEvent) -> i32 {
        eprintln!("Error: Another window manager is already running");
        process::exit(1);
    }

    unsafe extern "C" fn error_handler(display: *mut Display, ee: *mut XErrorEvent) -> i32 {
        let mut error_text = [0i8; 1024];
        XGetErrorText(display, (*ee).error_code as i32, error_text.as_mut_ptr(), 1024);

        let error_str = std::ffi::CStr::from_ptr(error_text.as_ptr())
            .to_string_lossy()
            .into_owned();

        eprintln!("X11 Error: {}", error_str);
        0
    }

    unsafe fn update_monitors(&mut self) {
        self.monitors.clear();

        let mut n_screens: i32 = 0;
        let screen_info = XineramaQueryScreens(self.display, &mut n_screens);

        if !screen_info.is_null() && n_screens > 0 {
            for i in 0..n_screens as isize {
                let info = *screen_info.offset(i);
                self.monitors.push(Monitor {
                    x: info.x_org as i32,
                    y: info.y_org as i32,
                    w: info.width as i32,
                    h: info.height as i32,
                    reserve_left: 0,
                    reserve_right: 0,
                    reserve_top: 0,
                    reserve_bottom: 0,
                });
            }
            XFree(screen_info as *mut _);
            self.n_mons = n_screens as usize;
        } else {
            // Fallback to single monitor
            let screen = XDefaultScreen(self.display);
            self.monitors.push(Monitor {
                x: 0,
                y: 0,
                w: XDisplayWidth(self.display, screen),
                h: XDisplayHeight(self.display, screen),
                reserve_left: 0,
                reserve_right: 0,
                reserve_top: 0,
                reserve_bottom: 0,
            });
            self.n_mons = 1;
        }
    }

    fn setup(&mut self) {
        unsafe {
            // Setup EWMH properties
            self.setup_ewmh();

            // Grab keys
            self.grab_keys();

            // Grab mouse buttons
            self.grab_buttons();

            // Scan existing windows
            self.scan_windows();

            println!("Window manager initialized successfully");
        }
    }

    unsafe fn setup_ewmh(&mut self) {
        // Set supported atoms
        let supported_atoms = [
            self.atoms.net_supported,
            self.atoms.net_active_window,
            self.atoms.net_current_desktop,
            self.atoms.net_wm_state,
            self.atoms.net_wm_state_fullscreen,
            self.atoms.net_wm_window_type,
            self.atoms.net_wm_desktop,
            self.atoms.net_client_list,
            self.atoms.net_number_of_desktops,
            self.atoms.net_desktop_names,
            self.atoms.net_workarea,
        ];

        XChangeProperty(
            self.display,
            self.root,
            self.atoms.net_supported,
            XA_ATOM,
            32,
            PropModeReplace,
            supported_atoms.as_ptr() as *const u8,
            supported_atoms.len() as i32,
        );

        // Set number of desktops
        let num_desktops = NUM_WORKSPACES as u64;
        XChangeProperty(
            self.display,
            self.root,
            self.atoms.net_number_of_desktops,
            XA_CARDINAL,
            32,
            PropModeReplace,
            &num_desktops as *const u64 as *const u8,
            1,
        );

        // Set current desktop
        let current_desktop = self.current_ws as u64;
        XChangeProperty(
            self.display,
            self.root,
            self.atoms.net_current_desktop,
            XA_CARDINAL,
            32,
            PropModeReplace,
            &current_desktop as *const u64 as *const u8,
            1,
        );
    }

    unsafe fn grab_keys(&self) {
        XUngrabKey(self.display, AnyKey as i32, AnyModifier, self.root);

        for binding in &self.config.binds {
            if binding.keysym != 0 {
                let keycode = XKeysymToKeycode(self.display, binding.keysym);
                if keycode != 0 {
                    XGrabKey(
                        self.display,
                        keycode as i32,
                        binding.mods,
                        self.root,
                        1,
                        GrabModeAsync,
                        GrabModeAsync
                    );
                }
            }
        }
    }

    unsafe fn grab_buttons(&self) {
        XUngrabButton(self.display, AnyButton, AnyModifier, self.root);

        // Grab Mod+Button1 (move) and Mod+Button3 (resize)
        let buttons = [Button1, Button3];
        for button in &buttons {
            XGrabButton(
                self.display,
                *button,
                self.config.modkey,
                self.root,
                1,
                (ButtonPressMask | ButtonReleaseMask | PointerMotionMask) as u32,
                GrabModeAsync,
                GrabModeAsync,
                0,
                0,
            );
        }
    }

    unsafe fn scan_windows(&mut self) {
        let mut root_return: Window = 0;
        let mut parent_return: Window = 0;
        let mut children: *mut Window = ptr::null_mut();
        let mut nchildren: u32 = 0;

        if XQueryTree(
            self.display,
            self.root,
            &mut root_return,
            &mut parent_return,
            &mut children,
            &mut nchildren
        ) != 0 && !children.is_null() {
            for i in 0..nchildren as isize {
                let win = *children.offset(i);
                let mut wa: XWindowAttributes = std::mem::zeroed();
                if XGetWindowAttributes(self.display, win, &mut wa) != 0 {
                    if wa.map_state == IsViewable && wa.override_redirect == 0 {
                        self.manage_window(win);
                    }
                }
            }
            XFree(children as *mut _);
        }
    }

    unsafe fn manage_window(&mut self, w: Window) -> Option<*mut Client> {
        // Check if window should be managed
        if self.window_is_dock(w) {
            XMapWindow(self.display, w);
            return None;
        }

        let ws = self.current_ws;
        let mut client = Box::new(Client::new(w, ws));

        // Get window attributes
        let mut wa: XWindowAttributes = std::mem::zeroed();
        if XGetWindowAttributes(self.display, w, &mut wa) != 0 {
            client.x = wa.x;
            client.y = wa.y;
            client.w = wa.width;
            client.h = wa.height;
            client.orig_x = wa.x;
            client.orig_y = wa.y;
            client.orig_w = wa.width;
            client.orig_h = wa.height;
        }

        // Check if window should float
        client.floating = self.window_should_float(w) || self.global_floating;

        // Check if window should start fullscreen
        if self.window_should_start_fullscreen(w) {
            client.fullscreen = true;
        }

        // Determine monitor
        client.mon = self.get_monitor_for_client(&client);

        // Center floating windows
        if client.floating && !client.fullscreen {
            let mon = &self.monitors[client.mon];
            let w = max(client.w, 64);
            let h = max(client.h, 64);
            client.x = mon.x + (mon.w - w) / 2;
            client.y = mon.y + (mon.h - h) / 2;
            client.w = w;
            client.h = h;

            XMoveResizeWindow(self.display, w, client.x, client.y, client.w as u32, client.h as u32);
        }

        // Set border
        XSetWindowBorderWidth(self.display, w, self.config.border_width as u32);

        // Subscribe to events
        XSelectInput(self.display, w,
            EnterWindowMask | FocusChangeMask | PropertyChangeMask | StructureNotifyMask);

        // Set EWMH desktop property
        let desktop = ws as u64;
        XChangeProperty(
            self.display,
            w,
            self.atoms.net_wm_desktop,
            XA_CARDINAL,
            32,
            PropModeReplace,
            &desktop as *const u64 as *const u8,
            1,
        );

        // Add to workspace
        let client_ptr = Box::into_raw(client);
        (*client_ptr).next = self.workspaces[ws].take();
        self.workspaces[ws] = Some(Box::from_raw(client_ptr));

        // Add to lookup map
        self.clients_by_window.insert(w, client_ptr);

        // Map window
        XMapWindow(self.display, w);

        Some(client_ptr)
    }

    fn run(&mut self) {
        self.setup();

        unsafe {
            let mut event: XEvent = std::mem::zeroed();

            while self.running {
                XNextEvent(self.display, &mut event);
                self.handle_event(&mut event);
            }

            XCloseDisplay(self.display);
        }
    }

    unsafe fn handle_event(&mut self, event: *mut XEvent) {
        match (*event).get_type() {
            KeyPress => self.handle_key_press(event),
            ButtonPress => self.handle_button_press(event),
            ButtonRelease => self.handle_button_release(event),
            MotionNotify => self.handle_motion_notify(event),
            ConfigureRequest => self.handle_configure_request(event),
            MapRequest => self.handle_map_request(event),
            UnmapNotify => self.handle_unmap_notify(event),
            DestroyNotify => self.handle_destroy_notify(event),
            EnterNotify => self.handle_enter_notify(event),
            PropertyNotify => self.handle_property_notify(event),
            ClientMessage => self.handle_client_message(event),
            _ => {}
        }
    }

    unsafe fn handle_key_press(&mut self, event: *mut XEvent) {
        let xkey = XKeyEvent::from((*event).key);
        let keysym = XKeycodeToKeysym(self.display, xkey.keycode as u8, 0);

        for binding in &self.config.binds.clone() {
            if binding.keysym == keysym && binding.mods == xkey.state {
                match &binding.action {
                    Action::Func(f) => {
                        f();
                    }
                    Action::Cmd(cmd) => {
                        self.spawn_command(cmd);
                    }
                    Action::Workspace(ws) => {
                        if binding.action_type == TYPE_WS_CHANGE {
                            self.change_workspace(*ws as usize);
                        } else if binding.action_type == TYPE_WS_MOVE {
                            self.move_focused_to_workspace(*ws as usize);
                        }
                    }
                    Action::Scratchpad(sp) => {
                        match binding.action_type {
                            TYPE_SP_TOGGLE => self.toggle_scratchpad(*sp as usize),
                            TYPE_SP_CREATE => self.set_win_scratchpad(*sp as usize),
                            TYPE_SP_REMOVE => self.remove_scratchpad(*sp as usize),
                            _ => {}
                        }
                    }
                }
                break;
            }
        }
    }

    unsafe fn handle_button_press(&mut self, event: *mut XEvent) {
        let xbutton = XButtonEvent::from((*event).button);

        // Find client under cursor
        let client_win = self.find_client_window(xbutton.subwindow);
        if client_win == 0 {
            return;
        }

        // Focus the window
        self.focused = Some(client_win);
        self.set_input_focus(client_win, true, false);

        // Check if this is a mod+click for floating operations
        if (xbutton.state & self.config.modkey) != 0 {
            if let Some(&client_ptr) = self.clients_by_window.get(&client_win) {
                let client = &mut *client_ptr;

                // Auto-float tiled windows on drag
                if !client.floating && (xbutton.button == Button1 || xbutton.button == Button3) {
                    self.toggle_floating_for_window(client_win);
                }

                if client.floating {
                    // Start drag operation
                    self.drag_client = Some(client_win);
                    self.drag_start_x = xbutton.x_root;
                    self.drag_start_y = xbutton.y_root;
                    self.drag_orig_x = client.x;
                    self.drag_orig_y = client.y;
                    self.drag_orig_w = client.w;
                    self.drag_orig_h = client.h;

                    if xbutton.button == Button1 {
                        self.drag_mode = DragMode::Move;
                    } else if xbutton.button == Button3 {
                        self.drag_mode = DragMode::Resize;
                    }
                }
            }
        }
    }

    unsafe fn handle_button_release(&mut self, _event: *mut XEvent) {
        self.drag_mode = DragMode::None;
        self.drag_client = None;
    }

    unsafe fn handle_motion_notify(&mut self, event: *mut XEvent) {
        if self.drag_mode == DragMode::None || self.drag_client.is_none() {
            return;
        }

        let xmotion = XMotionEvent::from((*event).motion);
        let drag_win = self.drag_client.unwrap();

        if let Some(&client_ptr) = self.clients_by_window.get(&drag_win) {
            let client = &mut *client_ptr;

            match self.drag_mode {
                DragMode::Move => {
                    let dx = xmotion.x_root - self.drag_start_x;
                    let dy = xmotion.y_root - self.drag_start_y;
                    client.x = self.drag_orig_x + dx;
                    client.y = self.drag_orig_y + dy;

                    XMoveWindow(self.display, drag_win, client.x, client.y);
                }
                DragMode::Resize => {
                    let dx = xmotion.x_root - self.drag_start_x;
                    let dy = xmotion.y_root - self.drag_start_y;
                    client.w = max(MIN_WINDOW_SIZE, self.drag_orig_w + dx);
                    client.h = max(MIN_WINDOW_SIZE, self.drag_orig_h + dy);

                    XResizeWindow(self.display, drag_win, client.w as u32, client.h as u32);
                }
                _ => {}
            }
        }
    }

    unsafe fn handle_configure_request(&self, event: *mut XEvent) {
        let xce = XConfigureRequestEvent::from((*event).configure_request);
        let mut wc: XWindowChanges = std::mem::zeroed();

        wc.x = xce.x;
        wc.y = xce.y;
        wc.width = xce.width;
        wc.height = xce.height;
        wc.border_width = xce.border_width;
        wc.sibling = xce.above;
        wc.stack_mode = xce.detail;

        XConfigureWindow(self.display, xce.window, xce.value_mask as u32, &mut wc);
    }

    unsafe fn handle_map_request(&mut self, event: *mut XEvent) {
        let xmr = XMapRequestEvent::from((*event).map_request);

        // Check if already managed
        if self.clients_by_window.contains_key(&xmr.window) {
            return;
        }

        self.manage_window(xmr.window);
        self.tile();
        self.update_borders();
    }

    unsafe fn handle_unmap_notify(&mut self, event: *mut XEvent) {
        let xun = XUnmapEvent::from((*event).unmap);
        self.unmanage_window(xun.window);
    }

    unsafe fn handle_destroy_notify(&mut self, event: *mut XEvent) {
        let xdn = XDestroyWindowEvent::from((*event).destroy_window);
        self.unmanage_window(xdn.window);
    }

    unsafe fn unmanage_window(&mut self, w: Window) {
        if !self.clients_by_window.contains_key(&w) {
            return;
        }

        // Remove from scratchpads
        for i in 0..MAX_SCRATCHPADS {
            if self.scratchpads[i].client_win == Some(w) {
                self.scratchpads[i].client_win = None;
                self.scratchpads[i].enabled = false;
            }
        }

        // Find and remove from workspace
        for ws in 0..NUM_WORKSPACES {
            let mut prev: Option<*mut Client> = None;
            let mut current = self.workspaces[ws].as_mut().map(|b| &mut **b as *mut Client);

            while let Some(client_ptr) = current {
                let client = &mut *client_ptr;
                if client.win == w {
                    // Remove from linked list
                    if let Some(prev_ptr) = prev {
                        (*prev_ptr).next = client.next.take();
                    } else {
                        self.workspaces[ws] = client.next.take();
                    }

                    // Free the client
                    drop(Box::from_raw(client_ptr));
                    break;
                }
                prev = Some(client_ptr);
                current = client.next.as_mut().map(|b| &mut **b as *mut Client);
            }
        }

        self.clients_by_window.remove(&w);

        if self.focused == Some(w) {
            self.focused = None;
            self.focus_prev();
        }

        self.tile();
        self.update_borders();
    }

    unsafe fn handle_enter_notify(&mut self, event: *mut XEvent) {
        let xev = XCrossingEvent::from((*event).crossing);
        if xev.window != self.root {
            self.focused = Some(xev.window);
            self.set_input_focus(xev.window, false, false);
        }
    }

    unsafe fn handle_property_notify(&mut self, _event: *mut XEvent) {
        // Handle property changes (WM_NAME, etc.)
    }

    unsafe fn handle_client_message(&mut self, event: *mut XEvent) {
        let xev = XClientMessageEvent::from((*event).client_message);

        if xev.message_type == self.atoms.net_wm_state as u64 {
            // Handle fullscreen requests
            if xev.data.get_long(1) == self.atoms.net_wm_state_fullscreen as i64 ||
               xev.data.get_long(2) == self.atoms.net_wm_state_fullscreen as i64 {
                if let Some(&client_ptr) = self.clients_by_window.get(&xev.window) {
                    let action = xev.data.get_long(0);
                    let should_fullscreen = action == 1 || (action == 2 && !(*client_ptr).fullscreen);
                    self.apply_fullscreen(xev.window, should_fullscreen);
                }
            }
        }
    }

    fn change_workspace(&mut self, ws: usize) {
        if ws >= NUM_WORKSPACES || ws == self.current_ws {
            return;
        }

        unsafe {
            // Save which scratchpads are visible
            let mut visible_scratchpads = [false; MAX_SCRATCHPADS];
            for i in 0..MAX_SCRATCHPADS {
                if self.scratchpads[i].enabled {
                    if let Some(w) = self.scratchpads[i].client_win {
                        visible_scratchpads[i] = true;
                        XUnmapWindow(self.display, w);
                    }
                }
            }

            // Unmap current workspace windows
            let mut current = self.workspaces[self.current_ws].as_ref().map(|b| &**b as *const Client);
            while let Some(client_ptr) = current {
                let client = &*client_ptr;
                if client.mapped {
                    let is_scratchpad = self.scratchpads.iter()
                        .any(|sp| sp.client_win == Some(client.win));
                    if !is_scratchpad {
                        XUnmapWindow(self.display, client.win);
                    }
                }
                current = client.next.as_ref().map(|b| &**b as *const Client);
            }

            // Switch workspace
            self.current_ws = ws;

            // Map new workspace windows
            let mut current = self.workspaces[self.current_ws].as_ref().map(|b| &**b as *const Client);
            while let Some(client_ptr) = current {
                let client = &*client_ptr;
                if client.mapped {
                    let is_scratchpad = self.scratchpads.iter()
                        .any(|sp| sp.client_win == Some(client.win));
                    if !is_scratchpad {
                        XMapWindow(self.display, client.win);
                    }
                }
                current = client.next.as_ref().map(|b| &**b as *const Client);
            }

            // Migrate visible scratchpads to new workspace
            for i in 0..MAX_SCRATCHPADS {
                if visible_scratchpads[i] {
                    if let Some(w) = self.scratchpads[i].client_win {
                        // Move window to new workspace
                        if let Some(&client_ptr) = self.clients_by_window.get(&w) {
                            (*client_ptr).ws = ws;
                        }
                        XMapWindow(self.display, w);
                        XRaiseWindow(self.display, w);
                    }
                }
            }

            // Update EWMH current desktop
            let desktop = ws as u64;
            XChangeProperty(
                self.display,
                self.root,
                self.atoms.net_current_desktop,
                XA_CARDINAL,
                32,
                PropModeReplace,
                &desktop as *const u64 as *const u8,
                1,
            );

            self.tile();
            self.focus_prev();
            self.update_borders();
        }
    }

    fn move_focused_to_workspace(&mut self, ws: usize) {
        if ws >= NUM_WORKSPACES {
            return;
        }

        let focused_win = match self.focused {
            Some(w) => w,
            None => return,
        };

        unsafe {
            if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                let old_ws = (*client_ptr).ws;
                if old_ws == ws {
                    return;
                }

                // Remove from old workspace
                let mut prev: Option<*mut Client> = None;
                let mut current = self.workspaces[old_ws].as_mut().map(|b| &mut **b as *mut Client);

                while let Some(cur_ptr) = current {
                    if cur_ptr == client_ptr {
                        if let Some(prev_ptr) = prev {
                            (*prev_ptr).next = (*cur_ptr).next.take();
                        } else {
                            self.workspaces[old_ws] = (*cur_ptr).next.take();
                        }
                        break;
                    }
                    prev = Some(cur_ptr);
                    current = (*cur_ptr).next.as_mut().map(|b| &mut **b as *mut Client);
                }

                // Add to new workspace
                (*client_ptr).ws = ws;
                (*client_ptr).next = self.workspaces[ws].take();
                self.workspaces[ws] = Some(Box::from_raw(client_ptr));

                // Update EWMH property
                let desktop = ws as u64;
                XChangeProperty(
                    self.display,
                    focused_win,
                    self.atoms.net_wm_desktop,
                    XA_CARDINAL,
                    32,
                    PropModeReplace,
                    &desktop as *const u64 as *const u8,
                    1,
                );

                // If moving to different workspace, unmap it
                if ws != self.current_ws {
                    XUnmapWindow(self.display, focused_win);
                    self.focused = None;
                    self.focus_prev();
                }

                self.tile();
                self.update_borders();
            }
        }
    }

    unsafe fn tile(&mut self) {
        self.update_struts();

        for m in 0..self.n_mons {
            let mon = &self.monitors[m];

            // Calculate usable area
            let mon_x = mon.x + mon.reserve_left;
            let mon_y = mon.y + mon.reserve_top;
            let mon_width = max(1, mon.w - mon.reserve_left - mon.reserve_right);
            let mon_height = max(1, mon.h - mon.reserve_top - mon.reserve_bottom);

            // Collect tileable clients for this monitor
            let mut tileable: Vec<*mut Client> = Vec::new();
            let mut current = self.workspaces[self.current_ws].as_mut().map(|b| &mut **b as *mut Client);

            while let Some(client_ptr) = current {
                let client = &*client_ptr;
                if client.mapped && !client.floating && !client.fullscreen && client.mon == m {
                    tileable.push(client_ptr);
                }
                current = (*client_ptr).next.as_mut().map(|b| &mut **b as *mut Client);
            }

            if tileable.is_empty() {
                continue;
            }

            let gaps = self.config.gaps;
            let tile_x = mon_x + gaps;
            let tile_y = mon_y + gaps;
            let tile_width = max(1, mon_width - 2 * gaps);
            let tile_height = max(1, mon_height - 2 * gaps);

            let n_tileable = tileable.len();

            // Calculate master width
            let master_frac = self.config.master_width[m].max(MF_MIN).min(MF_MAX);
            let master_width = if n_tileable > 1 {
                (tile_width as f32 * master_frac) as i32
            } else {
                tile_width
            };
            let stack_width = if n_tileable > 1 {
                tile_width - master_width - gaps
            } else {
                0
            };

            // Tile master window
            let master = &mut *tileable[0];
            let border_width = 2 * self.config.border_width;
            master.x = tile_x;
            master.y = tile_y;
            master.w = max(1, master_width - border_width);
            master.h = max(1, tile_height - border_width);

            XMoveResizeWindow(
                self.display,
                master.win,
                master.x,
                master.y,
                master.w as u32,
                master.h as u32,
            );
            XSetWindowBorderWidth(self.display, master.win, self.config.border_width as u32);

            if n_tileable == 1 {
                continue;
            }

            // Tile stack windows
            let n_stack = n_tileable - 1;
            let stack_height = tile_height / n_stack as i32;

            for (i, &client_ptr) in tileable[1..].iter().enumerate() {
                let client = &mut *client_ptr;
                let is_last = i == n_stack - 1;

                client.x = tile_x + master_width + gaps;
                client.y = tile_y + (i as i32 * (stack_height + gaps));
                client.w = max(1, stack_width - border_width);

                if is_last {
                    // Last window takes remaining height
                    client.h = max(1, tile_y + tile_height - client.y - border_width);
                } else {
                    client.h = max(1, stack_height - gaps - border_width);
                }

                XMoveResizeWindow(
                    self.display,
                    client.win,
                    client.x,
                    client.y,
                    client.w as u32,
                    client.h as u32,
                );
                XSetWindowBorderWidth(self.display, client.win, self.config.border_width as u32);
            }
        }

        self.update_borders();
    }

    unsafe fn update_struts(&mut self) {
        // Reset reserves
        for mon in &mut self.monitors {
            mon.reserve_left = 0;
            mon.reserve_right = 0;
            mon.reserve_top = 0;
            mon.reserve_bottom = 0;
        }

        // Query for dock windows and their struts
        // This is a simplified version - full implementation would query all windows
    }

    unsafe fn update_borders(&self) {
        let mut current = self.workspaces[self.current_ws].as_ref().map(|b| &**b as *const Client);

        while let Some(client_ptr) = current {
            let client = &*client_ptr;
            let color = if self.focused == Some(client.win) {
                self.config.border_foc_col
            } else {
                self.config.border_ufoc_col
            };

            XSetWindowBorder(self.display, client.win, color as u64);
            current = client.next.as_ref().map(|b| &**b as *const Client);
        }
    }

    unsafe fn set_input_focus(&mut self, w: Window, raise_win: bool, warp: bool) {
        if let Some(&client_ptr) = self.clients_by_window.get(&w) {
            let client = &*client_ptr;

            if raise_win {
                XRaiseWindow(self.display, w);
            }

            XSetInputFocus(self.display, w, RevertToPointerRoot, CurrentTime);
            self.focused = Some(w);

            if warp && self.config.warp_cursor {
                XWarpPointer(
                    self.display,
                    0,
                    w,
                    0, 0, 0, 0,
                    client.w / 2,
                    client.h / 2,
                );
            }

            // Update EWMH active window
            XChangeProperty(
                self.display,
                self.root,
                self.atoms.net_active_window,
                XA_WINDOW,
                32,
                PropModeReplace,
                &w as *const Window as *const u8,
                1,
            );

            self.update_borders();
        }
    }

    unsafe fn focus_prev(&mut self) {
        let mut current = self.workspaces[self.current_ws].as_ref().map(|b| &**b as *const Client);

        while let Some(client_ptr) = current {
            let client = &*client_ptr;
            if client.mapped && client.mon == self.current_mon {
                self.set_input_focus(client.win, true, false);
                return;
            }
            current = client.next.as_ref().map(|b| &**b as *const Client);
        }

        self.focused = None;
    }

    fn toggle_scratchpad(&mut self, n: usize) {
        if n >= MAX_SCRATCHPADS || self.scratchpads[n].client_win.is_none() {
            return;
        }

        unsafe {
            let win = self.scratchpads[n].client_win.unwrap();

            if let Some(&client_ptr) = self.clients_by_window.get(&win) {
                let client = &mut *client_ptr;

                // Move to current workspace if needed
                if client.ws != self.current_ws {
                    // Remove from old workspace
                    let old_ws = client.ws;
                    let mut prev: Option<*mut Client> = None;
                    let mut current = self.workspaces[old_ws].as_mut().map(|b| &mut **b as *mut Client);

                    while let Some(cur_ptr) = current {
                        if cur_ptr == client_ptr {
                            if let Some(prev_ptr) = prev {
                                (*prev_ptr).next = (*cur_ptr).next.take();
                            } else {
                                self.workspaces[old_ws] = (*cur_ptr).next.take();
                            }
                            break;
                        }
                        prev = Some(cur_ptr);
                        current = (*cur_ptr).next.as_mut().map(|b| &mut **b as *mut Client);
                    }

                    // Add to current workspace
                    client.ws = self.current_ws;
                    (*client_ptr).next = self.workspaces[self.current_ws].take();
                    self.workspaces[self.current_ws] = Some(Box::from_raw(client_ptr));
                }

                client.mon = self.current_mon;

                // Toggle visibility
                if self.scratchpads[n].enabled {
                    XUnmapWindow(self.display, win);
                    client.mapped = false;
                    self.scratchpads[n].enabled = false;
                    self.focus_prev();
                } else {
                    XMapWindow(self.display, win);
                    client.mapped = true;
                    self.scratchpads[n].enabled = true;
                    self.set_input_focus(win, true, true);
                }

                self.tile();
                self.update_borders();
            }
        }
    }

    fn set_win_scratchpad(&mut self, n: usize) {
        if n >= MAX_SCRATCHPADS || self.focused.is_none() {
            return;
        }

        unsafe {
            let focused_win = self.focused.unwrap();

            // Restore previous scratchpad if exists
            if let Some(prev_win) = self.scratchpads[n].client_win {
                XMapWindow(self.display, prev_win);
                if let Some(&client_ptr) = self.clients_by_window.get(&prev_win) {
                    (*client_ptr).mapped = true;
                }
            }

            // Set new scratchpad
            self.scratchpads[n].client_win = Some(focused_win);
            self.scratchpads[n].enabled = false;

            XUnmapWindow(self.display, focused_win);
            if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                (*client_ptr).mapped = false;
            }

            self.focused = None;
            self.focus_prev();
            self.tile();
            self.update_borders();
        }
    }

    fn remove_scratchpad(&mut self, n: usize) {
        if n >= MAX_SCRATCHPADS || self.scratchpads[n].client_win.is_none() {
            return;
        }

        unsafe {
            if let Some(win) = self.scratchpads[n].client_win {
                XMapWindow(self.display, win);
                if let Some(&client_ptr) = self.clients_by_window.get(&win) {
                    (*client_ptr).mapped = true;
                }
            }

            self.scratchpads[n].client_win = None;
            self.scratchpads[n].enabled = false;

            self.tile();
            self.update_borders();
        }
    }

    fn toggle_floating_for_window(&mut self, w: Window) {
        unsafe {
            if let Some(&client_ptr) = self.clients_by_window.get(&w) {
                let client = &mut *client_ptr;

                // Exit fullscreen first
                if client.fullscreen {
                    self.apply_fullscreen(w, false);
                }

                client.floating = !client.floating;

                if client.floating {
                    // Capture current geometry
                    let mut wa: XWindowAttributes = std::mem::zeroed();
                    if XGetWindowAttributes(self.display, w, &mut wa) != 0 {
                        client.x = wa.x;
                        client.y = wa.y;
                        client.w = wa.width;
                        client.h = wa.height;
                    }
                } else {
                    client.mon = self.get_monitor_for_client(client);
                }

                self.tile();
                self.update_borders();

                if client.floating {
                    self.set_input_focus(w, true, false);
                }
            }
        }
    }

    unsafe fn apply_fullscreen(&mut self, w: Window, fullscreen: bool) {
        if let Some(&client_ptr) = self.clients_by_window.get(&w) {
            let client = &mut *client_ptr;

            if client.fullscreen == fullscreen {
                return;
            }

            client.fullscreen = fullscreen;

            if fullscreen {
                // Save original geometry
                client.orig_x = client.x;
                client.orig_y = client.y;
                client.orig_w = client.w;
                client.orig_h = client.h;

                // Set to monitor size
                let mon = &self.monitors[client.mon];
                client.x = mon.x;
                client.y = mon.y;
                client.w = mon.w;
                client.h = mon.h;

                XSetWindowBorderWidth(self.display, w, 0);
                XMoveResizeWindow(self.display, w, client.x, client.y, client.w as u32, client.h as u32);
                XRaiseWindow(self.display, w);
            } else {
                // Restore original geometry
                client.x = client.orig_x;
                client.y = client.orig_y;
                client.w = client.orig_w;
                client.h = client.orig_h;

                XSetWindowBorderWidth(self.display, w, self.config.border_width as u32);
                self.tile();
            }

            // Update EWMH state
            if fullscreen {
                XChangeProperty(
                    self.display,
                    w,
                    self.atoms.net_wm_state,
                    XA_ATOM,
                    32,
                    PropModeReplace,
                    &self.atoms.net_wm_state_fullscreen as *const u64 as *const u8,
                    1,
                );
            } else {
                XDeleteProperty(self.display, w, self.atoms.net_wm_state);
            }

            self.update_borders();
        }
    }

    unsafe fn window_should_float(&self, w: Window) -> bool {
        // Check EWMH window type
        let mut actual_type: u64 = 0;
        let mut actual_format: i32 = 0;
        let mut n_items: u64 = 0;
        let mut bytes_after: u64 = 0;
        let mut prop: *mut u8 = ptr::null_mut();

        if XGetWindowProperty(
            self.display,
            w,
            self.atoms.net_wm_window_type,
            0,
            64,
            0,
            XA_ATOM,
            &mut actual_type,
            &mut actual_format,
            &mut n_items,
            &mut bytes_after,
            &mut prop,
        ) == 0 && !prop.is_null() {
            let types = std::slice::from_raw_parts(prop as *const u64, n_items as usize);
            for &wtype in types {
                if wtype == self.atoms.net_wm_window_type_utility ||
                   wtype == self.atoms.net_wm_window_type_dialog ||
                   wtype == self.atoms.net_wm_window_type_toolbar ||
                   wtype == self.atoms.net_wm_window_type_splash ||
                   wtype == self.atoms.net_wm_window_type_popup_menu ||
                   wtype == self.atoms.net_wm_window_type_menu ||
                   wtype == self.atoms.net_wm_window_type_dropdown_menu ||
                   wtype == self.atoms.net_wm_window_type_tooltip ||
                   wtype == self.atoms.net_wm_window_type_notification {
                    XFree(prop as *mut _);
                    return true;
                }
            }
            XFree(prop as *mut _);
        }

        // Check user config
        let mut ch: XClassHint = std::mem::zeroed();
        if XGetClassHint(self.display, w, &mut ch) != 0 {
            for rule in &self.config.should_float {
                if rule.is_empty() {
                    continue;
                }

                let class_name = if !ch.res_class.is_null() {
                    std::ffi::CStr::from_ptr(ch.res_class).to_string_lossy()
                } else {
                    std::borrow::Cow::Borrowed("")
                };

                let res_name = if !ch.res_name.is_null() {
                    std::ffi::CStr::from_ptr(ch.res_name).to_string_lossy()
                } else {
                    std::borrow::Cow::Borrowed("")
                };

                if class_name == rule[0] || res_name == rule[0] {
                    if !ch.res_class.is_null() {
                        XFree(ch.res_class as *mut _);
                    }
                    if !ch.res_name.is_null() {
                        XFree(ch.res_name as *mut _);
                    }
                    return true;
                }
            }

            if !ch.res_class.is_null() {
                XFree(ch.res_class as *mut _);
            }
            if !ch.res_name.is_null() {
                XFree(ch.res_name as *mut _);
            }
        }

        // Check transient
        let mut transient: Window = 0;
        if XGetTransientForHint(self.display, w, &mut transient) != 0 {
            return true;
        }

        false
    }

    unsafe fn window_should_start_fullscreen(&self, w: Window) -> bool {
        // Check EWMH state
        let mut actual_type: u64 = 0;
        let mut actual_format: i32 = 0;
        let mut n_items: u64 = 0;
        let mut bytes_after: u64 = 0;
        let mut prop: *mut u8 = ptr::null_mut();

        if XGetWindowProperty(
            self.display,
            w,
            self.atoms.net_wm_state,
            0,
            64,
            0,
            XA_ATOM,
            &mut actual_type,
            &mut actual_format,
            &mut n_items,
            &mut bytes_after,
            &mut prop,
        ) == 0 && !prop.is_null() {
            let states = std::slice::from_raw_parts(prop as *const u64, n_items as usize);
            for &state in states {
                if state == self.atoms.net_wm_state_fullscreen {
                    XFree(prop as *mut _);
                    return true;
                }
            }
            XFree(prop as *mut _);
        }

        false
    }

    unsafe fn window_is_dock(&self, w: Window) -> bool {
        let mut actual_type: u64 = 0;
        let mut actual_format: i32 = 0;
        let mut n_items: u64 = 0;
        let mut bytes_after: u64 = 0;
        let mut prop: *mut u8 = ptr::null_mut();

        if XGetWindowProperty(
            self.display,
            w,
            self.atoms.net_wm_window_type,
            0,
            64,
            0,
            XA_ATOM,
            &mut actual_type,
            &mut actual_format,
            &mut n_items,
            &mut bytes_after,
            &mut prop,
        ) == 0 && !prop.is_null() {
            let types = std::slice::from_raw_parts(prop as *const u64, n_items as usize);
            for &wtype in types {
                if wtype == self.atoms.net_wm_window_type_dock {
                    XFree(prop as *mut _);
                    return true;
                }
            }
            XFree(prop as *mut _);
        }

        false
    }

    fn get_monitor_for_client(&self, client: &Client) -> usize {
        let cx = client.x + client.w / 2;
        let cy = client.y + client.h / 2;

        for (i, mon) in self.monitors.iter().enumerate() {
            if cx >= mon.x && cx < mon.x + mon.w &&
               cy >= mon.y && cy < mon.y + mon.h {
                return i;
            }
        }

        self.current_mon
    }

    unsafe fn find_client_window(&self, w: Window) -> Window {
        if w == 0 || w == self.root {
            return 0;
        }

        if self.clients_by_window.contains_key(&w) {
            return w;
        }

        // Check parent
        let mut root_return: Window = 0;
        let mut parent: Window = 0;
        let mut children: *mut Window = ptr::null_mut();
        let mut nchildren: u32 = 0;

        if XQueryTree(self.display, w, &mut root_return, &mut parent, &mut children, &mut nchildren) != 0 {
            if !children.is_null() {
                XFree(children as *mut _);
            }
            if parent != 0 && parent != self.root {
                return self.find_client_window(parent);
            }
        }

        w
    }

    fn spawn_command(&self, cmd: &[String]) {
        if cmd.is_empty() {
            return;
        }

        unsafe {
            match std::process::Command::new(&cmd[0])
                .args(&cmd[1..])
                .pre_exec(|| {
                    // Double fork to avoid zombies
                    if libc::fork() != 0 {
                        std::process::exit(0);
                    }
                    Ok(())
                })
                .spawn() {
                Ok(mut child) => {
                    let _ = child.wait();
                }
                Err(e) => eprintln!("Failed to spawn command {:?}: {}", cmd, e),
            }
        }
    }

    // Additional helper methods

    pub fn close_focused(&mut self) {
        let focused_win = match self.focused {
            Some(w) => w,
            None => return,
        };

        unsafe {
            // Remove from scratchpads if present
            for i in 0..MAX_SCRATCHPADS {
                if self.scratchpads[i].client_win == Some(focused_win) {
                    self.scratchpads[i].client_win = None;
                    self.scratchpads[i].enabled = false;
                    break;
                }
            }

            // Try WM_DELETE_WINDOW protocol first
            let mut protocols: *mut u64 = ptr::null_mut();
            let mut n_protocols: i32 = 0;

            if XGetWMProtocols(
                self.display,
                focused_win,
                &mut protocols as *mut *mut u64 as *mut *mut u64,
                &mut n_protocols,
            ) != 0 && !protocols.is_null() {
                let protocol_slice = std::slice::from_raw_parts(protocols, n_protocols as usize);

                for &protocol in protocol_slice {
                    if protocol == self.atoms.wm_delete_window {
                        // Send WM_DELETE_WINDOW message
                        let mut ev: XEvent = std::mem::zeroed();
                        ev.client_message.type_ = ClientMessage;
                        ev.client_message.window = focused_win;
                        ev.client_message.message_type = self.atoms.wm_protocols;
                        ev.client_message.format = 32;
                        ev.client_message.data.set_long(0, self.atoms.wm_delete_window as i64);
                        ev.client_message.data.set_long(1, CurrentTime as i64);

                        XSendEvent(self.display, focused_win, 0, 0, &mut ev);
                        XFree(protocols as *mut _);
                        return;
                    }
                }
                XFree(protocols as *mut _);
            }

            // Fallback: forcefully close
            XUnmapWindow(self.display, focused_win);
            XKillClient(self.display, focused_win);
        }
    }

    pub fn inc_gaps(&mut self) {
        self.config.gaps += 1;
        unsafe {
            self.tile();
            self.update_borders();
        }
    }

    pub fn dec_gaps(&mut self) {
        if self.config.gaps > 0 {
            self.config.gaps -= 1;
            unsafe {
                self.tile();
                self.update_borders();
            }
        }
    }

    pub fn focus_next(&mut self) {
        unsafe {
            // Get workspace head
            let head = match &self.workspaces[self.current_ws] {
                Some(client_box) => &**client_box as *const Client,
                None => return,
            };

            // Start from focused or head
            let start = self.focused
                .and_then(|w| self.clients_by_window.get(&w).copied())
                .unwrap_or(head);

            let mut current = start;
            let mut found = None;

            loop {
                // Move to next (circular)
                current = if let Some(next) = (*current).next.as_ref() {
                    &**next as *const Client
                } else {
                    head
                };

                let client = &*current;
                if client.mapped && client.mon == self.current_mon {
                    found = Some(client.win);
                    break;
                }

                if current == start {
                    break; // Wrapped around
                }
            }

            if let Some(win) = found {
                self.set_input_focus(win, true, true);
            }
        }
    }

    pub fn focus_prev(&mut self) {
        unsafe {
            let head = match &self.workspaces[self.current_ws] {
                Some(client_box) => &**client_box as *const Client,
                None => return,
            };

            let start = self.focused
                .and_then(|w| self.clients_by_window.get(&w).copied())
                .unwrap_or(head);

            let mut current = start;
            let mut found = None;

            loop {
                // Find previous node
                let mut prev = None;
                let mut p = head;

                while p != current {
                    prev = Some(p);
                    p = if let Some(next) = (*p).next.as_ref() {
                        &**next as *const Client
                    } else {
                        break;
                    };
                }

                current = if let Some(prev_ptr) = prev {
                    prev_ptr
                } else {
                    // Wrap to tail
                    let mut tail = head;
                    while let Some(next) = (*tail).next.as_ref() {
                        tail = &**next as *const Client;
                    }
                    tail
                };

                let client = &*current;
                if client.mapped && client.mon == self.current_mon {
                    found = Some(client.win);
                    break;
                }

                if current == start {
                    break;
                }
            }

            if let Some(win) = found {
                self.set_input_focus(win, true, true);
            }
        }
    }

    pub fn toggle_fullscreen(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let fullscreen = !(*client_ptr).fullscreen;
                    self.apply_fullscreen(focused_win, fullscreen);
                }
            }
        }
    }

    pub fn toggle_floating_global(&mut self) {
        self.global_floating = !self.global_floating;

        unsafe {
            // Check if any tiled windows exist
            let mut any_tiled = false;
            let mut current = self.workspaces[self.current_ws].as_ref().map(|b| &**b as *const Client);

            while let Some(client_ptr) = current {
                let client = &*client_ptr;
                if !client.floating {
                    any_tiled = true;
                    break;
                }
                current = client.next.as_ref().map(|b| &**b as *const Client);
            }

            // Set all windows to same state
            let mut current = self.workspaces[self.current_ws].as_mut().map(|b| &mut **b as *mut Client);

            while let Some(client_ptr) = current {
                let client = &mut *client_ptr;
                client.floating = any_tiled;

                if client.floating {
                    // Preserve current position
                    let mut wa: XWindowAttributes = std::mem::zeroed();
                    if XGetWindowAttributes(self.display, client.win, &mut wa) != 0 {
                        client.x = wa.x;
                        client.y = wa.y;
                        client.w = wa.width;
                        client.h = wa.height;

                        XConfigureWindow(
                            self.display,
                            client.win,
                            (CWX | CWY | CWWidth | CWHeight) as u32,
                            &mut XWindowChanges {
                                x: client.x,
                                y: client.y,
                                width: client.w,
                                height: client.h,
                                border_width: 0,
                                sibling: 0,
                                stack_mode: 0,
                            },
                        );
                        XRaiseWindow(self.display, client.win);
                    }
                }

                current = (*client_ptr).next.as_mut().map(|b| &mut **b as *mut Client);
            }

            self.tile();
            self.update_borders();
        }
    }

    pub fn centre_window(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let client = &mut *client_ptr;

                    if !client.mapped || !client.floating {
                        return;
                    }

                    client.mon = self.get_monitor_for_client(client);
                    let mon = &self.monitors[client.mon];

                    let x = mon.x + (mon.w - client.w) / 2;
                    let y = mon.y + (mon.h - client.h) / 2;

                    client.x = x;
                    client.y = y;

                    XMoveWindow(self.display, focused_win, x, y);
                }
            }
        }
    }

    pub fn resize_master_add(&mut self) {
        let mon = if let Some(focused_win) = self.focused {
            unsafe {
                self.clients_by_window.get(&focused_win)
                    .map(|&ptr| (*ptr).mon)
                    .unwrap_or(0)
            }
        } else {
            0
        };

        if self.config.master_width[mon] < MF_MAX - 0.001 {
            self.config.master_width[mon] += self.config.resize_master_amt as f32 / 100.0;
            unsafe {
                self.tile();
                self.update_borders();
            }
        }
    }

    pub fn resize_master_sub(&mut self) {
        let mon = if let Some(focused_win) = self.focused {
            unsafe {
                self.clients_by_window.get(&focused_win)
                    .map(|&ptr| (*ptr).mon)
                    .unwrap_or(0)
            }
        } else {
            0
        };

        if self.config.master_width[mon] > MF_MIN + 0.001 {
            self.config.master_width[mon] -= self.config.resize_master_amt as f32 / 100.0;
            unsafe {
                self.tile();
                self.update_borders();
            }
        }
    }

    pub fn move_win_up(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let client = &mut *client_ptr;
                    if !client.floating {
                        return;
                    }

                    client.y -= self.config.move_window_amt;
                    XMoveWindow(self.display, focused_win, client.x, client.y);
                }
            }
        }
    }

    pub fn move_win_down(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let client = &mut *client_ptr;
                    if !client.floating {
                        return;
                    }

                    client.y += self.config.move_window_amt;
                    XMoveWindow(self.display, focused_win, client.x, client.y);
                }
            }
        }
    }

    pub fn move_win_left(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let client = &mut *client_ptr;
                    if !client.floating {
                        return;
                    }

                    client.x -= self.config.move_window_amt;
                    XMoveWindow(self.display, focused_win, client.x, client.y);
                }
            }
        }
    }

    pub fn move_win_right(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let client = &mut *client_ptr;
                    if !client.floating {
                        return;
                    }

                    client.x += self.config.move_window_amt;
                    XMoveWindow(self.display, focused_win, client.x, client.y);
                }
            }
        }
    }

    pub fn resize_win_up(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let client = &mut *client_ptr;
                    if !client.floating {
                        return;
                    }

                    let new_h = client.h - self.config.resize_window_amt;
                    client.h = max(MIN_WINDOW_SIZE, new_h);
                    XResizeWindow(self.display, focused_win, client.w as u32, client.h as u32);
                }
            }
        }
    }

    pub fn resize_win_down(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let client = &mut *client_ptr;
                    if !client.floating {
                        return;
                    }

                    let mon = &self.monitors[client.mon];
                    let new_h = client.h + self.config.resize_window_amt;
                    let max_h = mon.h - (client.y - mon.y);
                    client.h = min(max_h, max(MIN_WINDOW_SIZE, new_h));
                    XResizeWindow(self.display, focused_win, client.w as u32, client.h as u32);
                }
            }
        }
    }

    pub fn resize_win_left(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let client = &mut *client_ptr;
                    if !client.floating {
                        return;
                    }

                    let new_w = client.w - self.config.resize_window_amt;
                    client.w = max(MIN_WINDOW_SIZE, new_w);
                    XResizeWindow(self.display, focused_win, client.w as u32, client.h as u32);
                }
            }
        }
    }

    pub fn resize_win_right(&mut self) {
        if let Some(focused_win) = self.focused {
            unsafe {
                if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                    let client = &mut *client_ptr;
                    if !client.floating {
                        return;
                    }

                    let mon = &self.monitors[client.mon];
                    let new_w = client.w + self.config.resize_window_amt;
                    let max_w = mon.w - (client.x - mon.x);
                    client.w = min(max_w, max(MIN_WINDOW_SIZE, new_w));
                    XResizeWindow(self.display, focused_win, client.w as u32, client.h as u32);
                }
            }
        }
    }

    pub fn focus_next_mon(&mut self) {
        if self.n_mons <= 1 {
            return;
        }

        let target_mon = (self.current_mon + 1) % self.n_mons;

        unsafe {
            // Find first window on target monitor
            let mut target_win = None;
            let mut current = self.workspaces[self.current_ws].as_ref().map(|b| &**b as *const Client);

            while let Some(client_ptr) = current {
                let client = &*client_ptr;
                if client.mon == target_mon && client.mapped && !client.fullscreen {
                    target_win = Some(client.win);
                    break;
                }
                current = client.next.as_ref().map(|b| &**b as *const Client);
            }

            self.current_mon = target_mon;

            if let Some(win) = target_win {
                self.set_input_focus(win, true, true);
            } else {
                // No windows, warp cursor to monitor center
                let mon = &self.monitors[target_mon];
                let center_x = mon.x + mon.w / 2;
                let center_y = mon.y + mon.h / 2;
                XWarpPointer(self.display, 0, self.root, 0, 0, 0, 0, center_x, center_y);
                XSync(self.display, 0);
            }
        }
    }

    pub fn focus_prev_mon(&mut self) {
        if self.n_mons <= 1 {
            return;
        }

        let target_mon = (self.current_mon + self.n_mons - 1) % self.n_mons;

        unsafe {
            let mut target_win = None;
            let mut current = self.workspaces[self.current_ws].as_ref().map(|b| &**b as *const Client);

            while let Some(client_ptr) = current {
                let client = &*client_ptr;
                if client.mon == target_mon && client.mapped && !client.fullscreen {
                    target_win = Some(client.win);
                    break;
                }
                current = client.next.as_ref().map(|b| &**b as *const Client);
            }

            self.current_mon = target_mon;

            if let Some(win) = target_win {
                self.set_input_focus(win, true, true);
            } else {
                let mon = &self.monitors[target_mon];
                let center_x = mon.x + mon.w / 2;
                let center_y = mon.y + mon.h / 2;
                XWarpPointer(self.display, 0, self.root, 0, 0, 0, 0, center_x, center_y);
                XSync(self.display, 0);
            }
        }
    }

    pub fn move_next_mon(&mut self) {
        if self.n_mons <= 1 || self.focused.is_none() {
            return;
        }

        let focused_win = self.focused.unwrap();

        unsafe {
            if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                let client = &mut *client_ptr;
                let target_mon = (client.mon + 1) % self.n_mons;

                client.mon = target_mon;
                self.current_mon = target_mon;

                if client.floating {
                    let mon = &self.monitors[target_mon];
                    let x = (mon.x + (mon.w - client.w) / 2).max(mon.x).min(mon.x + mon.w - client.w);
                    let y = (mon.y + (mon.h - client.h) / 2).max(mon.y).min(mon.y + mon.h - client.h);

                    client.x = x;
                    client.y = y;
                    XMoveWindow(self.display, focused_win, x, y);
                }

                self.tile();
                self.update_borders();
            }
        }
    }

    pub fn move_prev_mon(&mut self) {
        if self.n_mons <= 1 || self.focused.is_none() {
            return;
        }

        let focused_win = self.focused.unwrap();

        unsafe {
            if let Some(&client_ptr) = self.clients_by_window.get(&focused_win) {
                let client = &mut *client_ptr;
                let target_mon = (client.mon + self.n_mons - 1) % self.n_mons;

                client.mon = target_mon;
                self.current_mon = target_mon;

                if client.floating {
                    let mon = &self.monitors[target_mon];
                    let x = (mon.x + (mon.w - client.w) / 2).max(mon.x).min(mon.x + mon.w - client.w);
                    let y = (mon.y + (mon.h - client.h) / 2).max(mon.y).min(mon.y + mon.h - client.h);

                    client.x = x;
                    client.y = y;
                    XMoveWindow(self.display, focused_win, x, y);
                }

                self.tile();
                self.update_borders();
            }
        }
    }

    pub fn move_master_next(&mut self) {
        unsafe {
            // Need at least 2 windows
            let head = match &mut self.workspaces[self.current_ws] {
                Some(client_box) if client_box.next.is_some() => client_box,
                _ => return,
            };

            // Remove first from list
            let mut first = self.workspaces[self.current_ws].take().unwrap();
            self.workspaces[self.current_ws] = first.next.take();

            // Append to tail
            let mut current = self.workspaces[self.current_ws].as_mut().unwrap();
            while current.next.is_some() {
                current = current.next.as_mut().unwrap();
            }
            current.next = Some(first);

            self.tile();
            self.update_borders();
        }
    }

    pub fn move_master_prev(&mut self) {
        unsafe {
            let head = match &mut self.workspaces[self.current_ws] {
                Some(client_box) if client_box.next.is_some() => client_box,
                _ => return,
            };

            // Find tail and its predecessor
            let mut current = self.workspaces[self.current_ws].as_mut().map(|b| &mut **b as *mut Client).unwrap();
            let mut prev: Option<*mut Client> = None;

            while (*current).next.is_some() {
                prev = Some(current);
                current = (*current).next.as_mut().map(|b| &mut **b as *mut Client).unwrap();
            }

            // Remove tail
            if let Some(prev_ptr) = prev {
                let tail = (*prev_ptr).next.take().unwrap();
                // Insert at head
                let old_head = self.workspaces[self.current_ws].take().unwrap();
                let mut tail_box = tail;
                tail_box.next = Some(old_head);
                self.workspaces[self.current_ws] = Some(tail_box);
            }

            self.tile();
            self.update_borders();
        }
    }
}

impl Drop for WindowManager {
    fn drop(&mut self) {
        unsafe {
            // Clean up all clients
            for ws in 0..NUM_WORKSPACES {
                while let Some(client_box) = self.workspaces[ws].take() {
                    self.workspaces[ws] = client_box.next;
                }
            }

            if !self.display.is_null() {
                XCloseDisplay(self.display);
            }
        }
    }
}
