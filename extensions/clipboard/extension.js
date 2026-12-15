import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {
    Extension
} from 'resource:///org/gnome/shell/extensions/extension.js';

const TYPE = Meta.SelectionType.SELECTION_CLIPBOARD;

const MAX_TEXT = 128 * 1024;
const MAX_IMAGE = 8 * 1024 * 1024;

const DBUS_PATH = '/org/lucent/Clipboard';

const DBUS_XML = `
<node>
    <interface name="org.lucent.Clipboard">
        <method name="Restore">
            <arg type="s" name="id" direction="in"/>
            <arg type="b" name="success" direction="out"/>
        </method>
    </interface>
</node>
`;

const TEXT_TYPES = [
    'text/plain;charset=utf-8',
    'UTF8_STRING',
    'text/plain',
];

const IMAGE_TYPES = [
    'image/png',
    'image/jpeg',
    'image/webp',
];

const SENSITIVE_TYPES = [
    'x-kde-passwordmanagerhint',
    'application/x-keepassxc',
    'application/x-keepass',
    'application/x-secret',
    'application/x-sensitive',
    'application/x-password',
];

function readFile(file, cancellable) {
    return new Promise((resolve, reject) => {
        file.load_contents_async(
            cancellable,
            (source, result) => {
                try {
                    const [, bytes] =
                        source.load_contents_finish(result);

                    resolve(bytes);
                } catch (error) {
                    reject(error);
                }
            }
        );
    });
}

function writeFile(file, bytes, cancellable) {
    return new Promise((resolve, reject) => {
        file.replace_contents_bytes_async(
            new GLib.Bytes(bytes),
            null,
            false,
            Gio.FileCreateFlags.PRIVATE |
                Gio.FileCreateFlags.REPLACE_DESTINATION,
            cancellable,
            (source, result) => {
                try {
                    source.replace_contents_finish(result);
                    resolve();
                } catch (error) {
                    reject(error);
                }
            }
        );
    });
}

function makeDirectory(path) {
    GLib.mkdir_with_parents(path, 0o700);
}

export default class LucentClipboard extends Extension {
    enable() {
        this._enabled = true;
        this._generation = 0;
        this._timer = 0;
        this._capture = null;
        this._restore = null;
        this._ownedSource = null;

        this._root = GLib.build_filenamev([
            GLib.get_user_data_dir(),
            'lucent',
            'clipboard',
        ]);

        this._entries = GLib.build_filenamev([
            this._root,
            'entries',
        ]);

        makeDirectory(this._root);
        makeDirectory(this._entries);

        this._selection =
            global.display.get_selection();

        this._signal = this._selection.connect(
            'owner-changed',
            (_selection, type, owner) => {
                if (type !== TYPE)
                    return;

                this._ownerChanged(owner);
            }
        );

        this._sessionSignal =
            Main.sessionMode.connect(
                'updated',
                () => {
                    if (Main.sessionMode.isLocked)
                        this._cancelCapture();
                }
            );

        this._dbus =
            Gio.DBusExportedObject.wrapJSObject(
                DBUS_XML,
                this
            );

        this._dbus.export(
            Gio.DBus.session,
            DBUS_PATH
        );
    }

    disable() {
        this._enabled = false;

        this._cancelCapture();

        if (this._restore) {
            this._restore.cancel();
            this._restore = null;
        }

        if (this._signal) {
            this._selection.disconnect(
                this._signal
            );

            this._signal = 0;
        }

        if (this._sessionSignal) {
            Main.sessionMode.disconnect(
                this._sessionSignal
            );

            this._sessionSignal = 0;
        }

        if (this._dbus) {
            this._dbus.unexport();
            this._dbus = null;
        }

        this._ownedSource = null;
        this._selection = null;
    }

    _cancelCapture() {
        this._generation++;

        if (this._timer) {
            GLib.source_remove(this._timer);
            this._timer = 0;
        }

        if (this._capture) {
            this._capture.cancel();
            this._capture = null;
        }
    }

    _ownerChanged(owner) {
        this._cancelCapture();

        if (owner === this._ownedSource)
            return;

        this._ownedSource = null;

        if (!this._enabled ||
            !owner ||
            Main.sessionMode.isLocked)
            return;

        const generation = this._generation;

        this._timer = GLib.timeout_add(
            GLib.PRIORITY_DEFAULT,
            80,
            () => {
                this._timer = 0;

                this._captureSelection(generation)
                    .catch(error => {
                        if (this._enabled &&
                            generation === this._generation) {
                            console.error(
                                `Lucent Clipboard: ${error.message}`
                            );
                        }
                    });

                return GLib.SOURCE_REMOVE;
            }
        );
    }

    _valid(generation) {
        return this._enabled &&
            generation === this._generation &&
            !Main.sessionMode.isLocked;
    }

    _transfer(mime, limit, cancellable) {
        const stream =
            Gio.MemoryOutputStream.new_resizable();

        return new Promise((resolve, reject) => {
            this._selection.transfer_async(
                TYPE,
                mime,
                limit + 1,
                stream,
                cancellable,
                (selection, result) => {
                    try {
                        selection.transfer_finish(result);

                        stream.close(null);

                        const bytes =
                            stream.steal_as_bytes();

                        if (bytes.get_size() > limit) {
                            resolve(null);
                            return;
                        }

                        resolve(bytes.get_data());
                    } catch (error) {
                        reject(error);
                    }
                }
            );
        });
    }

    async _captureSelection(generation) {
        if (!this._valid(generation))
            return;

        const cancellable = new Gio.Cancellable();

        this._capture = cancellable;

        try {
            const mimeTypes =
                this._selection.get_mimetypes(TYPE) ?? [];

            if (mimeTypes.some(type =>
                SENSITIVE_TYPES.includes(
                    type.toLowerCase()
                )
            )) {
                return;
            }

            const imageMime =
                IMAGE_TYPES.find(type =>
                    mimeTypes.includes(type)
                );

            const textMime =
                TEXT_TYPES.find(type =>
                    mimeTypes.includes(type)
                );

            const mime = imageMime ?? textMime;

            if (!mime)
                return;

            const isImage = IMAGE_TYPES.includes(mime);

            let bytes = await this._transfer(
                mime,
                isImage ? MAX_IMAGE : MAX_TEXT,
                cancellable
            );

            if (!bytes ||
                !bytes.length ||
                !this._valid(generation))
                return;

            let extension;

            if (isImage) {
                extension = {
                    'image/png': 'png',
                    'image/jpeg': 'jpg',
                    'image/webp': 'webp',
                }[mime];
            } else {
                const text =
                    new TextDecoder('utf-8').decode(bytes);

                if (!text.trim() || text.includes('\0'))
                    return;

                bytes = new TextEncoder().encode(text);

                if (bytes.length > MAX_TEXT)
                    return;

                extension = 'txt';
            }

            const checksum = GLib.compute_checksum_for_bytes(
                GLib.ChecksumType.SHA256,
                new GLib.Bytes(bytes)
            );

            const id = `${checksum}.${extension}`;

            const file = Gio.File.new_for_path(
                GLib.build_filenamev([
                    this._entries,
                    id,
                ])
            );

            await writeFile(
                file,
                bytes,
                cancellable
            );

            if (!this._valid(generation))
                return;

            /*
             * History pruning runs in a short-lived
             * Rust helper, not inside GNOME Shell.
             */
            this._prune();
        } finally {
            if (this._capture === cancellable)
                this._capture = null;
        }
    }

    _prune() {
        try {
            const executable = GLib.build_filenamev([
                GLib.get_home_dir(),
                '.local',
                'bin',
                'lucent-clipboard-helper',
            ]);

            const child = Gio.Subprocess.new(
                [executable],
                Gio.SubprocessFlags.STDOUT_SILENCE |
                    Gio.SubprocessFlags.STDERR_SILENCE
            );

            child.wait_async(
                null,
                (process, result) => {
                    try {
                        process.wait_finish(result);
                    } catch {
                        // A failed prune must not interrupt GNOME.
                    }
                }
            );
        } catch (error) {
            console.error(
                `Lucent Clipboard prune: ${error.message}`
            );
        }
    }

    RestoreAsync([id], invocation) {
        this._restoreEntry(id)
            .then(success => {
                invocation.return_value(
                    new GLib.Variant('(b)', [success])
                );
            })
            .catch(error => {
                invocation.return_dbus_error(
                    'org.lucent.Clipboard.Error',
                    error.message
                );
            });
    }

    async _restoreEntry(id) {
        if (!this._enabled ||
            Main.sessionMode.isLocked)
            return false;

        if (!/^[a-f0-9]{64}\.(txt|png|jpg|webp)$/.test(id))
            return false;

        if (this._restore)
            this._restore.cancel();

        const cancellable = new Gio.Cancellable();

        this._restore = cancellable;

        try {
            const file = Gio.File.new_for_path(
                GLib.build_filenamev([
                    this._entries,
                    id,
                ])
            );

            const bytes = await readFile(
                file,
                cancellable
            );

            if (!this._enabled ||
                cancellable.is_cancelled() ||
                Main.sessionMode.isLocked)
                return false;

            const extension = id.split('.').pop();

            if (extension === 'txt') {
                if (bytes.length > MAX_TEXT)
                    return false;

                const text =
                    new TextDecoder('utf-8').decode(bytes);

                St.Clipboard.get_default().set_text(
                    St.ClipboardType.CLIPBOARD,
                    text
                );

                return true;
            }

            if (bytes.length > MAX_IMAGE)
                return false;

            const mime = {
                png: 'image/png',
                jpg: 'image/jpeg',
                webp: 'image/webp',
            }[extension];

            const source =
                Meta.SelectionSourceMemory.new(
                    mime,
                    new GLib.Bytes(bytes)
                );

            this._ownedSource = source;

            this._selection.set_owner(
                TYPE,
                source
            );

            return true;
        } finally {
            if (this._restore === cancellable)
                this._restore = null;
        }
    }
}