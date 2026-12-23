import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

export default class DynaisBridgeExtension extends Extension {
    enable() {
        this._enabled = true;
        this._daemonActive = false;
        this._desktopSearch = false;
        this._showOsd = false;
        this._pointerId = 0;
        this._monitorId = 0;
        this._read = null;
        this._keyId = global.stage.connect('key-press-event', (_actor, event) => {
            if (!this._daemonActive || !this._desktopSearch || Main.overview.visible || Main.modalCount > 0 || Main.sessionMode.isLocked)
                return Clutter.EVENT_PROPAGATE;
            if (global.display.focus_window !== null)
                return Clutter.EVENT_PROPAGATE;
            const state = event.get_state();
            const mods = Clutter.ModifierType.CONTROL_MASK | Clutter.ModifierType.MOD1_MASK |
                Clutter.ModifierType.MOD4_MASK | Clutter.ModifierType.SUPER_MASK |
                Clutter.ModifierType.META_MASK;
            if ((state & mods) !== 0)
                return Clutter.EVENT_PROPAGATE;
            const key = event.get_key_unicode();
            const ch = typeof key === 'number' ? String.fromCodePoint(key) : key;
            if (!ch || ch.length === 0 || ch < ' ' || ch === '\x7f')
                return Clutter.EVENT_PROPAGATE;
            this._callDynais('onDesktopSearchTyped', new GLib.Variant('(s)', [ch]));
            return Clutter.EVENT_STOP;
        });

        this._config = Gio.File.new_for_path(GLib.build_filenamev([GLib.get_user_config_dir(), 'dynais', 'config.toml']));
        this._refreshConfig();
        try {
            this._configMonitor = this._config.get_parent().monitor_directory(Gio.FileMonitorFlags.WATCH_MOVES, null);
            this._monitorId = this._configMonitor.connect('changed', (_monitor, file, other) => {
                if (file?.equal(this._config) || other?.equal(this._config))
                    this._refreshConfig();
            });
        } catch (e) {
            console.warn(`DynaIS config monitor: ${e.message}`);
        }
        this._lastBriEmit = 0;
        this._lastBriPct = -1;
        this._injections = new InjectionManager();
        const osd = Main.osdWindowManager;
        if (osd && typeof osd.show === 'function') {
            const bridge = this;
            this._injections.overrideMethod(Object.getPrototypeOf(osd), 'show', original =>
                function (...args) {
                    if (!bridge._shouldSuppressOsd(...args.slice(1, 5)))
                        return original.apply(this, args);
                    return undefined;
                });
        }
        this._window = null;
        this._windowSignals = [];
        this._lastFullscreen = '';
        this._lastOutput = '';
        this._lastDesktop = null;
        this._inZone = false;
        this._layoutId = Main.layoutManager.connect('monitors-changed', () => this._syncFocusState());
        this._focusId = global.display.connect('notify::focus-window', () => this._watchFocus());
        this._fullscreenId = global.display.connect('in-fullscreen-changed', () => this._syncFocusState());
        this._busWatch = Gio.bus_watch_name(Gio.BusType.SESSION, 'org.dynais.Daemon',
            Gio.BusNameWatcherFlags.NONE, () => {
                this._daemonActive = true;
                this._lastFullscreen = '';
                this._lastOutput = '';
                this._lastDesktop = null;
                this._syncFocusState();
            }, () => {
                this._daemonActive = false;
                this._watchPointer(null);
            });
        this._watchFocus();
    }

    _shouldSuppressOsd(icon, _label, level, maxLevel) {
        if (!this._daemonActive || !this._showOsd)
            return false;
        let iconStr = '';
        if (icon) {
            try {
                if (typeof icon.get_names === 'function')
                    iconStr = icon.get_names().join(' ');
                else if (typeof icon.to_string === 'function')
                    iconStr = icon.to_string() ?? '';
                else
                    iconStr = String(icon);
            } catch (_) {}
        }
        const low = iconStr.toLowerCase();
        const isVol = low.includes('audio-volume')
            || low.includes('audio-speakers')
            || low.includes('audio-headphones');
        if (isVol)
            return true;
        const isBri = low.includes('display-brightness')
            || (low.includes('brightness') && !low.includes('keyboard'));
        if (isBri) {
            if (typeof level === 'number' && !Number.isNaN(level)) {
                const max = (typeof maxLevel === 'number' && maxLevel > 0) ? maxLevel : 1;
                const pct = Math.max(0, Math.min(100, Math.round((level / max) * 100)));
                const now = GLib.get_monotonic_time();
                if (pct !== this._lastBriPct || (now - this._lastBriEmit) > 50000) {
                    this._lastBriPct = pct;
                    this._lastBriEmit = now;
                    this._callDynais('onGnomeBrightnessChanged', new GLib.Variant('(i)', [pct]));
                }
            }
            return true;
        }
        return false;
    }

    _disconnectWindow() {
        for (const id of this._windowSignals) this._window.disconnect(id);
        this._windowSignals = [];
        this._window = null;
    }

    _watchFocus() {
        this._disconnectWindow();
        this._window = global.display.focus_window;
        if (this._window) {
            this._windowSignals.push(this._window.connect('unmanaged', () => {
                this._disconnectWindow();
                this._syncFocusState();
            }));
            for (const signal of ['notify::fullscreen', 'size-changed', 'position-changed']) {
                this._windowSignals.push(this._window.connect(signal, () => this._syncFocusState()));
            }
        }
        this._syncFocusState();
    }

    _watchPointer(monitor) {
        this._monitor = monitor;
        if (monitor && !this._pointerId) {
            this._pointerId = global.stage.connect('captured-event', (_stage, event) => {
                if (event.type() === Clutter.EventType.MOTION) {
                    const [x, y] = event.get_coords();
                    if (this._inside(x, y) !== this._inZone)
                        this._syncFocusState([x, y]);
                }
                return Clutter.EVENT_PROPAGATE;
            });
        } else if (!monitor && this._pointerId) {
            global.stage.disconnect(this._pointerId);
            this._pointerId = 0;
        }
    }

    _inside(x, y) {
        const m = this._monitor;
        return !!m && y >= m.y && y <= m.y + (this._inZone ? 88 : 40) &&
            Math.abs(x - m.x - m.width / 2) <= (this._inZone ? 185 : 120);
    }

    disable() {
        this._enabled = false;
        this._injections.clear();
        this._injections = null;
        this._read?.cancel();
        this._read = null;
        Main.layoutManager.disconnect(this._layoutId);
        this._daemonActive = false;
        this._disconnectWindow();
        global.display.disconnect(this._focusId);
        global.display.disconnect(this._fullscreenId);
        Gio.bus_unwatch_name(this._busWatch);
        if (this._keyId) global.stage.disconnect(this._keyId);
        this._watchPointer(null);
        if (this._monitorId)
            this._configMonitor.disconnect(this._monitorId);
        this._monitorId = 0;
        this._configMonitor?.cancel();
        this._keyId = 0;
        this._configMonitor = null;
        this._callDynais('setGnomeBridgeDisabled', new GLib.Variant('()', []));
    }

    _refreshConfig() {
        this._read?.cancel();
        const read = new Gio.Cancellable();
        this._read = read;
        this._config.load_contents_async(read, (file, result) => {
            try {
                const [, bytes] = file.load_contents_finish(result);
                if (!this._enabled || read !== this._read)
                    return;
                const text = new TextDecoder().decode(bytes);
                this._desktopSearch = text.match(/^desktop_type_search\s*=\s*(true|false)\b/m)?.[1] !== 'false';
                this._showOsd = text.match(/^show_osd\s*=\s*(true|false)\b/m)?.[1] !== 'false';
            } catch (e) {
                if (this._enabled && read === this._read && !read.is_cancelled()) {
                    // A fresh profile has no file yet. Match DynaisConfig defaults.
                    const missing = e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_FOUND) ?? false;
                    this._desktopSearch = missing;
                    this._showOsd = missing;
                }
            } finally {
                if (read === this._read)
                    this._read = null;
            }
        });
    }

    _syncFocusState(coords = null) {
        if (!this._enabled || !this._daemonActive)
            return;
        const win = this._window;
        const wmClass = win ? `${win.get_wm_class() ?? ''} ${win.get_gtk_application_id() ?? ''}` : '';
        if (wmClass.toLowerCase().includes('dynais')) {
            this._watchPointer(null);
            return;
        }
        const desktop = win === null;
        if (desktop !== this._lastDesktop) {
            this._lastDesktop = desktop;
            this._callDynais('setDesktopFocused', new GLib.Variant('(b)', [desktop]));
        }
        const monitor = win && win.get_monitor() >= 0 ? global.display.get_monitor_geometry(win.get_monitor()) : null;
        if (monitor) {
            const output = [monitor.x, monitor.y, monitor.width, monitor.height].join(',');
            if (output !== this._lastOutput) {
                this._lastOutput = output;
                this._callDynais('setFocusedOutput', new GLib.Variant('(sii)', [
                    '', Math.round(monitor.x + monitor.width / 2), Math.round(monitor.y + monitor.height / 2),
                ]));
            }
        }
        let isFs = win?.is_fullscreen() ?? false;
        if (!isFs && monitor && wmClass.toLowerCase().includes('gamescope')) {
            const frame = win.get_frame_rect();
            isFs = ['x', 'y', 'width', 'height'].every(key => Math.abs(frame[key] - monitor[key]) <= 2);
        }
        this._watchPointer(isFs ? monitor : null);
        const inZone = !!this._monitor && this._inside(...(coords ?? global.get_pointer()));
        this._inZone = inZone;
        const state = [isFs, wmClass, isFs ? String(win.get_stable_sequence()) : '', isFs ? win.get_pid() : 0, inZone];
        const key = JSON.stringify(state);
        if (key !== this._lastFullscreen) {
            this._lastFullscreen = key;
            this._callDynais('setGnomeFullscreenInfo', new GLib.Variant('(bssib)', state));
        }
    }

    _callDynais(method, params) {
        try {
            Gio.DBus.session.call(
                'org.dynais.Daemon',
                '/Dynais',
                'local.dynais.KWinDBusAdapter',
                method,
                params,
                null,
                Gio.DBusCallFlags.NO_AUTO_START,
                200,
                null,
                null
            );
        } catch (_e) {}
    }
}
