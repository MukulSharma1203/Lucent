import GLib from 'gi://GLib';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';

export default class LucentExtension extends Extension {
    enable() {
        this._windows = new Map();

        this._mapId = global.window_manager.connect_after(
            'map',
            (_manager, actor) => {
                const window = actor.meta_window;

                if (window?.get_title() === 'Lucent') {
                    this._trackWindow(window);
                }
            }
        );

        for (const actor of global.get_window_actors()) {
            const window = actor.meta_window;

            if (window?.get_title() === 'Lucent') {
                this._trackWindow(window);
            }
        }
    }

    _positionWindow(window) {
        const monitor = global.display.get_monitor_geometry(
            window.get_monitor()
        );

        const rect = window.get_frame_rect();

        const expandedHeight = 520 * (rect.width / 850);

        const x = Math.round(
            monitor.x + (monitor.width - rect.width) / 2
        );

        const y = Math.round(
            monitor.y + (monitor.height - expandedHeight) / 2
        );

        if (rect.x !== x || rect.y !== y) {
            window.move_frame(false, x, y);
        }
    }

    _focusWindow(window) {
        window.make_above();
        window.raise();
        window.activate(global.get_current_time());
    }

    _trackWindow(window) {
        if (this._windows.has(window))
            return;

        const sizeId = window.connect(
            'size-changed',
            () => this._positionWindow(window)
        );

        const unmanagedId = window.connect(
            'unmanaged',
            () => this._untrackWindow(window)
        );

        const signals = {
            sizeId,
            unmanagedId,
            focusId: 0
        };

        this._windows.set(window, signals);

        this._positionWindow(window);
        this._focusWindow(window);

        signals.focusId = GLib.idle_add(
            GLib.PRIORITY_DEFAULT_IDLE,
            () => {
                signals.focusId = 0;

                if (this._windows?.has(window)) {
                    this._focusWindow(window);
                }

                return GLib.SOURCE_REMOVE;
            }
        );
    }

    _untrackWindow(window) {
        const signals = this._windows.get(window);

        if (!signals)
            return;

        if (signals.focusId) {
            GLib.source_remove(signals.focusId);
            signals.focusId = 0;
        }

        window.disconnect(signals.sizeId);
        window.disconnect(signals.unmanagedId);

        this._windows.delete(window);
    }

    disable() {
        if (this._mapId) {
            global.window_manager.disconnect(this._mapId);
            this._mapId = null;
        }

        for (const window of this._windows.keys()) {
            this._untrackWindow(window);
        }

        this._windows.clear();
        this._windows = null;
    }
}