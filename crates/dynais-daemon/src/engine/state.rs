use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EditSnapshot {
    pub(super) layout: CcProfile,
}

pub struct DynaisState {
    pub cfg: DynaisConfig,
    pub tr: Arc<BTreeMap<String, String>>,
    pub clock_font_url: String,
    pub clock_font_family: String,
    pub shortcuts_raw: Vec<Shortcut>,
    pub shortcuts_val: Vec<Value>,
    pub(super) shortcuts_ready: bool,
    pub(super) search_generation: u64,
    pub search_query: String,
    pub external_search: bool,
    pub search_results: Vec<Value>,

    pub mode: String,
    pub cc_sub_menu: String,
    pub wifi_networks: Vec<Value>,
    pub bt_devices_raw: Vec<Value>,
    pub wired_busy: bool,
    pub wired_revision: u64,
    pub wifi_scanning: bool,
    pub wifi_connecting: bool,
    pub wifi_error: &'static str,
    pub bt_scanning: bool,
    pub wifi_password_ssid: String,

    pub fullscreen_active: bool,
    pub fullscreen_is_browser: bool,
    pub(super) fullscreen_window: String,
    pub(super) gamescope_pid: Option<u32>,
    pub(super) gamescope_cursor_grabbed: bool,
    pub(super) gamescope_input_target: Option<(u32, u32)>,
    pub(super) gamescope_pointer_captured: bool,
    pub(super) cursor_zone_since: Option<Instant>,
    pub(super) fullscreen_cursor_probe: Option<CursorProbe>,
    pub kwin_cursor_active: bool,
    pub(super) gnome_cursor_active: bool,
    pub(super) legacy_gnome_fullscreen: bool,
    pub(super) fullscreen_bridge_epoch: u64,
    pub cursor_peek: bool,
    pub desktop_focused: bool,
    pub search_forced: bool,
    pub requested_cc_tab: String,
    pub fs_cursor_x: f64,
    pub fs_cursor_y: f64,
    pub fs_cursor_visible: bool,

    pub all_players: Vec<MprisPlayer>,
    pub primary_player_idx: usize,
    pub(super) capture: capture::Fallback,
    pub(super) timing: timing::Timing,
    pub primary_task_key: String,
    pub(super) progress_tasks: Vec<crate::progress::Task>,
    pub selected_service: String,
    pub active_service: String,
    pub task_queue: Vec<String>,
    pub secondary_tasks: Vec<Value>,
    pub expanded_show_clock: bool,
    pub expanded_back_tasks: Vec<Value>,
    pub secondary_icon_url: String,
    pub secondary_is_clock: bool,

    pub has_media: bool,
    pub is_playing: bool,
    pub track_title: String,
    pub track_artist: String,
    pub track_art: String,
    pub raw_art_url: String,
    pub(super) media_art_generation: u64,
    pub player_icon_url: String,
    pub cover_color1: String,
    pub cover_color2: String,
    pub track_pos_sec: i32,
    pub track_len_sec: i32,
    pub track_id: String,
    pub ignoring_pos_poll: bool,

    pub slider_icon: String,
    pub slider_pct: i32,
    pub slider_text: String,
    pub osd_popup_active: bool,
    pub dnd_glow_color1: String,
    pub dnd_glow_color2: String,

    pub audio_outputs: Vec<Value>,
    pub audio_inputs: Vec<Value>,
    pub mic_pct: i32,
    pub mic_muted: bool,
    pub audio_scanning: bool,
    pub monitor_profiles:Vec<String>,
    pub display_outputs: Vec<Value>,
    pub display_scanning: bool,
    pub display_revert_snap: Option<DisplayChange>,
    pub display_change_failed: bool,
    pub display_confirm_sec: i32,
    pub use_layer_shell: bool,

    pub notif_title: String,
    pub notif_body: String,
    pub notif_icon_url: String,
    pub notif_dbus_id: u32,
    pub(super) notif_received: Instant,
    pub notif_actions: Vec<Value>,
    pub notif_desktop_entry: String,
    pub notif_app_name: String,
    pub notif_has_default: bool,
    pub notif_rules: BTreeMap<String, Value>,
    pub notif_history: Vec<Value>,
    pub(super) replies: Vec<ReplyRoute>,
    pub notif_seq: i64,

    pub sudo_prompt_title: String,
    pub sudo_prompt_subtitle: String,
    pub sudo_prompt_error: String,
    pub sudo_prompt_busy: bool,
    pub distro_update_running: bool,
    pub(super) distro_generation: u64,
    pub(super) pending_distro_plan: Option<crate::distro_update::DistroUpdatePlan>,

    pub cal_year: i32,
    pub cal_month: u32,
    pub cal_selected_date: String,
    pub cal_events: Vec<CalendarEvent>,
    pub cal_seq: i64,
    pub(super) cal_query: String,
    pub(super) cal_file: calendar::ics::Transfer,
    pub cal_input_active: bool,

    pub cc_edit_active: bool,
    pub cc_edit_snapshot: Option<EditSnapshot>,
    pub cc_layout: CcLayout,

    pub vol_pct: i32,
    pub vol_muted: bool,
    pub bri_pct: i32,
    pub bri_max: i32,
    pub(super) external_brightness: Option<ExternalBrightness>,
    pub adapters: crate::network::Adapters,
    pub bt_present: bool,
    pub wifi_on: bool,
    pub wifi_ssid: String,
    pub wifi_signal_pct: i32,
    pub bt_on: bool,
    pub bt_connected_count: i32,
    pub bt_connected_name: String,
    pub bt_battery_pct: i32,
    pub dark_theme: bool,
    pub hotspot_on: bool,
    pub hotspot_ssid: String,
    pub hotspot_error: &'static str,
    pub hotspot_busy: bool,
    pub hotspot_input_active: bool,
    pub nightlight_on: bool,
    pub(super) nightlight_generation: u64,
    pub airplane_on: bool,
    pub dnd_on: bool,
    pub dnd_until: Option<Instant>,
    pub dnd_remaining_min: i32,
    pub caffeine_on: bool,
    pub caffeine_until: Option<Instant>,
    pub caffeine_remaining_min: i32,
    pub power_profile: String,
    pub bat_pct: i32,
    pub bat_charging: bool,
    pub cpu_pct: i32,
    pub ram_pct: i32,
    pub prev_cpu: (u64, u64),
    pub cc_opened_ts: Instant,
    pub prev_outside_btn_mask: u32,
    pub(super) outside_probe: Option<CursorProbe>,

    pub task_list: Vec<Value>,
    pub(super) tools:tools::Tools,
    pub task_query:String,
    pub gpu_text:String,
    pub task_sort: String,
    pub tm_active: bool,
    pub tm_busy: bool,
    pub tm_pending: bool,
    pub(super) tm_session: u64,
    pub net_total_text: String,

    pub ignoring_vol_watch: bool,
    pub ignoring_bri_watch: bool,
    pub sys_refresh_busy: bool,
    pub poll_tick: u32,
    pub collapse_timer_running: bool,
}

impl DynaisEngine {
    pub fn new() -> Arc<Self> {
        let _ = fs::create_dir_all(config_dir());
        let cfg = load_config();
        let tr = translations::for_daemon(&cfg.language);
        let shortcuts_raw = load_shortcuts_raw();
        let cc_layout = load_cc_layout_for(&cfg);
        let (vol_pct, vol_muted) = get_system_volume();
        let (bri_pct, bri_max) = read_sysfs_backlight().unwrap_or((75, 10000));

        let notif_rules = load_notif_rules();
        let notif_history = load_notif_history();
        let notif_seq = notif_history
            .iter()
            .filter_map(|v| v.get("id").and_then(|x| x.as_i64()))
            .max()
            .unwrap_or(0);

        let (cal_year, cal_month, _, _, _, _, _) = local_now_parts();
        let cal_selected_date = today_ymd_string();
        let cal_events = load_cal_events();
        let cal_seq = cal_events.iter().map(|e| e.id).max().unwrap_or(0);

        let init_mode = if cfg.idle_mode == "pill" {
            "idle".to_string()
        } else {
            "hidden".to_string()
        };
        let accent = cfg.active_palette()[1].to_owned();

        let mut prev_cpu = (0u64, 0u64);
        let (bat_pct, bat_charging) =
            crate::proc_monitor::read_battery_power_state().unwrap_or((100, false));
        let (cpu_pct, ram_pct) = read_sys_metrics(&mut prev_cpu);

        let mut st = DynaisState {
            cfg,
            tr,
            clock_font_url: String::new(),
            clock_font_family: String::new(),
            shortcuts_raw,
            shortcuts_val: Vec::new(),
            shortcuts_ready: false,
            search_generation: 0,
            search_query: String::new(),
            external_search: false,
            search_results: Vec::new(),
            mode: init_mode,
            cc_sub_menu: String::new(),
            wifi_networks: Vec::new(),
            bt_devices_raw: Vec::new(),
            wired_busy: false,
            wired_revision: 0,
            wifi_scanning: false,
            wifi_connecting: false,
            wifi_error: "",
            bt_scanning: false,
            wifi_password_ssid: String::new(),
            fullscreen_active: false,
            fullscreen_is_browser: false,
            fullscreen_window: String::new(),
            gamescope_pid: None,
            gamescope_cursor_grabbed: false,
            gamescope_input_target: None,
            gamescope_pointer_captured: false,
            cursor_zone_since: None,
            fullscreen_cursor_probe: None,
            kwin_cursor_active: false,
            gnome_cursor_active: false,
            legacy_gnome_fullscreen: false,
            fullscreen_bridge_epoch: 0,
            cursor_peek: false,
            desktop_focused: false,
            search_forced: false,
            requested_cc_tab: String::new(),
            fs_cursor_x: 0.0,
            fs_cursor_y: 0.0,
            fs_cursor_visible: false,

            all_players: Vec::new(),
            primary_player_idx: 0,
            capture: capture::Fallback::default(),
            timing: timing::Timing::default(),
            primary_task_key: "clock".to_string(),
            progress_tasks: Vec::new(),
            selected_service: String::new(),
            active_service: String::new(),
            task_queue: vec!["clock".to_string()],
            secondary_tasks: Vec::new(),
            expanded_show_clock: false,
            expanded_back_tasks: Vec::new(),
            secondary_icon_url: String::new(),
            secondary_is_clock: false,
            has_media: false,
            is_playing: false,
            track_title: String::new(),
            track_artist: String::new(),
            track_art: String::new(),
            raw_art_url: String::new(),
            media_art_generation: 0,
            player_icon_url: String::new(),
            cover_color1: accent.clone(),
            cover_color2: "#cba6f7".to_string(),
            track_pos_sec: 0,
            track_len_sec: 0,
            track_id: String::new(),
            ignoring_pos_poll: false,
            slider_icon: "volume".to_string(),
            slider_pct: vol_pct,
            slider_text: format!("{}%", vol_pct),
            osd_popup_active: false,
            dnd_glow_color1: accent,
            dnd_glow_color2: "#cba6f7".to_string(),
            audio_outputs: Vec::new(),
            audio_inputs: Vec::new(),
            mic_pct: 75,
            mic_muted: false,
            audio_scanning: false,
            monitor_profiles:Vec::new(),
            display_outputs: Vec::new(),
            display_scanning: false,
            display_revert_snap: None,
            display_change_failed: false,
            display_confirm_sec: 0,
            use_layer_shell: true,
            notif_title: String::new(),
            notif_body: String::new(),
            notif_icon_url: String::new(),
            notif_dbus_id: 0,
            notif_received: Instant::now(),
            notif_actions: Vec::new(),
            notif_desktop_entry: String::new(),
            notif_app_name: String::new(),
            notif_has_default: false,
            notif_rules,
            notif_history,
            replies:Vec::new(),
            notif_seq,
            sudo_prompt_title: String::new(),
            sudo_prompt_subtitle: String::new(),
            sudo_prompt_error: String::new(),
            sudo_prompt_busy: false,
            distro_update_running: false,
            distro_generation: 0,
            pending_distro_plan: None,
            cal_year,
            cal_month,
            cal_selected_date,
            cal_events,
            cal_seq,
            cal_query: String::new(),
            cal_file: Default::default(),
            cal_input_active: false,
            cc_edit_active: false,
            cc_edit_snapshot: None,
            cc_layout,
            vol_pct,
            vol_muted,
            bri_pct,
            bri_max,
            external_brightness: None,
            adapters: Default::default(),
            bt_present: false,
            wifi_on: false,
            wifi_ssid: String::new(),
            wifi_signal_pct: 0,
            bt_on: false,
            bt_connected_count: 0,
            bt_connected_name: String::new(),
            bt_battery_pct: -1,
            dark_theme: true,
            hotspot_on: false,
            hotspot_ssid: "DynaIS-Hotspot".to_string(),
            hotspot_error: "",
            hotspot_busy: false,
            hotspot_input_active: false,
            nightlight_on: false,
            nightlight_generation: 0,
            airplane_on: false,
            dnd_on: false,
            dnd_until: None,
            dnd_remaining_min: 0,
            caffeine_on: false,
            caffeine_until: None,
            caffeine_remaining_min: 0,
            power_profile: "balanced".to_string(),
            bat_pct,
            bat_charging,
            cpu_pct,
            ram_pct,
            prev_cpu,
            cc_opened_ts: Instant::now(),
            prev_outside_btn_mask: 0,
            outside_probe: None,
            task_list: Vec::new(),
            tools:tools::Tools::load(),
            task_query:String::new(),gpu_text:String::new(),
            task_sort: "cpu".to_string(),
            tm_active: false,
            tm_busy: false,
            tm_pending: false,
            tm_session: 0,
            net_total_text: "—".to_string(),
            ignoring_vol_watch: false,
            ignoring_bri_watch: false,
            sys_refresh_busy: false,
            poll_tick: 0,
            collapse_timer_running: false,
        };
        DynaisState::normalize_shortcuts(&mut st.shortcuts_raw);
        st.rebuild_shortcuts_val();

        Arc::new(Self {
            state: Mutex::new(st),
            tm_sampler: Mutex::new(TaskManagerSampler::default()),
            mpris_tx: Mutex::new(None),
            current_desktop: env::var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .to_lowercase(),
        })
    }

    pub fn build_full_json(&self) -> String {
        let st = self.state.state_guard();
        let patch = st.build_patch(SIG_ALL_INIT);
        serde_json::to_string(&patch).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn emit_groups(&self, mask: u32, task_switch_dir: i32) {
        let patch = {
            let st = self.state.state_guard();
            st.build_patch(mask)
        };
        push_patch_to_qt(mask, task_switch_dir, &patch);
    }
}

impl DynaisState {
    pub(super) fn can_show_notification_popup(&self) -> bool {
        !self.dnd_on
            && self.mode != "sudo_prompt"
            && self.mode != "control_center"
            && !self.search_forced
            && self.search_query.is_empty()
    }

    pub(super) fn front_progress(&self) -> Option<&crate::progress::Task> {
        self.progress_tasks
            .iter()
            .find(|t| t.key == self.primary_task_key)
    }

    pub(super) fn background_progress(&self) -> Option<&crate::progress::Task> {
        self.front_progress()
            .or_else(|| {
                self.progress_tasks.iter().find(|t| {
                    !matches!(
                        t.phase.as_str(),
                        "completed" | "failed" | "cancelled" | "ended"
                    )
                })
            })
            .or_else(|| self.progress_tasks.first())
    }

    pub(super) fn active_layout(&self) -> &CcProfile {
        self.cc_layout.profile(&self.cfg.island_style)
    }
    pub(super) fn active_layout_mut(&mut self) -> &mut CcProfile {
        self.cc_layout.profile_mut(&self.cfg.island_style)
    }

    pub(super) fn resting_mode(&self) -> String {
        if self.has_activity() || self.all_players.len() >= 2 {
            "media_compact".to_string()
        } else if self.has_media || self.cfg.idle_mode == "pill" {
            "idle".to_string()
        } else {
            "hidden".to_string()
        }
    }
}

impl DynaisState {
    pub(super) fn controls_hardware(&self) -> dynais_core::hardware::Hardware {
        let mut hw = *dynais_core::hardware::hardware();
        hw.has_backlight |= self.external_brightness.is_some();
        hw
    }

    fn show_battery(&self) -> bool {
        self.cfg.show_battery && dynais_core::hardware::hardware().has_battery
    }

    fn build_header_status_text(&self) -> String {
        let mut parts = Vec::new();
        if self.show_battery() {
            parts.push(format!("{}%", self.bat_pct));
        }
        if self.cfg.show_cpu {
            parts.push(format!("CPU {}%", self.cpu_pct));
        }
        if self.cfg.show_ram {
            parts.push(format!("RAM {}%", self.ram_pct));
        }
        if parts.is_empty() {
            "DynaIS".to_string()
        } else {
            parts.join("   •   ")
        }
    }

    pub(super) fn build_patch(&self, mask: u32) -> Value {
        let mut m = Map::new();

        if mask & SIG_STATE != 0 {
            m.insert("mode".into(), json!(self.mode));
            m.insert("ccSubMenu".into(), json!(self.cc_sub_menu));
            if self.mode != "control_center" || self.cc_sub_menu != "note" {
                m.insert("quickNotes".into(), json!({}));
            }
            m.insert("fullscreenActive".into(), json!(self.fullscreen_active));
            m.insert(
                "fullscreenHidden".into(),
                json!(self.is_effectively_fs_hidden()),
            );
            m.insert("cursorPeek".into(), json!(self.cursor_peek));
            m.insert(
                "gamePointerGrabbed".into(),
                json!(self.gamescope_cursor_grabbed),
            );
            m.insert(
                "gamePointerTarget".into(),
                json!(self.gamescope_input_target),
            );
            m.insert(
                "gameCursorBlocked".into(),
                json!(self.gamescope_pid.is_some() && !self.fs_cursor_visible),
            );
            m.insert("desktopFocused".into(), json!(self.desktop_focused));
            m.insert("searchForced".into(), json!(self.search_forced));
            m.insert(
                "searchFocusAllowed".into(),
                json!(self.search_forced && !self.external_search),
            );
            m.insert("requestedCcTab".into(), json!(self.requested_cc_tab));
            m.insert("sliderIcon".into(), json!(self.slider_icon));
            m.insert("sliderPct".into(), json!(self.slider_pct));
            m.insert("sliderText".into(), json!(self.slider_text));
            m.insert("osdPopupActive".into(), json!(self.osd_popup_active));
            m.insert("dndGlowColor1".into(), json!(self.dnd_glow_color1));
            m.insert("dndGlowColor2".into(), json!(self.dnd_glow_color2));
            m.insert("notifTitle".into(), json!(self.notif_title));
            m.insert("notifBody".into(), json!(self.notif_body));
            m.insert("notifIconUrl".into(), json!(self.notif_icon_url));
            m.insert("notifDbusId".into(), json!(self.notif_dbus_id));
            m.insert("notifActions".into(), json!(self.notif_actions));
            m.insert("sudoPromptTitle".into(), json!(self.sudo_prompt_title));
            m.insert("sudoPromptSubtitle".into(), json!(self.sudo_prompt_subtitle));
            m.insert("sudoPromptError".into(), json!(self.sudo_prompt_error));
            m.insert("sudoPromptBusy".into(), json!(self.sudo_prompt_busy));
        }

        if mask & SIG_LANGUAGE != 0 {
            m.insert(
                "calWeekdayHeaders".into(),
                json!(weekday_headers(&self.cfg.language)),
            );
            m.insert("tr".into(), translations_to_json(&self.tr));
        }
        if mask & (SIG_CONFIG|SIG_STATE)!=0{
            let gaming=self.cfg.game_mode && self.fullscreen_active;
            m.insert("reduceMotion".into(),json!(self.cfg.reduce_motion || gaming));
        }
        if mask & SIG_CONFIG != 0 {
            m.insert("btHideUnnamed".into(), json!(self.cfg.bt_hide_unnamed));
            m.insert("searchWidth".into(), json!(self.cfg.search_width.max(140)));
            m.insert(
                "notifClickActivate".into(),
                json!(self.cfg.notif_click_activate),
            );
            m.insert("showBattery".into(), json!(self.show_battery()));
            m.insert(
                "hasSystemStats".into(),
                json!(self.show_battery() || self.cfg.show_cpu || self.cfg.show_ram),
            );
            let mut pbtns = Vec::new();
            let tr_or = |k: &str, def: &str| self.tr.get(k).cloned().unwrap_or_else(|| def.into());
            if self.cfg.power_lock {
                pbtns.push(json!({"action": "lock", "label": tr_or("lock", "Kilitle"), "icon": "lock", "tone": "neutral"}));
            }
            if self.cfg.power_suspend {
                pbtns.push(json!({"action": "suspend", "label": tr_or("suspend", "Uyku"), "icon": "moon", "tone": "neutral"}));
            }
            if self.cfg.power_logout {
                pbtns.push(json!({"action": "logout", "label": tr_or("logout", "Çıkış"), "icon": "back", "tone": "neutral"}));
            }
            if self.cfg.power_reboot {
                pbtns.push(json!({"action": "reboot", "label": tr_or("reboot", "Yeniden"), "icon": "reboot", "tone": "warn"}));
            }
            if self.cfg.power_poweroff {
                pbtns.push(json!({"action": "poweroff", "label": tr_or("poweroff", "Kapat"), "icon": "power", "tone": "danger"}));
            }
            m.insert("powerButtons".into(), json!(pbtns));
            m.insert("powerCompact".into(), json!(self.cfg.power_compact));
            m.insert("defaultCcTab".into(), json!(self.cfg.default_cc_tab));
            m.insert(
                "showShortcutLabels".into(),
                json!(self.active_layout().show_shortcut_labels),
            );
            m.insert(
                "showCcTileLabels".into(),
                json!(self.active_layout().show_tile_labels),
            );
            m.insert(
                "ccCloseOnOutsideClick".into(),
                json!(self.cfg.cc_close_on_outside_click),
            );
            m.insert(
                "ccIconNavigation".into(),
                json!(self.cfg.icon_navigation()),
            );
            m.insert("ccBtnAnim".into(), json!(self.cfg.cc_btn_anim));
            m.insert(
                "ccBtnAnimSpeedMs".into(),
                json!(self.cfg.cc_btn_anim_speed_ms),
            );
            m.insert("clock24h".into(), json!(self.cfg.clock_24h));
            m.insert("clockFontUrl".into(), json!(self.clock_font_url));
            m.insert("clockFontFamily".into(), json!(self.clock_font_family));
            m.insert("marginTop".into(), json!(self.cfg.margin_top));
            m.insert("idleWidth".into(), json!(self.cfg.idle_width));
            m.insert("idleHeight".into(), json!(self.cfg.idle_height));
            m.insert(
                "scaleFactor".into(),
                json!((self.cfg.scale_pct as f64) / 100.0),
            );
            m.insert(
                "animDuration".into(),
                json!(self.cfg.anim_duration_ms.max(60)),
            );
            m.insert("mediaEffect".into(), json!(self.cfg.media_effect));
            m.insert(
                "progressEdgeEffect".into(),
                json!(self.cfg.progress_edge_effect),
            );
            m.insert("progressEffect".into(), json!(self.cfg.progress_effect));
            m.insert(
                "progressColor".into(),
                json!(if self.cfg.progress_color_mode == "custom" {
                    &self.cfg.progress_custom_color
                } else {
                    self.cfg.active_palette()[1]
                }),
            );
            m.insert("dndGlowEffect".into(), json!(self.cfg.dnd_glow_effect));
            m.insert("osdStyle".into(), json!(self.cfg.osd_style));
            m.insert(
                "dndGlowThickness".into(),
                json!(self.cfg.dnd_glow_thickness),
            );
            m.insert("dndGlowSpeedMs".into(), json!(self.cfg.dnd_glow_speed_ms));
            m.insert("hoverExpand".into(), json!(self.cfg.hover_expand));
            m.insert(
                "desktopTypeSearch".into(),
                json!(self.cfg.desktop_type_search),
            );
            m.insert(
                "mediaCcClickMode".into(),
                json!(self.cfg.media_cc_click_mode),
            );
            let [background, accent, text] = self.cfg.active_palette();
            m.insert("bgColor".into(), json!(background));
            m.insert("bgOpacity".into(), json!(self.cfg.active_opacity()));
            m.insert("accentColor".into(), json!(accent));
            m.insert("textColor".into(), json!(text));
            m.insert("fontSize".into(), json!(self.cfg.font_size));
            m.insert(
                "rtl".into(),
                json!(dynais_core::i18n::is_rtl(&self.cfg.language)),
            );
            m.insert("monitorFollow".into(), json!(self.cfg.monitor_follow));
            m.insert("visualizerBars".into(), json!(self.cfg.visualizer_bars));
            m.insert("hoverTypeSearch".into(), json!(self.cfg.hover_type_search));
            m.insert("localeCode".into(), json!(self.cfg.language));
            m.insert("islandStyle".into(), json!(self.cfg.island_style));
            m.insert("spectrumOptions".into(), json!({
                "shape": self.cfg.spectrum_shape,
                "height": self.cfg.spectrum_height,
                "width": self.cfg.spectrum_width,
                "gain": self.cfg.spectrum_gain
            }));
            m.insert("autoTheme".into(),json!(self.cfg.auto_theme));
            m.insert("liquidGlass".into(), json!(self.cfg.liquid_glass));
            m.insert("gameMode".into(),json!(self.cfg.game_mode));
        }

        if mask & SIG_CAPTURE != 0 {
            m.insert("pulseCapture".into(), self.capture.view());
        }
        if mask & SIG_TOOLS!=0 {
            m.insert("desktopTools".into(),self.tools.view());
            if self.mode=="control_center" && self.cc_sub_menu=="note" { m.insert("quickNotes".into(),self.tools.notes()); }
        }
        if mask & SIG_MEDIA!=0 {
            m.insert("playerChoices".into(),Value::Array(self.all_players.iter().map(|p|json!({
                "service":p.service, "name":p.service.trim_start_matches("org.mpris.MediaPlayer2."),
                "title":p.title,"playing":p.playing,"current":p.service==self.active_service
            })).collect()));
        }
        if mask & SIG_TIMING != 0 {
            m.insert("timing".into(), self.timing.view());
        }
        if mask & SIG_CONFIG != 0 {
            m.insert("timerCs".into(), json!(self.cfg.timer_centiseconds));
            m.insert("timerSound".into(), json!(self.cfg.timer_sound));
            m.insert("syncedLyrics".into(), json!(self.cfg.synced_lyrics));
            m.insert("clipboardHistory".into(), json!(self.cfg.clipboard_history));
            m.insert("clipboardPersist".into(), json!(self.cfg.clipboard_persist));
        }
        if mask & SIG_MEDIA != 0 {
            let playback = self.all_players.get(self.primary_player_idx)
                .filter(|p| self.cfg.synced_lyrics && self.has_media && p.service == self.active_service)
                .map(|p| json!({
                    "owner": p.owner, "service": p.service, "id": p.track_id,
                    "title": p.title, "artist": p.artist, "album": p.album,
                    "duration": p.len_sec, "position": p.pos_us, "stamp": p.stamp,
                    "rate": p.rate, "playing": p.playing
                }));
            m.insert("playback".into(), json!(playback));
            m.insert("hasMedia".into(), json!(self.has_media));
            m.insert("isPlaying".into(), json!(self.is_playing));
            m.insert("trackTitle".into(), json!(self.track_title));
            m.insert("trackArtist".into(), json!(self.track_artist));
            m.insert("trackArt".into(), json!(self.track_art));
            m.insert("playerIconUrl".into(), json!(self.player_icon_url));
            m.insert("coverColor1".into(), json!(self.coverColor1_or_accent()));
            m.insert("coverColor2".into(), json!(self.cover_color2));
            m.insert("trackPosSec".into(), json!(self.track_pos_sec));
            m.insert("trackLenSec".into(), json!(self.track_len_sec));
            m.insert(
                "trackPosText".into(),
                json!(format!(
                    "{:02}:{:02}",
                    self.track_pos_sec / 60,
                    self.track_pos_sec % 60
                )),
            );
            m.insert(
                "trackLenText".into(),
                json!(format!(
                    "{:02}:{:02}",
                    self.track_len_sec / 60,
                    self.track_len_sec % 60
                )),
            );
            let ratio = if self.track_len_sec > 0 {
                (self.track_pos_sec as f64) / (self.track_len_sec as f64)
            } else {
                0.0
            };
            m.insert("trackProgressRatio".into(), json!(ratio));
            m.insert(
                "primaryTaskKind".into(),
                json!(self.front_progress().map(|t| t.kind.as_str()).unwrap_or(
                    if self.front_timer() { &self.primary_task_key } else if self.primary_task_key == "clock" {
                        "clock"
                    } else {
                        "media"
                    }
                )),
            );
            m.insert(
                "progressTask".into(),
                self.background_progress()
                    .map(|t| json!(t))
                    .unwrap_or_else(|| json!({})),
            );
            m.insert("secondaryTasks".into(), json!(self.secondary_tasks));
            m.insert("expandedShowClock".into(), json!(self.expanded_show_clock));
            m.insert("expandedBackTasks".into(), json!(self.expanded_back_tasks));
            m.insert("secondaryIconUrl".into(), json!(self.secondary_icon_url));
            m.insert("secondaryIsClock".into(), json!(self.secondary_is_clock));
        }

        if mask & SIG_SYSTEM != 0 {
            let hdr = self.build_header_status_text();
            let cmp = hdr.replace("   •   ", "  ·  ");
            m.insert(
                "todayDateStr".into(),
                json!(build_today_date_str(&self.cfg.language)),
            );
            m.insert("volPct".into(), json!(self.vol_pct));
            m.insert("volMuted".into(), json!(self.vol_muted));
            m.insert("briPct".into(), json!(self.bri_pct));
            m.insert("wifiOn".into(), json!(self.wifi_on));
            m.insert("wifiPresent".into(), json!(self.adapters.wifi));
            m.insert(
                "wiredAvailable".into(),
                json!(!self.adapters.ethernet.is_empty()),
            );
            m.insert("wiredBusy".into(), json!(self.wired_busy));
            m.insert("wiredConnected".into(), json!(self.adapters.wired));
            m.insert("btPresent".into(), json!(self.bt_present));
            m.insert("wifiSsid".into(), json!(self.wifi_ssid));
            m.insert("wifiSignalPct".into(), json!(self.wifi_signal_pct));
            m.insert("btOn".into(), json!(self.bt_on));
            m.insert("btConnectedCount".into(), json!(self.bt_connected_count));
            m.insert("btConnectedName".into(), json!(self.bt_connected_name));
            m.insert("btBatteryPct".into(), json!(self.bt_battery_pct));
            m.insert("darkTheme".into(), json!(self.dark_theme));
            m.insert("hotspotOn".into(), json!(self.hotspot_on));
            m.insert("hotspotSsid".into(), json!(self.hotspot_ssid));
            m.insert("hotspotError".into(), json!(self.hotspot_error));
            m.insert("hotspotBusy".into(), json!(self.hotspot_busy));
            m.insert("nightLightOn".into(), json!(self.nightlight_on));
            m.insert("airplaneOn".into(), json!(self.airplane_on));
            m.insert("dndOn".into(), json!(self.dnd_on));
            m.insert("dndRemainingMin".into(), json!(self.dnd_remaining_min));
            m.insert("caffeineOn".into(), json!(self.caffeine_on));
            m.insert(
                "caffeineRemainingMin".into(),
                json!(self.caffeine_remaining_min),
            );
            m.insert("powerProfile".into(), json!(self.power_profile));
            m.insert("batPct".into(), json!(self.bat_pct));
            m.insert("batCharging".into(), json!(self.bat_charging));
            m.insert("cpuPct".into(), json!(self.cpu_pct));
            m.insert("ramPct".into(), json!(self.ram_pct));
            m.insert("headerStatusText".into(), json!(hdr));
            m.insert("compactStatusText".into(), json!(cmp));
        }

        if mask & SIG_SHORTCUTS != 0 {
            let layout = self.active_layout();
            let shortcuts = layout.shortcut_indices(self.shortcuts_val.len()).into_iter().map(|index| {
                let mut entry = self.shortcuts_val[index].clone();
                if layout.shortcut_toggles.contains(&index) {
                    entry["hidden"] = json!(!entry["hidden"].as_bool().unwrap_or(false));
                }
                entry
            }).collect();
            m.insert("shortcuts".into(), Value::Array(shortcuts));
        }

        if mask & SIG_WIFI_LIST != 0 {
            m.insert("wifiConnecting".into(), json!(self.wifi_connecting));
            m.insert("wifiError".into(), json!(self.wifi_error));
            m.insert("wifiPasswordSsid".into(), json!(self.wifi_password_ssid));
            m.insert("wifiNetworks".into(), json!(self.wifi_networks));
            m.insert("wifiScanning".into(), json!(self.wifi_scanning));
        }

        if mask & (SIG_BT_LIST | SIG_CONFIG) != 0 {
            let filtered: Vec<Value> = if !self.cfg.bt_hide_unnamed {
                self.bt_devices_raw.clone()
            } else {
                self.bt_devices_raw
                    .iter()
                    .filter(|d| {
                        !d.get("unnamed").and_then(|v| v.as_bool()).unwrap_or(false)
                            || d.get("connected")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false)
                            || d.get("paired").and_then(|v| v.as_bool()).unwrap_or(false)
                    })
                    .cloned()
                    .collect()
            };
            m.insert("btDevices".into(), json!(filtered));
            m.insert("btScanning".into(), json!(self.bt_scanning));
        }

        if mask & SIG_SEARCH != 0 {
            m.insert("searchGeneration".into(), json!(self.search_generation));
            m.insert("searchQuery".into(), json!(self.search_query));
            m.insert("searchResults".into(), json!(self.search_results));
        }

        if mask & SIG_FS_CURSOR != 0 {
            m.insert("fsCursorX".into(), json!(self.fs_cursor_x));
            m.insert("fsCursorY".into(), json!(self.fs_cursor_y));
            m.insert("fsCursorVisible".into(), json!(self.fs_cursor_visible));
        }

        if mask & SIG_TASK_LIST != 0 {
            m.insert("gpuText".into(),json!(self.gpu_text));
            m.insert("taskList".into(), json!(self.task_list));
            m.insert("taskSort".into(), json!(self.task_sort));
            m.insert("netTotalText".into(), json!(self.net_total_text));
        }

        if mask & SIG_AUDIO_DEVICES != 0 {
            m.insert("audioOutputs".into(), json!(self.audio_outputs));
            m.insert("audioInputs".into(), json!(self.audio_inputs));
            m.insert("micPct".into(), json!(self.mic_pct));
            m.insert("micMuted".into(), json!(self.mic_muted));
            m.insert("audioScanning".into(), json!(self.audio_scanning));
        }

        if mask & SIG_DISPLAY_LIST != 0 {
            m.insert("monitorProfiles".into(),json!(self.monitor_profiles));
            m.insert("displayOutputs".into(), json!(self.display_outputs));
            m.insert(
                "displayChangeFailed".into(),
                json!(self.display_change_failed),
            );
            m.insert("displayScanning".into(), json!(self.display_scanning));
            m.insert("displayConfirmSec".into(), json!(self.display_confirm_sec));
        }

        if mask & SIG_NOTIF_HISTORY != 0 {
            m.insert("notifHistory".into(), grouped_notifications(&self.notif_history,&self.replies));
            let mut muted = Vec::new();
            for (k, info) in &self.notif_rules {
                if rule_expired(info,notification_now()) {continue;}
                let md = info
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("normal");
                if md == "silent" || md == "blocked" {
                    let nm = info.get("name").and_then(|v| v.as_str()).unwrap_or(k);
                    let ic = info.get("iconUrl").and_then(|v| v.as_str()).unwrap_or("");
                    muted.push(json!({
                        "key": k,
                        "name": nm,
                        "iconUrl": ic,
                        "mode": md,
                    }));
                }
            }
            muted.sort_by(|a, b| {
                let an = a
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let bn = b
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                an.cmp(&bn)
            });
            m.insert("mutedNotifApps".into(), json!(muted));
        }

        if mask & SIG_CALENDAR != 0 {
            m.insert(
                "calMonthTitle".into(),
                json!(build_cal_month_title(
                    self.cal_year,
                    self.cal_month,
                    &self.cfg.language
                )),
            );
            m.insert(
                "calDays".into(),
                json!(build_cal_days(
                    self.cal_year,
                    self.cal_month,
                    &self.cal_selected_date,
                    &self.cal_events
                )),
            );
            m.insert(
                "calSelectedDateText".into(),
                json!(build_cal_selected_date_text(
                    &self.cal_selected_date,
                    &self.cfg.language
                )),
            );
            m.insert("calSelectedEvents".into(),json!(self.calendar_rows(&self.cal_query)));
            m.insert("calFile".into(),self.cal_file.view());
            m.insert("calQuery".into(),json!(self.cal_query));
        }

        if mask & (SIG_CC_LAYOUT | SIG_CONFIG) != 0 {
            let tr_or = |k: &str, def: &str| self.tr.get(k).cloned().unwrap_or_else(|| def.into());
            let profile = self.active_layout();
            let hardware = self.controls_hardware();
            let tiles = |list: &[String]| {
                Value::Array(list.iter().filter(|id| hardware.supports(id)).map(|id| json!(id)).collect())
            };
            m.insert("canAdjustBrightness".into(), json!(hardware.has_backlight));
            let ctrl_secs: Vec<Value> = profile
                .controls_sections
                .iter()
                .filter(|id| hardware.supports(id))
                .map(|s| {
                    let lbl = match s.as_str() {
                        "tiles" => tr_or("sec_tiles", "Hızlı Butonlar"),
                        "volume" => tr_or("sec_volume", "Ses Çubuğu"),
                        "brightness" => tr_or("sec_brightness", "Parlaklık Çubuğu"),
                        "media" => tr_or("sec_media", "Medya Oynatıcı"),
                        _ => s.clone(),
                    };
                    json!({
                        "id": s,
                        "visible": !profile.controls_hidden.contains(s),
                        "label": lbl,
                    })
                })
                .collect();
            let apps_secs: Vec<Value> = profile
                .apps_sections
                .iter()
                .map(|s| {
                    let lbl = match s.as_str() {
                        "tiles" => tr_or("sec_extra_tiles", "Ek Kontroller"),
                        "shortcuts" => tr_or("sec_shortcuts", "Uygulama Kısayolları"),
                        _ => s.clone(),
                    };
                    json!({
                        "id": s,
                        "visible": !profile.apps_hidden.contains(s),
                        "label": lbl,
                    })
                })
                .collect();
            m.insert("ccTabOrder".into(), json!(profile.tab_order));
            m.insert("ccHiddenTiles".into(), json!(profile.hidden_tiles));
            m.insert(
                "ccControlsTiles".into(),
                tiles(&profile.controls_tiles),
            );
            m.insert("ccAppsTiles".into(), tiles(&profile.apps_tiles));
            let (controls, apps) = (&profile.controls_tile_style, &profile.apps_tile_style);
            m.insert(
                "ccControlsTileStyle".into(),
                json!(controls),
            );
            m.insert(
                "ccAppsTileStyle".into(),
                json!(apps),
            );
            m.insert("ccControlsSections".into(), json!(ctrl_secs));
            m.insert("ccAppsSections".into(), json!(apps_secs));
            m.insert("ccShortcutSize".into(), json!(profile.shortcut_size));
        }

        Value::Object(m)
    }

    #[allow(non_snake_case)]
    fn coverColor1_or_accent(&self) -> &str {
        if self.cover_color1.is_empty() {
            self.cfg.active_palette()[1]
        } else {
            &self.cover_color1
        }
    }
}

#[test]
fn game_mode_restores_user_motion_preference(){
    let engine=DynaisEngine::new();
    let mut st=engine.state.state_guard();
    st.cfg.game_mode=true;
    st.cfg.reduce_motion=false;
    for full in [false,true,false]{
        st.fullscreen_active=full;
        assert_eq!(st.build_patch(SIG_STATE)["reduceMotion"],full);
    }
    st.cfg.reduce_motion=true;
    assert_eq!(st.build_patch(SIG_CONFIG)["reduceMotion"],true);
}
