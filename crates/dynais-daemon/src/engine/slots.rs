use super::*;

impl DynaisEngine {
    pub fn handle_slot(self: &Arc<Self>, method: &str, args: &[Value]) {
        let Some(command) = Slot::decode(method, args) else {
            return;
        };
        let gnome = matches!(command, Slot::SetGnomeFullscreenInfo { .. });
        match command {
            Slot::ToolAction{op,value}=>self.tool_action(&op,&value),
            Slot::CaptureAction { action, token } => self.capture_action(&action, &token),
            Slot::TimerAudio { file } => self.timer_audio(file),
            Slot::TimerAction { action, value } => self.timer_action(&action, value),
            Slot::ReleaseCenterCaches {} => {
                {
                    let mut st = self.state.state_guard();
                    if st.mode == "control_center" {
                        return;
                    }
                    st.outside_probe = None;
                    st.wifi_networks = Vec::new();
                    st.audio_outputs = Vec::new();
                    st.audio_inputs = Vec::new();
                    if st.display_confirm_sec == 0 {
                        st.display_outputs = Vec::new();
                    }
                }
                self.emit_groups(SIG_WIFI_LIST | SIG_AUDIO_DEVICES | SIG_DISPLAY_LIST, 0);
                #[cfg(all(target_os = "linux", target_env = "gnu"))]
                unsafe {
                    libc::malloc_trim(0);
                }
            }
            Slot::SetFullscreen { active } => self.set_fullscreen_info(active, ""),
            Slot::SetFullscreenInfo { active, class } => {
                // A running Shell may still have the previous bridge module loaded.
                // It reports fullscreen transitions but supplies no pointer coordinates.
                if self.current_desktop.contains("gnome") {
                    self.state.state_guard().legacy_gnome_fullscreen = true;
                }
                self.set_fullscreen_info(active, &class);
            }
            Slot::SetKWinFullscreenInfo {
                active,
                class,
                window,
                pid,
                zone,
            }
            | Slot::SetGnomeFullscreenInfo {
                active,
                class,
                window,
                pid,
                zone,
            } => {
                if gnome {
                    let mut st = self.state.state_guard();
                    st.legacy_gnome_fullscreen = false;
                    if !st.gnome_cursor_active {
                        st.fullscreen_bridge_epoch = st.fullscreen_bridge_epoch.wrapping_add(1);
                        st.gnome_cursor_active = true;
                        st.update_fullscreen_cursor_timer();
                    }
                }
                self.update_fullscreen_window(active, &class, &window, pid, Some(zone));
            }
            Slot::SetGnomeBridgeDisabled {} => {
                {
                    let mut st = self.state.state_guard();
                    st.gnome_cursor_active = false;
                    st.legacy_gnome_fullscreen = false;
                    st.fullscreen_bridge_epoch = st.fullscreen_bridge_epoch.wrapping_add(1);
                }
                self.set_fullscreen_info(false, "");
                if env::var_os("DISPLAY").is_some() {
                    let engine = self.clone();
                    thread::spawn(move || engine.query_fallback_fullscreen());
                }
            }
            Slot::SetCursorPeek { peek } => self.set_cursor_peek(peek),
            Slot::SetGamescopePointerCaptured { captured } => {
                let mut st = self.state.state_guard();
                st.gamescope_pointer_captured = captured && st.gamescope_input_target.is_some();
            }
            Slot::SetDesktopFocused { focused } => self.set_desktop_focused(focused),
            Slot::OnDesktopSearchTyped { term } => self.on_desktop_search_typed(&term),
            Slot::OnGlobalHotkey { action } => self.on_global_hotkey(&action),
            Slot::OnKdeBrightnessChanged { raw } => self.show_bri_osd(raw, true),
            Slot::OnGnomeBrightnessChanged { percent } => self.show_bri_osd(percent, false),
            Slot::SetSearchQuery { query } => self.update_search_query(Some(&query)),
            Slot::ClearSearch {} => self.clear_search(),
            Slot::ExecuteSearchResult { command } => self.execute_search_result(&command),
            Slot::SwapActiveTask {} => {
                let first_key = {
                    let st = self.state.state_guard();
                    st.secondary_tasks
                        .first()
                        .and_then(|v| v.get("key"))
                        .and_then(|v| v.as_str())
                        .map(String::from)
                };
                if let Some(k) = first_key {
                    self.select_task(&k);
                }
            }
            Slot::CycleTask { delta } => self.cycle_task(delta),
            Slot::SelectTask { key } => self.select_task(&key),
            Slot::ProgressAction { key, ticket, action } => {
                let st = self.state.state_guard();
                if st.mode == "media_expanded" && st.primary_task_key == key
                    && st.front_progress().is_some_and(|t| t.ticket == Some(ticket)) {
                    crate::progress::control(key, ticket, action);
                }
            }
            Slot::CopyShelfFile { source, target, source_id, target_id } => {
                crate::progress::copy_from_shelf(source, target, source_id, target_id);
            }
            Slot::SetHovered { hovered } => self.set_hovered(hovered),
            Slot::OpenMediaExpanded {} => {
                let changed = {
                    let mut st = self.state.state_guard();
                    if st.has_media || st.has_activity() {
                        stop_qt_timer(TIMER_COLLAPSE);
                        st.collapse_timer_running = false;
                        st.mode = "media_expanded".to_string();
                        st.update_secondary_bubble_info();
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit_groups(SIG_MEDIA | SIG_STATE, 0);
                }
            }
            Slot::OnPillClicked {} => {
                stop_qt_timer(TIMER_COLLAPSE);
                stop_qt_timer(TIMER_CC_LEAVE);
                let is_cc = {
                    let mut st = self.state.state_guard();
                    st.collapse_timer_running = false;
                    st.mode == "control_center"
                };
                if is_cc {
                    self.on_collapse_timeout();
                } else {
                    let need_x11_poll = {
                        let mut st = self.state.state_guard();
                        st.cc_sub_menu.clear();
                        st.wifi_password_ssid.clear();
                        st.mode = "control_center".to_string();
                        st.update_secondary_bubble_info();
                        st.cc_opened_ts = Instant::now();
                        st.prev_outside_btn_mask = 0x700;
                        st.cfg.cc_close_on_outside_click
                            && !st.kwin_cursor_active
                            && !st.use_layer_shell
                    };
                    if need_x11_poll {
                        arm_qt_timer(TIMER_X11_OUTSIDE, 60, false);
                    }
                    self.emit_groups(SIG_STATE | SIG_MEDIA, 0);
                    self.refresh_system_controls();
                }
            }
            Slot::CloseControlCenter {} => {
                stop_qt_timer(TIMER_CC_LEAVE);
                self.on_collapse_timeout();
            }
            Slot::DismissNotification {} => {
                stop_qt_timer(TIMER_COLLAPSE);
                let is_notif = {
                    let mut st = self.state.state_guard();
                    st.collapse_timer_running = false;
                    st.mode == "notification"
                };
                if is_notif {
                    self.on_collapse_timeout();
                }
            }
            Slot::SetAppNotifRule {
                app_key,
                label,
                icon,
                mode,
            } => self.set_app_notif_rule(&app_key, &label, &icon, &mode),
            Slot::InvokeCurrentNotificationAction { key } => self.invoke_current_notif_action(&key),
            Slot::ActivateCurrentNotification {} => self.activate_current_notif(),
            Slot::SubmitSudoPassword { password } => self.submit_sudo_password(password),
            Slot::CancelSudoPrompt {} => self.cancel_sudo_prompt(),
            Slot::ReplyHistory{history_id,text}=>self.reply_history(i64::from(history_id),text),
            Slot::InvokeHistoryNotificationAction { history_id, key } => {
                self.invoke_history_notif_action(history_id as i64, &key)
            }
            Slot::ActivateHistoryNotification { history_id } => {
                self.activate_history_notif(history_id as i64)
            }
            Slot::RemoveNotification { notification_id } => {
                let nid = notification_id as i64;
                {
                    let mut st = self.state.state_guard();
                    st.replies.retain(|r|r.history!=Some(nid));
                    st.notif_history
                        .retain(|n| n.get("id").and_then(|x| x.as_i64()) != Some(nid));
                    persist(&st.notif_history, |snapshot| save_notif_history(snapshot));
                }
                self.emit_groups(SIG_NOTIF_HISTORY, 0);
            }
            Slot::ClearNotifications {} => {
                {
                    let mut st = self.state.state_guard();
                    st.replies.clear();
                    st.notif_history.clear();
                    persist(&st.notif_history, |snapshot| save_notif_history(snapshot));
                }
                self.emit_groups(SIG_NOTIF_HISTORY, 0);
            }
            Slot::CalChangeMonth { delta } => {
                {
                    let mut st = self.state.state_guard();
                    if delta == 0 {
                        let (y, m, _, _, _, _, _) = local_now_parts();
                        st.cal_year = y;
                        st.cal_month = m;
                        st.cal_selected_date = today_ymd_string();
                    } else {
                        let month = i64::from(st.cal_year) * 12 + i64::from(st.cal_month) - 1
                            + i64::from(delta);
                        if !(12..120000).contains(&month) {
                            return;
                        }
                        st.cal_year = (month / 12) as i32;
                        st.cal_month = (month % 12 + 1) as u32;
                    }
                }
                self.emit_groups(SIG_CALENDAR, 0);
            }
            Slot::CalSelectDate { date } => {
                if let Some((y, m, day)) = dynais_core::calendar::parse_date(&date) {
                    let mut st = self.state.state_guard();
                    st.cal_year = y;
                    st.cal_month = m;
                    st.cal_selected_date = format!("{y:04}-{m:02}-{day:02}");
                    st.cal_query.clear();
                    drop(st);
                    self.emit_groups(SIG_CALENDAR, 0);
                }
            }
            Slot::CalAddEvent {time,title,remind_min} => self.add_calendar_event(time,title,remind_min,"once"),
            Slot::CalPlan {time,title,remind_min,repeat} => self.add_calendar_event(time,title,remind_min,&repeat),
            Slot::CalTransfer {path,write} => self.calendar_file(path,write),
            Slot::CalFinish {accept} => self.finish_import(accept),
            Slot::CalSearch { query } => {
                self.state.state_guard().cal_query=query.chars().take(128).collect();
                self.emit_groups(SIG_CALENDAR,0);
            }
            Slot::CalToggleEventDone { event_id } | Slot::CalExclude {event_id} | Slot::CalRemoveEvent {event_id} => {
                let mut st = self.state.state_guard();
                let date=st.cal_selected_date.clone();
                let Some(idx)=st.cal_events.iter().position(|e| e.id == i64::from(event_id) && e.occurs(&date)) else {return};
                match command {
                    Slot::CalToggleEventDone {..} => st.cal_events[idx].toggle(&date),
                    Slot::CalExclude {..} => st.cal_events[idx].exclude(&date),
                    _ => {st.cal_events.remove(idx);}
                }
                st.save_calendar();
                drop(st);
                self.emit_groups(SIG_CALENDAR, 0);
            }
            Slot::SetCalInputActive { active } => {
                self.state.state_guard().cal_input_active = active;
            }
            Slot::SetCcEditActive { active } => {
                let act = active;
                if act {
                    stop_qt_timer(TIMER_CC_LEAVE);
                }
                self.state.state_guard().cc_edit_active = act;
            }
            Slot::BeginCcEdit {} => {
                stop_qt_timer(TIMER_CC_LEAVE);
                let mut st = self.state.state_guard();
                if st.cc_edit_snapshot.is_none() {
                    st.cc_edit_snapshot = Some(EditSnapshot {
                        layout: st.active_layout().clone(),
                    });
                }
                st.cc_edit_active = true;
            }
            Slot::SaveCcEdit {} => {
                {
                    let mut st = self.state.state_guard();
                    let profile = st.active_layout().clone();
                    let cfg = st.cfg.clone();
                    WRITES.run(move || {
                        if let Err(e) = update_cc_profile(&cfg, |out| *out = profile) {
                            eprintln!("DynaIS layout save failed: {e}");
                        }
                    });
                    st.cc_edit_snapshot = None;
                    st.cc_edit_active = false;
                }
                self.emit_groups(SIG_CC_LAYOUT | SIG_SHORTCUTS | SIG_CONFIG | SIG_STATE, 0);
            }
            Slot::CancelCcEdit {} => {
                let restored = {
                    let mut st = self.state.state_guard();
                    st.cc_edit_active = false;
                    if let Some(snap) = st.cc_edit_snapshot.take() {
                        *st.active_layout_mut() = snap.layout;
                        true
                    } else {
                        false
                    }
                };
                if restored {
                    self.emit_groups(SIG_CC_LAYOUT | SIG_SHORTCUTS | SIG_CONFIG | SIG_STATE, 0);
                }
            }
            Slot::MoveCcTab { index, delta } => {
                let (idx, delta) = (index, delta);
                let changed = {
                    let mut st = self.state.state_guard();
                    let new_idx = idx + delta;
                    let len = st.active_layout().tab_order.len() as i32;
                    if idx >= 0 && idx < len && new_idx >= 0 && new_idx < len {
                        st.active_layout_mut().tab_order.swap(idx as usize, new_idx as usize);
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    self.emit_groups(SIG_CC_LAYOUT | SIG_STATE, 0);
                }
            }
            Slot::SetCcTileStyle { page, style } => {
                if matches!(style.as_str(), "compact" | "normal" | "large") {
                    {
                        let mut st = self.state.state_guard();
                        let island = st.cfg.island_style.clone();
                        st.cc_layout.set_tile_size(&island, &page, style);
                    }
                    self.emit_groups(SIG_CC_LAYOUT | SIG_STATE, 0);
                }
            }
            Slot::SetCcShortcutSize { size } => {
                if matches!(size.as_str(), "compact" | "normal" | "large") {
                    self.state.state_guard().active_layout_mut().shortcut_size = size;
                    self.emit_groups(SIG_CC_LAYOUT | SIG_STATE, 0);
                }
            }
            Slot::ToggleShortcutLabels {} => {
                {
                    let mut st = self.state.state_guard();
                    let layout = st.active_layout_mut();
                    layout.show_shortcut_labels = !layout.show_shortcut_labels;
                }
                self.emit_groups(SIG_CONFIG | SIG_STATE, 0);
            }
            Slot::ToggleCcTileLabels {} => {
                {
                    let mut st = self.state.state_guard();
                    let layout = st.active_layout_mut();
                    layout.show_tile_labels = !layout.show_tile_labels;
                }
                self.emit_groups(SIG_CONFIG | SIG_STATE, 0);
            }
            Slot::OnOutsideWindowClicked {} => {
                self.on_outside_window_clicked();
            }
            Slot::ToggleCcTileVisibility { id } => {
                {
                    let mut st = self.state.state_guard();
                    let layout = st.active_layout_mut();
                    if !layout.controls_tiles.contains(&id) && !layout.apps_tiles.contains(&id) {
                        return;
                    }
                    if let Some(idx) = layout.hidden_tiles.iter().position(|s| s == &id) {
                        layout.hidden_tiles.remove(idx);
                    } else {
                        layout.hidden_tiles.push(id);
                    }
                }
                self.emit_groups(SIG_CC_LAYOUT, 0);
            }
            Slot::MoveCcTile { page, index, delta } => {
                let (page, idx, delta) = (page, index, delta);
                let changed = {
                    let mut st = self.state.state_guard();
                    let hardware = st.controls_hardware();
                    let arr = if page == "controls" {
                        &mut st.active_layout_mut().controls_tiles
                    } else {
                        &mut st.active_layout_mut().apps_tiles
                    };
                    move_control(arr, idx, delta, hardware)
                };
                if changed {
                    self.emit_groups(SIG_CC_LAYOUT, 0);
                }
            }
            Slot::MoveCcSection { page, index, delta } => {
                let (page, idx, delta) = (page, index, delta);
                let changed = {
                    let mut st = self.state.state_guard();
                    let hardware = st.controls_hardware();
                    let arr = if page == "controls" {
                        &mut st.active_layout_mut().controls_sections
                    } else {
                        &mut st.active_layout_mut().apps_sections
                    };
                    move_control(arr, idx, delta, hardware)
                };
                if changed {
                    self.emit_groups(SIG_CC_LAYOUT, 0);
                }
            }
            Slot::ToggleCcSection { page, section } => {
                let (page, sec_id) = (page, section);
                {
                    let mut st = self.state.state_guard();
                    let arr = if page == "controls" {
                        &mut st.active_layout_mut().controls_hidden
                    } else {
                        &mut st.active_layout_mut().apps_hidden
                    };
                    if let Some(pos) = arr.iter().position(|x| x == &sec_id) {
                        arr.remove(pos);
                    } else {
                        arr.push(sec_id);
                    }
                }
                self.emit_groups(SIG_CC_LAYOUT | SIG_STATE, 0);
            }
            Slot::ToggleShortcutVisibility { index } => {
                {
                    let mut st = self.state.state_guard();
                    let indices = st.active_layout().shortcut_indices(st.shortcuts_raw.len());
                    let Some(&id) = indices.get(index as usize) else { return; };
                    let list = &mut st.active_layout_mut().shortcut_toggles;
                    if let Some(i) = list.iter().position(|&n| n == id) {
                        list.remove(i);
                    } else {
                        list.push(id);
                    }
                }
                self.emit_groups(SIG_SHORTCUTS, 0);
            }
            Slot::MoveAppShortcut { index, delta } => {
                {
                    let mut st = self.state.state_guard();
                    let mut order = st.active_layout().shortcut_indices(st.shortcuts_raw.len());
                    let dest = index.saturating_add(delta) as usize;
                    if index as usize >= order.len() || dest >= order.len() { return; }
                    order.swap(index as usize, dest);
                    st.active_layout_mut().shortcut_order = order;
                }
                self.emit_groups(SIG_SHORTCUTS, 0);
            }
            Slot::ResetCcLayout {} => {
                {
                    let mut st = self.state.state_guard();
                    let island = st.cfg.island_style.clone();
                    st.cc_layout.reset_for_style(&island);
                }
                self.emit_groups(SIG_CC_LAYOUT | SIG_STATE | SIG_CONFIG | SIG_SHORTCUTS, 0);
            }
            Slot::OpenSubMenu { menu } => {
                if !dynais_core::hardware::hardware().supports(&menu) { return; }
                if !matches!(
                    menu.as_str(),
                    "wifi" | "bluetooth" | "dnd" | "audio" | "display" | "airplane"
                        | "powerprofile" | "hotspot" | "caffeine" | "timer"
                        | "clipboard" | "vpn" | "kdeconnect" | "widgets"
                        | "tools" | "mixer" | "note" | "shot" | "picker" | "qr" | "focus" | "sleep" | "battery" | "weather" | "sounds"
                ) {
                    return;
                }
                stop_qt_timer(TIMER_CC_LEAVE);
                {
                    let mut st = self.state.state_guard();
                    st.cc_sub_menu = menu.clone();
                    st.wifi_error = "";
                    st.wifi_password_ssid.clear();
                    st.hotspot_error = "";
                    st.hotspot_input_active = false;
                    st.tools.clear_errors();
                }
                self.emit_groups(SIG_STATE | SIG_WIFI_LIST | SIG_SYSTEM | SIG_TOOLS, 0);
                if menu == "mixer" { self.mixer_event(); }
                if menu == "wifi" {
                    self.scan_wifi(true);
                } else if menu == "bluetooth" {
                    self.scan_bluetooth(true);
                } else if menu == "audio" {
                    self.refresh_audio_devices();
                } else if menu == "display" {
                    self.refresh_displays();
                } else if menu == "hotspot" {
                    self.refresh_hotspot_config();
                } else if menu == "powerprofile" || menu == "airplane" {
                    self.refresh_system_controls();
                }
            }
            Slot::CloseSubMenu {} => {
                {
                    let mut st = self.state.state_guard();
                    st.cc_sub_menu.clear();
                    st.wifi_password_ssid.clear();
                    st.hotspot_input_active = false;
                    st.hotspot_error = "";
                }
                self.emit_groups(SIG_STATE | SIG_WIFI_LIST | SIG_SYSTEM, 0);
            }
            Slot::ToggleBtHideUnnamed {} => {
                {
                    let mut st = self.state.state_guard();
                    st.cfg.bt_hide_unnamed = !st.cfg.bt_hide_unnamed;
                    persist(&st.cfg, |cfg| {
                        let _ = save_config(cfg);
                    });
                }
                self.emit_groups(SIG_CONFIG | SIG_BT_LIST | SIG_STATE, 0);
            }
            Slot::SetWifiPasswordSsid { ssid } => {
                {
                    let mut st = self.state.state_guard();
                    st.wifi_password_ssid = ssid;
                    st.wifi_error = "";
                }
                self.emit_groups(SIG_WIFI_LIST | SIG_STATE, 0);
            }
            Slot::ScanWifi { force } => self.scan_wifi(force),
            Slot::ClickWifiNetwork {
                ssid,
                connected,
                needs_password,
            } => self.click_wifi_network(&ssid, connected, needs_password),
            Slot::ConnectWifi { ssid, form } => self.connect_wifi(&ssid, Some(Value::Object(form))),
            Slot::ScanBluetooth { force } => self.scan_bluetooth(force),
            Slot::ToggleBtDevice { mac, connected } => self.toggle_bt_device(&mac, connected),
            Slot::RefreshAudioDevices {} => self.refresh_audio_devices(),
            Slot::SetDefaultAudioOutput { name } => self.set_default_audio_output(&name),
            Slot::SetDefaultAudioInput { name } => self.set_default_audio_input(&name),
            Slot::SetMicVolume { percent } => self.set_mic_volume(percent),
            Slot::ToggleMicMute {} => self.toggle_mic_mute(),
            Slot::RefreshDisplays {} => self.refresh_displays(),
            Slot::ApplyDisplayConfig {
                backend,
                output,
                resolution,
                hz,
                mode_id,
                rotation,
            } => {
                self.apply_display_config(&backend, &output, &resolution, hz, &mode_id, &rotation);
            }
            Slot::SetDisplayOption { output, option } => {
                if option=="profile-save" || option=="profile-remove"{
                    self.monitor_profile(output,option=="profile-remove");
                    return;
                }
                let (name, option) = (output, option);
                self.preview_display_change(move || {
                    let outputs = crate::display::collect_displays_json();
                    if option=="profile-load"{return crate::display::profiles::restore(&outputs,&name);}
                    crate::display::output_change(&outputs, &name, &option)
                });
            }
            Slot::ConfirmDisplayChange {} => self.confirm_display_change(),
            Slot::RevertDisplayChange {} => self.revert_display_change(),
            Slot::ToggleCaffeine {} => self.toggle_caffeine(),
            Slot::SetCaffeineTimer { minutes } => self.set_caffeine_timer(minutes),
            Slot::CyclePowerProfile {} => self.cycle_power_profile(),
            Slot::SetPowerProfile { profile } => self.set_power_profile(&profile),
            Slot::SetDndTimer { minutes } => self.set_dnd_timer(minutes),
            Slot::SetDndGlowEffect { effect } => self.set_dnd_glow_effect(&effect),
            Slot::PreviewDndGlow {} => self.preview_dnd_glow(),
            Slot::StartHotspotWithConfig { ssid, password } => {
                self.start_hotspot_with_config(&ssid, &password)
            }
            Slot::StopHotspot {} => self.stop_hotspot(),
            Slot::SetHotspotInputActive { active } => {
                self.state.state_guard().hotspot_input_active = active;
            }
            Slot::OpenGuiSettings {} => {
                let settings_bin = bin_dir().join("dynais-settings");
                spawn_isolated_argv(&[settings_bin.to_string_lossy().into_owned()]);
                stop_qt_timer(TIMER_CC_LEAVE);
                self.on_collapse_timeout();
            }
            Slot::LaunchShortcut { command } => {
                let cmd = command;
                if !cmd.is_empty() {
                    launch_command_detached(&cmd);
                    stop_qt_timer(TIMER_CC_LEAVE);
                    self.on_collapse_timeout();
                }
            }
            Slot::PowerAction { action } => self.power_action(&action),
            Slot::ScrollVolume { delta } => {
                let step = if delta > 0 { 5 } else { -5 };
                let (new_vol, muted, in_cc) = {
                    let st = self.state.state_guard();
                    (
                        (st.vol_pct + step).clamp(0, 100),
                        st.vol_muted,
                        st.mode == "control_center",
                    )
                };
                self.set_system_volume(new_vol);
                if !in_cc {
                    self.show_vol_osd(new_vol, muted, true);
                }
            }
            Slot::SetSystemVolume { percent } => self.set_system_volume(percent),
            Slot::ToggleMute {} => self.toggle_mute(),
            Slot::SetSystemBrightness { percent } => self.set_system_brightness(percent),
            Slot::SetOsdSliderValue { percent } => self.set_osd_slider_value(percent),
            Slot::SetWiredConnected { connected } => {
                let interface = {
                    let mut st = self.state.state_guard();
                    if st.mode != "control_center" || st.cc_sub_menu != "wifi" || st.wired_busy
                        || st.adapters.ethernet.is_empty() || st.adapters.wired == connected
                    {
                        return;
                    }
                    st.wired_busy = true;
                    st.wifi_error = "";
                    st.adapters.ethernet.clone()
                };
                self.emit_groups(SIG_SYSTEM | SIG_WIFI_LIST, 0);
                let eng = Arc::clone(self);
                thread::spawn(move || {
                    let result = crate::network::set_wired(&interface, connected);
                    let adapters = crate::network::Adapters::read();
                    {
                        let mut st = eng.state.state_guard();
                        st.adapters = adapters;
                        st.wired_busy = false;
                        st.wired_revision = st.wired_revision.wrapping_add(1);
                        if let Err(error) = result {
                            if st.cc_sub_menu == "wifi" {
                                st.wifi_error = error;
                            }
                        }
                    }
                    eng.emit_groups(SIG_SYSTEM | SIG_WIFI_LIST, 0);
                });
            }
            Slot::ToggleWifi {} => self.toggle_wifi(),
            Slot::ToggleBluetooth {} => self.toggle_bluetooth(),
            Slot::ToggleDarkTheme {} => self.toggle_dark_theme(),
            Slot::ToggleHotspot {} => self.toggle_hotspot(),
            Slot::ToggleNightLight {} => self.toggle_nightlight(),
            Slot::ToggleAirplaneMode {} => self.toggle_airplane(),
            Slot::ToggleDnd {} => self.toggle_dnd(),
            Slot::SetTaskManagerActive { active } => self.set_task_manager_active(active),
            Slot::TaskSearch{query}=>{
                let mut st=self.state.state_guard();
                if st.tm_active && query.len()<=512 {
                    st.task_query=query;
                    arm_qt_timer(TIMER_TM_DEBOUNCE,100,true);
                }
            }
            Slot::SetTaskSort { key } => {
                let k = key;
                if matches!(k.as_str(), "cpu" | "mem" | "disk" | "net") {
                    let changed = {
                        let mut st = self.state.state_guard();
                        if st.task_sort != k {
                            st.task_sort = k;
                            true
                        } else {
                            false
                        }
                    };
                    if changed {
                        self.emit_groups(SIG_TASK_LIST, 0);
                        self.poll_task_manager_async();
                    }
                }
            }
            Slot::RefreshTaskManager {} => self.poll_task_manager_async(),
            Slot::TaskAction { pids, action } => {
                let (pids_csv, act) = (pids, action);
                let sig = match act.as_str() {
                    "term" => Some(libc::SIGTERM),
                    "kill" => Some(libc::SIGKILL),
                    "pause" => Some(libc::SIGSTOP),
                    "resume" => Some(libc::SIGCONT),
                    _ => None,
                };
                if let Some(s) = sig {
                    for p in pids_csv.split(',') {
                        if let Ok(pid) = p.trim().parse::<i32>() {
                            if pid > 1 {
                                unsafe {
                                    libc::kill(pid, s);
                                }
                            }
                        }
                    }
                    arm_qt_timer(TIMER_TM_DEBOUNCE, 250, true);
                } else if act == "settings" {
                    let settings_bin = bin_dir().join("dynais-settings");
                    spawn_isolated_argv(&[settings_bin.to_string_lossy().into_owned()]);
                }
            }
            Slot::MediaPlayPause {} => self.send_mpris_method("PlayPause"),
            Slot::MediaNext {} => self.send_mpris_method("Next"),
            Slot::MediaPrev {} => self.send_mpris_method("Previous"),
            Slot::SeekMediaRatio { ratio } => self.seek_media_ratio(ratio),
        }
    }
}

// The editor indexes the projected layout. Keep unavailable entries in their
// original slots so switching machines never rewrites the saved profile.
fn move_control(items: &mut [String], index: i32, delta: i32, hw: dynais_core::hardware::Hardware) -> bool {
    let position = |i: i32| items.iter().enumerate().filter(|(_, key)| hw.supports(key))
        .nth(usize::try_from(i).ok()?).map(|(pos, _)| pos);
    let (Some(from), Some(to)) = (position(index), position(index.saturating_add(delta))) else {
        return false;
    };
    items.swap(from, to);
    true
}

#[test]
fn edit_skips_unsupported_controls_without_deleting_them() {
    let desktop = dynais_core::hardware::Hardware::default();
    let mut items = ["wifi","powerprofile","timer"].map(str::to_owned);
    assert!(move_control(&mut items, 1, -1, desktop));
    assert_eq!(items, ["timer","powerprofile","wifi"]);
    assert!(!move_control(&mut items, 1, 1, desktop));
    let mut sections = ["volume","brightness","media"].map(str::to_owned);
    assert!(move_control(&mut sections, 0, 1, desktop));
    assert_eq!(sections, ["media","brightness","volume"]);
}
