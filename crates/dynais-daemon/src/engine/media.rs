use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct MprisPlayer {
    pub service: String,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub art_url: String,
    pub icon_url: String,
    pub track_id: String,
    pub len_sec: i32,
    pub pos_sec: i32,
    pub album: String,
    pub pos_us: i64,
    pub stamp: i64,
    pub rate: f64,
    pub pos_fetched: bool,
    pub owner: String,
}

pub(super) struct MediaArtRequest {
    generation: u64,
    art_url: String,
    fallback_icon: String,
    accent_hex: String,
}

impl DynaisEngine {
    // --- Multi-Task Dynamic Island Cycling & Selection ---
    pub(super) fn cycle_task(self: &Arc<Self>, delta: i32) {
        let mut art_job: Option<MediaArtRequest> = None;
        let switched = {
            let mut st = self.state.state_guard();
            if !st.has_activity() && (!st.has_media || st.all_players.len() <= 1) {
                return;
            }
            st.update_secondary_bubble_info();
            if st.task_queue.len() <= 1 {
                return;
            }
            let mut q = if st.mode == "media_expanded" {
                let cur_front = if st.front_progress().is_some() || st.front_timer() {
                    st.primary_task_key.clone()
                } else if st.expanded_show_clock {
                    "clock".to_string()
                } else if !st.selected_service.is_empty() {
                    st.selected_service.clone()
                } else if !st.active_service.is_empty() {
                    st.active_service.clone()
                } else {
                    st.primary_task_key.clone()
                };
                let mut tmp: Vec<String> = st
                    .task_queue
                    .iter()
                    .filter(|&k| k != &cur_front)
                    .cloned()
                    .collect();
                tmp.insert(0, cur_front);
                tmp
            } else {
                st.task_queue.clone()
            };
            if q.len() <= 1 {
                return;
            }
            if delta < 0 {
                let first = q.remove(0);
                q.push(first);
            } else if let Some(last) = q.pop() {
                q.insert(0, last);
            }
            let nxt = q[0].clone();
            st.task_queue = q;
            st.primary_task_key = nxt.clone();

            if st.front_progress().is_some() || st.front_timer() {
                st.expanded_show_clock = false;
            } else if nxt == "clock" {
                st.expanded_show_clock = st.mode == "media_expanded";
            } else {
                st.expanded_show_clock = false;
                st.selected_service = nxt.clone();
                if let Some(pos) = st.all_players.iter().position(|p| p.service == nxt) {
                    st.primary_player_idx = pos;
                }
                art_job = st.apply_selected_player_inner();
            }

            if st.mode == "notification" {
                stop_qt_timer(TIMER_COLLAPSE);
                st.collapse_timer_running = false;
                st.mode = "media_compact".to_string();
            } else if st.mode == "media_expanded" && st.collapse_timer_running {
                arm_qt_timer(TIMER_COLLAPSE, st.cfg.media_collapse_ms, true);
            }
            st.update_secondary_bubble_info();
            true
        };
        if switched {
            let anim_dir = if delta < 0 { 1 } else { -1 };
            self.emit_groups(SIG_MEDIA | SIG_STATE | SIG_TASK_SWITCHED, anim_dir);
            if let Some(request) = art_job {
                self.resolve_art_and_colors_async(request);
            }
        }
    }

    pub(super) fn select_task(self: &Arc<Self>, key: &str) {
        let mut art_job: Option<MediaArtRequest> = None;
        let switched = {
            let mut st = self.state.state_guard();
            if !st.has_activity() && (!st.has_media || st.all_players.len() <= 1) {
                return;
            }
            if key != "clock"
                && !st.all_players.iter().any(|p| p.service == key)
                && !st.progress_tasks.iter().any(|t| t.key == key)
                && !st.timing.keys().any(|k| k == key)
            {
                return;
            }
            let old_primary = if st.mode == "media_expanded" && st.expanded_show_clock {
                "clock".to_string()
            } else {
                st.primary_task_key.clone()
            };
            if key == old_primary {
                return;
            }
            st.task_queue.retain(|x| x != key);
            st.task_queue.insert(0, key.to_string());
            if !old_primary.is_empty() && old_primary != key {
                st.task_queue.retain(|x| x != &old_primary);
                st.task_queue.push(old_primary);
            }

            if st.progress_tasks.iter().any(|t| t.key == key) || st.timing.keys().any(|k| k == key) {
                st.primary_task_key = key.to_string();
                st.expanded_show_clock = false;
            } else if key == "clock" {
                st.primary_task_key = "clock".to_string();
                st.expanded_show_clock = st.mode == "media_expanded";
            } else {
                st.expanded_show_clock = false;
                st.primary_task_key = key.to_string();
                st.selected_service = key.to_string();
                if let Some(pos) = st.all_players.iter().position(|p| p.service == key) {
                    st.primary_player_idx = pos;
                }
                art_job = st.apply_selected_player_inner();
            }
            if st.mode == "notification" {
                stop_qt_timer(TIMER_COLLAPSE);
                st.collapse_timer_running = false;
                st.mode = "media_compact".to_string();
            }
            st.update_secondary_bubble_info();
            true
        };
        if switched {
            self.emit_groups(SIG_MEDIA | SIG_STATE | SIG_TASK_SWITCHED, 1);
            if let Some(request) = art_job {
                self.resolve_art_and_colors_async(request);
            }
        }
    }

    pub fn set_progress(&self, tasks: Vec<crate::progress::Task>) {
        let mut restart = None;
        {
            let mut st = self.state.state_guard();
            if st.progress_tasks == tasks {
                return;
            }
            if tasks.iter().any(|task| {
                task.restart_notice
                    && !st
                        .progress_tasks
                        .iter()
                        .any(|old| old.key == task.key && old.restart_notice)
            }) {
                restart = Some((
                    st.tr.get("distro_upd_done_title").cloned().unwrap_or_default(),
                    st.tr.get("update_restart").cloned().unwrap_or_default(),
                ));
            }
            let was_empty = st.progress_tasks.is_empty();
            let front_removed = st.front_progress().is_some()
                && !tasks.iter().any(|t| t.key == st.primary_task_key);
            let new_foreground = tasks.iter().find(|task| {
                (task.key == "progress:preview" || task.key.starts_with("managed:") || task.manager.is_some())
                    && !st.progress_tasks.iter().any(|old| old.key == task.key)
            });
            if let Some(task) = new_foreground.or_else(|| {
                tasks
                    .first()
                    .filter(|_| (was_empty && st.mode == "hidden") || front_removed)
            }) {
                st.primary_task_key = task.key.clone();
                st.expanded_show_clock = false;
            }
            st.progress_tasks = tasks;
            if matches!(st.mode.as_str(), "idle" | "hidden" | "media_compact")
                || (front_removed
                    && st.mode == "media_expanded"
                    && !st.has_media
                    && st.progress_tasks.is_empty())
            {
                st.mode = st.resting_mode();
            }
            st.update_secondary_bubble_info();
        }
        self.emit_groups(SIG_STATE | SIG_MEDIA, 0);
        if let Some((title, body)) = restart {
            self.show_internal_distro_notif(&title, &body);
        }
    }
}

impl DynaisEngine {
    // --- MPRIS Media Polling & Controls ---
    pub fn poll_mpris_async(self: &Arc<Self>, fetch_pos: bool) {
        let sender = {
            let mut guard = self.mpris_tx.state_guard();
            if let Some(tx) = guard.as_ref() {
                tx.clone()
            } else {
                let (tx, rx) = std::sync::mpsc::sync_channel::<bool>(1);
                let eng = Arc::clone(self);
                thread::spawn(move || {
                    let mut reusable_buf = vec![0u8; 65536];
                    while let Ok(fp) = rx.recv() {
                        eng.poll_mpris_inner(fp, &mut reusable_buf);
                    }
                });
                *guard = Some(tx.clone());
                tx
            }
        };
        let _ = sender.try_send(fetch_pos);
    }

    fn poll_mpris_inner(self: &Arc<Self>, fetch_pos: bool, buf: &mut [u8]) {
        // Retry a cached snapshot only, never repeat the bus round trip.
        let needed =
            unsafe { qt_mpris_poll_json(fetch_pos, buf.as_mut_ptr().cast(), buf.len(), false) };
        if needed == 0 || needed > 8 * 1024 * 1024 {
            return;
        }
        let mut large;
        let slice = if needed > buf.len() {
            large = vec![0u8; needed];
            if unsafe { qt_mpris_poll_json(fetch_pos, large.as_mut_ptr().cast(), needed, true) }
                != needed
            {
                return;
            }
            &large[..]
        } else {
            &buf[..needed]
        };
        let Ok(raw_arr) = serde_json::from_slice::<Vec<Value>>(slice) else {
            return;
        };

        let mut active_list: Vec<MprisPlayer> = Vec::new();
        for item in raw_arr {
            let srv = item
                .get("service")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if srv.is_empty() {
                continue;
            }
            let status = item.get("status").and_then(|v| v.as_str()).unwrap_or("");
            let playing = status == "Playing";
            let de = item.get("de").and_then(|v| v.as_str()).unwrap_or("");
            let ident = item.get("ident").and_then(|v| v.as_str()).unwrap_or("");
            let title = item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Medya")
                .to_string();
            let artist = item
                .get("artist")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let art_url = item
                .get("art_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let track_id = item
                .get("track_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let len_us = item.get("len_us").and_then(|v| v.as_i64()).unwrap_or(0);
            let pos_us = item.get("pos_us").and_then(|v| v.as_i64()).unwrap_or(0);

            let len_sec = ((len_us as f64) / 1_000_000.0).round().max(0.0) as i32;
            let mut pos_sec = ((pos_us as f64) / 1_000_000.0).round().max(0.0) as i32;
            if len_sec > 0 && pos_sec > len_sec {
                pos_sec = len_sec;
            }
            let icon_url = resolve_icon_to_url(de, &srv, ident);

            let owner = item
                .get("owner")
                .and_then(Value::as_str)
                .unwrap_or_default();
            // An identical title alone never identifies the emitting player.
            if active_list
                .iter()
                .any(|p| same_track(p, &srv, owner, &track_id, &title, &artist, len_sec))
            {
                continue;
            }

            active_list.push(MprisPlayer {
                service: srv,
                playing,
                title,
                artist,
                art_url,
                icon_url,
                track_id,
                len_sec,
                pos_sec,
                album: item["album"].as_str().unwrap_or_default().to_owned(),
                pos_us,
                stamp: item["stamp"].as_i64().unwrap_or_default(),
                rate: item["rate"].as_f64().unwrap_or(1.0),
                pos_fetched: fetch_pos,
                owner: owner.to_owned(),
            });
        }

        active_list.sort_by(|a, b| {
            b.playing
                .cmp(&a.playing)
                .then_with(|| a.service.cmp(&b.service))
        });

        let game_cursor_hidden = self.is_fullscreen_cursor_hidden();
        let mut mask = 0u32;
        let mut art_job: Option<MediaArtRequest> = None;
        {
            let mut st = self.state.state_guard();
            if !active_list.is_empty() {
                let prev_title = st.track_title.clone();
                let was_media = st.has_media;
                let prev_player_count = st.all_players.len();
                let prev_snap = st.media_snapshot_tuple();
                let prev_sec = st.secondary_tasks.clone();
                let prev_back = st.expanded_back_tasks.clone();

                let anchor_changed = st.cfg.synced_lyrics && (prev_player_count != active_list.len() ||
                    st.all_players.iter().zip(&active_list).any(|(a,b)|
                        a.owner != b.owner || a.service != b.service || a.track_id != b.track_id ||
                        a.rate != b.rate || a.album != b.album || a.playing != b.playing ||
                        (fetch_pos && (a.pos_us != b.pos_us || a.stamp != b.stamp))));
                st.all_players = active_list;
                if !st.has_activity()
                    && prev_player_count <= 1
                    && st.all_players.len() >= 2
                    && st.primary_task_key == "clock"
                {
                    st.primary_task_key = st.all_players[0].service.clone();
                }
                st.primary_player_idx = st
                    .all_players
                    .iter()
                    .position(|p| p.service == st.selected_service)
                    .unwrap_or(0);
                art_job = st.apply_selected_player_inner();
                st.update_secondary_bubble_info();

                if st.media_snapshot_tuple() != prev_snap
                    || anchor_changed
                    || st.secondary_tasks != prev_sec
                    || st.expanded_back_tasks != prev_back
                {
                    mask |= SIG_MEDIA;
                }
                if st.secondary_tasks != prev_sec || st.expanded_back_tasks != prev_back {
                    mask |= SIG_STATE;
                }

                let track_changed = (st.track_title != prev_title) || !was_media;
                if track_changed
                    && st.is_playing
                    && st.front_progress().is_none()
                    && !st.front_timer()
                    && st.cfg.expand_on_track_change
                    && !game_cursor_hidden
                    && !matches!(
                        st.mode.as_str(),
                        "slider" | "notification" | "control_center"
                    )
                {
                    st.mode = "media_expanded".to_string();
                    st.collapse_timer_running = true;
                    arm_qt_timer(TIMER_COLLAPSE, st.cfg.media_collapse_ms, true);
                    st.update_secondary_bubble_info();
                    mask |= SIG_STATE | SIG_MEDIA;
                } else if matches!(st.mode.as_str(), "idle" | "media_compact") {
                    let target = st.resting_mode();
                    if st.mode != target {
                        st.mode = target;
                        st.update_secondary_bubble_info();
                        mask |= SIG_STATE | SIG_MEDIA;
                    }
                }
            } else if st.has_media {
                st.all_players.clear();
                st.has_media = false;
                st.is_playing = false;
                st.active_service.clear();
                st.raw_art_url.clear();
                st.update_secondary_bubble_info();
                mask |= SIG_MEDIA;
                if (st.mode == "media_compact" || st.mode == "media_expanded")
                    && !st.has_activity()
                {
                    st.mode = st.resting_mode();
                    mask |= SIG_STATE;
                }
            }
        }

        if mask != 0 {
            self.emit_groups(mask, 0);
        }
        if let Some(request) = art_job {
            self.resolve_art_and_colors_async(request);
        }
    }

    fn resolve_art_and_colors_async(self: &Arc<Self>, request: MediaArtRequest) {
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let MediaArtRequest {
                generation,
                art_url,
                fallback_icon,
                accent_hex,
            } = request;
            let dir = art_cache_dir();
            let _ = fs::create_dir_all(&dir);
            let mut local_url = String::new();

            if let Some(p) = art_url.strip_prefix("file://") {
                let path = percent_encoding::percent_decode_str(p).decode_utf8();
                if let Ok(p) = path.as_deref() {
                if Path::new(p).is_absolute()
                    && fs::symlink_metadata(p)
                        .is_ok_and(|m| m.is_file() && m.len() <= 4 * 1024 * 1024)
                {
                    local_url = art_url.clone();
                }
                }
            } else if art_url.starts_with("http://") || art_url.starts_with("https://") {
                let h = short_hash(&art_url);
                let dest = dir.join(format!("cover_{}.jpg", h));
                if !dest.exists() {
                    if let Ok(data) = security::fetch(
                        &art_url,
                        Purpose::Cover,
                        Duration::from_millis(2500),
                        4 * 1024 * 1024,
                    ) {
                        if !data.is_empty() {
                            let _ = dynais_core::config::replace_config_file(&dest, &data);
                        }
                    }
                }
                if dest.exists() {
                    local_url = format!("file://{}", dest.display());
                }
            } else if let Some(h) = art_url
                .strip_prefix("inline:")
                .filter(|key| key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                let dest = dir.join(format!("cover_{h}.png"));
                if !dest.exists() {
                    if let Some(bytes) = inline_art(h) {
                        let _ = dynais_core::config::replace_config_file(&dest, &bytes);
                    }
                }
                if dest.is_file() {
                    local_url = format!("file://{}", dest.display());
                }
            }

            if let Some(path) = local_url
                .strip_prefix("file://")
                .map(Path::new)
                .filter(|p| p.parent() == Some(&dir))
            {
                art::maintain(&dir, Some(path));
            }
            let color_src = if !local_url.is_empty() {
                &local_url
            } else {
                &fallback_icon
            };
            let (c1, c2) = extract_colors_cached(color_src, &accent_hex);
            {
                let mut st = eng.state.state_guard();
                if !st.has_media || st.media_art_generation != generation {
                    return;
                }
                st.track_art = local_url;
                st.cover_color1 = c1;
                st.cover_color2 = c2;
            }
            eng.emit_groups(SIG_MEDIA, 0);
        });
    }

    pub(super) fn send_mpris_method(&self, method: &str) {
        let srv = {
            let st = self.state.state_guard();
            if st.mode == "media_expanded" && st.collapse_timer_running {
                arm_qt_timer(TIMER_COLLAPSE, st.cfg.media_collapse_ms, true);
            }
            st.active_service.clone()
        };
        if srv.is_empty() {
            return;
        }
        if let (Ok(srv), Ok(method)) = (CString::new(srv), CString::new(method)) {
            unsafe {
                qt_send_mpris_method(srv.as_ptr(), method.as_ptr());
            }
        }
        arm_qt_timer(TIMER_MPRIS_QUICK, 240, true);
    }

    pub(super) fn seek_media_ratio(&self, ratio: f64) {
        let r = ratio.clamp(0.0, 1.0);
        let (srv, tid, target_us, delta_us) = {
            let mut st = self.state.state_guard();
            if st.active_service.is_empty() || st.track_len_sec <= 0 {
                return;
            }
            if st.mode == "media_expanded" && st.collapse_timer_running {
                arm_qt_timer(TIMER_COLLAPSE, st.cfg.media_collapse_ms, true);
            }
            let target_sec = ((r * (st.track_len_sec as f64)).round() as i64).max(0);
            let target_us = target_sec * 1_000_000;
            let delta_us = (target_sec - (st.track_pos_sec as i64)) * 1_000_000;
            st.track_pos_sec = target_sec as i32;
            st.ignoring_pos_poll = true;
            (
                st.active_service.clone(),
                st.track_id.clone(),
                target_us,
                delta_us,
            )
        };
        self.emit_groups(SIG_MEDIA, 0);
        arm_qt_timer(TIMER_IGNORE_POS, 700, true);
        thread::spawn(move || {
            if let (Ok(c_srv), Ok(c_tid)) = (CString::new(srv), CString::new(tid)) {
                unsafe {
                    qt_mpris_seek(c_srv.as_ptr(), c_tid.as_ptr(), target_us, delta_us);
                }
            }
        });
    }
}

impl DynaisState {
    fn media_snapshot_tuple(
        &self,
    ) -> (
        String,
        bool,
        bool,
        String,
        String,
        String,
        String,
        i32,
        i32,
        String,
    ) {
        (
            self.active_service.clone(),
            self.has_media,
            self.is_playing,
            self.track_title.clone(),
            self.track_artist.clone(),
            self.player_icon_url.clone(),
            self.track_id.clone(),
            self.track_len_sec,
            self.track_pos_sec,
            self.primary_task_key.clone(),
        )
    }

    fn apply_selected_player_inner(&mut self) -> Option<MediaArtRequest> {
        if self.all_players.is_empty() {
            return None;
        }
        self.primary_player_idx %= self.all_players.len();
        let sel = self.all_players[self.primary_player_idx].clone();
        let art_changed = !self.has_media
            || sel.service != self.active_service
            || sel.art_url != self.raw_art_url
            || sel.track_id != self.track_id
            || sel.title != self.track_title
            || sel.artist != self.track_artist
            || (sel.art_url.is_empty() && sel.icon_url != self.player_icon_url);

        self.active_service = sel.service.clone();
        self.selected_service = sel.service;
        self.has_media = true;
        self.is_playing = sel.playing;
        self.track_title = sel.title;
        self.track_artist = sel.artist;
        self.player_icon_url = sel.icon_url.clone();
        self.track_id = sel.track_id;
        if !self.ignoring_pos_poll && sel.pos_fetched {
            self.track_len_sec = sel.len_sec;
            self.track_pos_sec = sel.pos_sec;
        } else if !self.ignoring_pos_poll {
            self.track_len_sec = sel.len_sec;
        }

        if art_changed {
            self.raw_art_url = sel.art_url.clone();
            self.media_art_generation = self.media_art_generation.wrapping_add(1);
            Some(MediaArtRequest {
                generation: self.media_art_generation,
                art_url: sel.art_url,
                fallback_icon: sel.icon_url,
                accent_hex: self.cfg.active_palette()[1].to_owned(),
            })
        } else {
            None
        }
    }

    pub(super) fn update_secondary_bubble_info(&mut self) {
        if !self.has_activity() && (!self.has_media || self.all_players.len() <= 1) {
            self.task_queue = vec!["clock".to_string()];
            if let Some(p) = self.all_players.first() {
                self.task_queue.push(p.service.clone());
            }
            self.primary_task_key = "clock".to_string();
            self.secondary_tasks.clear();
            self.expanded_back_tasks.clear();
            self.secondary_icon_url.clear();
            self.secondary_is_clock = false;
            return;
        }

        let mut valid_keys = vec!["clock".to_string()];
        for p in &self.all_players {
            valid_keys.push(p.service.clone());
        }

        valid_keys.extend(self.progress_tasks.iter().map(|task| task.key.clone()));
        valid_keys.extend(self.timing.keys().map(String::from));

        let mut cleaned_q: Vec<String> = self
            .task_queue
            .iter()
            .filter(|k| valid_keys.contains(k))
            .cloned()
            .collect();
        for vk in &valid_keys {
            if !cleaned_q.contains(vk) {
                cleaned_q.push(vk.clone());
            }
        }
        if !valid_keys.contains(&self.primary_task_key) {
            self.primary_task_key = cleaned_q.first().cloned().unwrap_or_else(|| "clock".into());
        }
        cleaned_q.retain(|k| k != &self.primary_task_key);
        cleaned_q.insert(0, self.primary_task_key.clone());
        self.task_queue = cleaned_q.clone();

        let clock_label = if self.cfg.language.eq_ignore_ascii_case("tr") {
            "Saat"
        } else {
            "Clock"
        };

        let task_item = |k: &str| -> Option<Value> {
            if k == "clock" {
                Some(json!({
                    "key": "clock",
                    "iconUrl": "",
                    "isClock": true,
                    "label": clock_label,
                }))
            } else {
                if timing::KEYS.contains(&k) {
                    return Some(json!({"key":k,"kind":"timer","iconUrl":"","isClock":false,"label":self.tr.get(k).cloned().unwrap_or_default()}));
                }
                if let Some(task) = self.progress_tasks.iter().find(|t| t.key == k) {
                    return Some(
                        json!({"key": k, "kind":task.kind, "iconUrl":"", "isClock":false, "label":task.name}),
                    );
                }
                self.all_players.iter().find(|p| p.service == k).map(|p| {
                    json!({
                        "key": k,
                        "iconUrl": p.icon_url,
                        "isClock": false,
                        "label": p.title,
                    })
                })
            }
        };

        // Hide right-side task bubbles whenever the Media Player or Control Center is open;
        // queued tasks stay exclusively in the stacked cards / mouse wheel inside the media player.
        let tasks: Vec<Value> = if matches!(
            self.mode.as_str(),
            "media_expanded" | "control_center" | "slider"
        ) {
            Vec::new()
        } else {
            let visible_slice = if self.mode == "notification" {
                &cleaned_q[..]
            } else if cleaned_q.len() > 1 {
                &cleaned_q[1..]
            } else {
                &[]
            };
            visible_slice.iter().filter_map(|k| task_item(k)).collect()
        };
        self.secondary_icon_url = tasks
            .first()
            .and_then(|t| t.get("iconUrl"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        self.secondary_is_clock = tasks
            .first()
            .and_then(|t| t.get("isClock"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        self.secondary_tasks = tasks;

        let front_exp_key = if self.front_progress().is_some() || self.front_timer() {
            self.primary_task_key.clone()
        } else if self.expanded_show_clock {
            "clock".to_string()
        } else if !self.selected_service.is_empty() {
            self.selected_service.clone()
        } else if !self.active_service.is_empty() {
            self.active_service.clone()
        } else {
            cleaned_q[0].clone()
        };
        self.expanded_back_tasks = cleaned_q
            .iter()
            .filter(|&k| k != &front_exp_key)
            .filter_map(|k| task_item(k))
            .collect();
    }
}

pub(super) fn norm_title(title: &str) -> String {
    let lower = title.trim().to_lowercase();
    for suffix in [
        " - youtube",
        " | youtube",
        " – youtube",
        " - spotify",
        " - twitch",
        " - netflix",
    ] {
        if let Some(t) = lower.strip_suffix(suffix) {
            return t.trim_end().into();
        }
    }
    lower
}
pub(super) fn same_track(
    p: &MprisPlayer,
    srv: &str,
    owner: &str,
    id: &str,
    title: &str,
    artist: &str,
    len: i32,
) -> bool {
    if p.service == srv {
        return true;
    }
    // Aliases must be backed by the same unique D-Bus owner.
    !id.is_empty()
        && id != "/"
        && !id.ends_with("/NoTrack")
        && id == p.track_id
        && owner.starts_with(':')
        && owner == p.owner
        && !artist.is_empty()
        && p.artist == artist
        && len > 0
        && p.len_sec == len
        && !title.is_empty()
        && norm_title(title) == norm_title(&p.title)
}
