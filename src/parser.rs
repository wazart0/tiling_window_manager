// Configuration parser for twmxrc

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::env;
use x11::xlib::XStringToKeysym;
use crate::types::*;
use crate::wm_functions::*;

pub struct CommandTable;

impl CommandTable {
    pub fn get_function(name: &str) -> Option<fn()> {
        match name {
            "close_window" => Some(close_focused as fn()),
            "decrease_gaps" => Some(dec_gaps as fn()),
            "focus_next" => Some(focus_next as fn()),
            "focus_prev" => Some(focus_prev as fn()),
            "focus_next_mon" => Some(focus_next_mon as fn()),
            "focus_prev_mon" => Some(focus_prev_mon as fn()),
            "increase_gaps" => Some(inc_gaps as fn()),
            "master_next" => Some(move_master_next as fn()),
            "master_prev" => Some(move_master_prev as fn()),
            "move_next_mon" => Some(move_next_mon as fn()),
            "move_prev_mon" => Some(move_prev_mon as fn()),
            "move_win_up" => Some(move_win_up as fn()),
            "move_win_down" => Some(move_win_down as fn()),
            "move_win_left" => Some(move_win_left as fn()),
            "move_win_right" => Some(move_win_right as fn()),
            "resize_win_up" => Some(resize_win_up as fn()),
            "resize_win_down" => Some(resize_win_down as fn()),
            "resize_win_left" => Some(resize_win_left as fn()),
            "resize_win_right" => Some(resize_win_right as fn()),
            "quit" => Some(quit as fn()),
            "reload_config" => Some(reload_config as fn()),
            "master_increase" => Some(resize_master_add as fn()),
            "master_decrease" => Some(resize_master_sub as fn()),
            "stack_increase" => Some(resize_stack_add as fn()),
            "stack_decrease" => Some(resize_stack_sub as fn()),
            "toggle_floating" => Some(toggle_floating as fn()),
            "global_floating" => Some(toggle_floating_global as fn()),
            "fullscreen" => Some(toggle_fullscreen as fn()),
            "centre_window" => Some(centre_window as fn()),
            _ => None,
        }
    }
}

fn strip(s: &str) -> &str {
    s.trim()
}

fn strip_quotes(s: &str) -> String {
    let mut result = s.to_string();
    if result.starts_with('"') {
        result = result[1..].to_string();
    }
    if result.ends_with('"') {
        result.pop();
    }
    result
}

fn parse_keysym(key: &str) -> u64 {
    unsafe {
        let c_key = std::ffi::CString::new(key).unwrap();
        let ks = XStringToKeysym(c_key.as_ptr());
        if ks != 0 {
            return ks;
        }

        // Try capitalizing first letter
        let mut chars: Vec<char> = key.chars().collect();
        if !chars.is_empty() {
            chars[0] = chars[0].to_uppercase().next().unwrap_or(chars[0]);
            let capitalized = chars.iter().collect::<String>();
            let c_cap = std::ffi::CString::new(capitalized).unwrap();
            let ks = XStringToKeysym(c_cap.as_ptr());
            if ks != 0 {
                return ks;
            }
        }

        // Try all uppercase
        let upper = key.to_uppercase();
        let c_upper = std::ffi::CString::new(upper).unwrap();
        let ks = XStringToKeysym(c_upper.as_ptr());
        if ks != 0 {
            return ks;
        }

        eprintln!("twmxrc: unknown keysym '{}'", key);
        0
    }
}

fn parse_combo(combo: &str, cfg: &Config) -> (u32, u64) {
    let mut mods: u32 = 0;
    let mut keysym: u64 = 0;

    let normalized = combo.replace('+', " ");
    let parts: Vec<&str> = normalized.split_whitespace().collect();

    for part in parts {
        match part {
            "mod" => mods |= cfg.modkey,
            "shift" => mods |= x11::xlib::ShiftMask,
            "ctrl" => mods |= x11::xlib::ControlMask,
            "alt" => mods |= x11::xlib::Mod1Mask,
            "super" => mods |= x11::xlib::Mod4Mask,
            _ => {
                keysym = parse_keysym(part);
            }
        }
    }

    (mods, keysym)
}

pub fn parse_mods(mods_str: &str, cfg: &Config) -> u32 {
    let (mods, _) = parse_combo(mods_str, cfg);
    mods
}

pub fn parse_col(hex: &str) -> i64 {
    let hex_clean = hex.trim_start_matches('#');
    i64::from_str_radix(hex_clean, 16).unwrap_or(0)
}

fn build_argv(cmd: &str) -> Vec<String> {
    // Simple shell word splitting
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in cmd.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
            }
            ' ' if !in_quotes => {
                if !current.is_empty() {
                    args.push(current.clone());
                    current.clear();
                }
            }
            _ => {
                current.push(ch);
            }
        }
    }

    if !current.is_empty() {
        args.push(current);
    }

    args
}

fn find_config_file() -> Option<PathBuf> {
    let home = env::var("HOME").ok()?;

    // Check XDG_CONFIG_HOME
    if let Ok(xdg_config) = env::var("XDG_CONFIG_HOME") {
        let path = PathBuf::from(&xdg_config).join("twmxrc");
        if path.exists() {
            return Some(path);
        }

        let path = PathBuf::from(&xdg_config).join("twmx/twmxrc");
        if path.exists() {
            return Some(path);
        }
    }

    // Check ~/.config/twmxrc
    let path = PathBuf::from(&home).join(".config/twmxrc");
    if path.exists() {
        return Some(path);
    }

    // Check /usr/local/share/twmxrc
    let path = PathBuf::from("/usr/local/share/twmxrc");
    if path.exists() {
        return Some(path);
    }

    None
}

pub fn parse_config(cfg: &mut Config) -> Result<(), String> {
    let config_path = find_config_file()
        .ok_or_else(|| "twmxrc: no configuration file found".to_string())?;

    println!("twmxrc: using configuration file {:?}", config_path);

    let file = File::open(&config_path)
        .map_err(|e| format!("twmxrc: cannot open {:?}: {}", config_path, e))?;

    let reader = BufReader::new(file);

    for (lineno, line_result) in reader.lines().enumerate() {
        let line = line_result.map_err(|e| format!("Error reading line: {}", e))?;
        let line = strip(&line);

        // Skip empty lines and comments
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // Split on first colon
        let parts: Vec<&str> = line.splitn(2, ':').collect();
        if parts.len() != 2 {
            eprintln!("twmxrc:{}: missing ':'", lineno + 1);
            continue;
        }

        let key = strip(parts[0]);
        let value = strip(parts[1]);

        match key {
            "mod_key" => {
                let m = parse_mods(value, cfg);
                if m & (x11::xlib::Mod1Mask | x11::xlib::Mod4Mask | x11::xlib::ShiftMask | x11::xlib::ControlMask) != 0 {
                    cfg.modkey = m;
                } else {
                    eprintln!("twmxrc:{}: unknown mod_key '{}'", lineno + 1, value);
                }
            }
            "gaps" => {
                cfg.gaps = value.parse().unwrap_or(10);
            }
            "border_width" => {
                cfg.border_width = value.parse().unwrap_or(1);
            }
            "focused_border_colour" => {
                cfg.border_foc_col = parse_col(value);
            }
            "unfocused_border_colour" => {
                cfg.border_ufoc_col = parse_col(value);
            }
            "swap_border_colour" => {
                cfg.border_swap_col = parse_col(value);
            }
            "new_win_focus" => {
                cfg.new_win_focus = value == "true";
            }
            "warp_cursor" => {
                cfg.warp_cursor = value == "true";
            }
            "master_width" => {
                let width = value.parse::<i32>().unwrap_or(60) as f32 / 100.0;
                for i in 0..MAX_MONITORS {
                    cfg.master_width[i] = width;
                }
            }
            "motion_throttle" => {
                cfg.motion_throttle = value.parse().unwrap_or(60);
            }
            "resize_master_amount" => {
                cfg.resize_master_amt = value.parse().unwrap_or(1);
            }
            "resize_stack_amount" => {
                cfg.resize_stack_amt = value.parse().unwrap_or(20);
            }
            "move_window_amount" => {
                cfg.move_window_amt = value.parse().unwrap_or(10);
            }
            "resize_window_amount" => {
                cfg.resize_window_amt = value.parse().unwrap_or(10);
            }
            "snap_distance" => {
                cfg.snap_distance = value.parse().unwrap_or(5);
            }
            "new_win_master" => {
                cfg.new_win_master = value == "true";
            }
            "should_float" => {
                let items: Vec<String> = value.split(',')
                    .map(|s| strip_quotes(strip(s)))
                    .filter(|s| !s.is_empty())
                    .collect();
                for item in items {
                    cfg.should_float.push(vec![item]);
                }
            }
            "start_fullscreen" => {
                let items: Vec<String> = value.split(',')
                    .map(|s| strip_quotes(strip(s)))
                    .filter(|s| !s.is_empty())
                    .collect();
                for item in items {
                    cfg.start_fullscreen.push(vec![item]);
                }
            }
            "can_swallow" => {
                let items: Vec<String> = value.split(',')
                    .map(|s| strip_quotes(strip(s)))
                    .filter(|s| !s.is_empty())
                    .collect();
                for item in items {
                    cfg.can_swallow.push(vec![item]);
                }
            }
            "can_be_swallowed" => {
                let items: Vec<String> = value.split(',')
                    .map(|s| strip_quotes(strip(s)))
                    .filter(|s| !s.is_empty())
                    .collect();
                for item in items {
                    cfg.can_be_swallowed.push(vec![item]);
                }
            }
            "exec" => {
                cfg.to_run.push(strip_quotes(value));
            }
            "bind" | "call" => {
                let parts: Vec<&str> = value.splitn(2, ':').collect();
                if parts.len() != 2 {
                    eprintln!("twmxrc:{}: '{}' missing action", lineno + 1, key);
                    continue;
                }

                let combo = strip(parts[0]);
                let action = strip(parts[1]);

                let (mods, keysym) = parse_combo(combo, cfg);
                if keysym == 0 {
                    eprintln!("twmxrc:{}: bad key in '{}'", lineno + 1, combo);
                    continue;
                }

                let mut binding = Binding::new();
                binding.mods = mods;
                binding.keysym = keysym;

                if action.starts_with('"') && key == "bind" {
                    binding.action_type = TYPE_CMD;
                    let cmd = strip_quotes(action);
                    binding.action = Action::Cmd(build_argv(&cmd));
                } else {
                    binding.action_type = TYPE_FUNC;
                    if let Some(func) = CommandTable::get_function(action) {
                        binding.action = Action::Func(func);
                    } else {
                        eprintln!("twmxrc:{}: unknown function '{}'", lineno + 1, action);
                        continue;
                    }
                }

                cfg.binds.push(binding);
                cfg.n_binds += 1;
            }
            "workspace" => {
                let parts: Vec<&str> = value.splitn(2, ':').collect();
                if parts.len() != 2 {
                    eprintln!("twmxrc:{}: workspace missing action", lineno + 1);
                    continue;
                }

                let combo = strip(parts[0]);
                let action = strip(parts[1]);

                let (mods, keysym) = parse_combo(combo, cfg);
                if keysym == 0 {
                    eprintln!("twmxrc:{}: bad key in '{}'", lineno + 1, combo);
                    continue;
                }

                let mut binding = Binding::new();
                binding.mods = mods;
                binding.keysym = keysym;

                if action.starts_with("move ") {
                    if let Ok(n) = action[5..].trim().parse::<i32>() {
                        if n >= 1 && n <= NUM_WORKSPACES as i32 {
                            binding.action_type = TYPE_WS_CHANGE;
                            binding.action = Action::Workspace(n - 1);
                            cfg.binds.push(binding);
                            cfg.n_binds += 1;
                        }
                    }
                } else if action.starts_with("swap ") {
                    if let Ok(n) = action[5..].trim().parse::<i32>() {
                        if n >= 1 && n <= NUM_WORKSPACES as i32 {
                            binding.action_type = TYPE_WS_MOVE;
                            binding.action = Action::Workspace(n - 1);
                            cfg.binds.push(binding);
                            cfg.n_binds += 1;
                        }
                    }
                } else {
                    eprintln!("twmxrc:{}: invalid workspace action '{}'", lineno + 1, action);
                }
            }
            "scratchpad" => {
                let parts: Vec<&str> = value.splitn(2, ':').collect();
                if parts.len() != 2 {
                    eprintln!("twmxrc:{}: scratchpad missing action", lineno + 1);
                    continue;
                }

                let combo = strip(parts[0]);
                let action = strip(parts[1]);

                let (mods, keysym) = parse_combo(combo, cfg);
                if keysym == 0 {
                    eprintln!("twmxrc:{}: bad key in '{}'", lineno + 1, combo);
                    continue;
                }

                let mut binding = Binding::new();
                binding.mods = mods;
                binding.keysym = keysym;

                if action.starts_with("create ") {
                    if let Ok(n) = action[7..].trim().parse::<i32>() {
                        if n >= 1 && n <= MAX_SCRATCHPADS as i32 {
                            binding.action_type = TYPE_SP_CREATE;
                            binding.action = Action::Scratchpad(n - 1);
                            cfg.binds.push(binding);
                            cfg.n_binds += 1;
                        }
                    }
                } else if action.starts_with("toggle ") {
                    if let Ok(n) = action[7..].trim().parse::<i32>() {
                        if n >= 1 && n <= MAX_SCRATCHPADS as i32 {
                            binding.action_type = TYPE_SP_TOGGLE;
                            binding.action = Action::Scratchpad(n - 1);
                            cfg.binds.push(binding);
                            cfg.n_binds += 1;
                        }
                    }
                } else if action.starts_with("remove ") {
                    if let Ok(n) = action[7..].trim().parse::<i32>() {
                        if n >= 1 && n <= MAX_SCRATCHPADS as i32 {
                            binding.action_type = TYPE_SP_REMOVE;
                            binding.action = Action::Scratchpad(n - 1);
                            cfg.binds.push(binding);
                            cfg.n_binds += 1;
                        }
                    }
                } else {
                    eprintln!("twmxrc:{}: invalid scratchpad action '{}'", lineno + 1, action);
                }
            }
            "open_in_workspace" => {
                let parts: Vec<&str> = value.splitn(2, ':').collect();
                if parts.len() != 2 {
                    eprintln!("twmxrc:{}: open_in_workspace missing workspace number", lineno + 1);
                    continue;
                }

                let class_name = strip_quotes(strip(parts[0]));
                let ws_str = strip(parts[1]);

                if let Ok(ws) = ws_str.parse::<i32>() {
                    if ws >= 1 && ws <= NUM_WORKSPACES as i32 {
                        cfg.open_in_workspace.push(vec![class_name, (ws - 1).to_string()]);
                    } else {
                        eprintln!("twmxrc:{}: invalid workspace number {}", lineno + 1, ws);
                    }
                }
            }
            _ => {
                eprintln!("twmxrc:{}: unknown option '{}'", lineno + 1, key);
            }
        }
    }

    // Remove duplicate bindings (keep last)
    remap_and_dedupe_binds(cfg);

    Ok(())
}

fn remap_and_dedupe_binds(cfg: &mut Config) {
    let mut seen = std::collections::HashSet::new();
    cfg.binds.retain(|b| {
        let key = (b.mods, b.keysym);
        if seen.contains(&key) {
            false
        } else {
            seen.insert(key);
            true
        }
    });
}
