#[cfg(target_os = "linux")]
mod native {
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
        backend::{Backend, ObjectId},
        delegate_noop,
        globals::{GlobalListContents, registry_queue_init},
        protocol::{
            wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry,
            wl_surface::WlSurface,
        },
    };

    use wayland_protocols::ext::background_effect::v1::client::{
        ext_background_effect_manager_v1::{self, Capability, ExtBackgroundEffectManagerV1},
        ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
    };

    #[derive(Default)]
    struct State {
        blur_supported: bool,
    }

    impl Dispatch<WlRegistry, GlobalListContents> for State {
        fn event(
            _: &mut Self,
            _: &WlRegistry,
            _: wayland_client::protocol::wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<ExtBackgroundEffectManagerV1, ()> for State {
        fn event(
            state: &mut Self,
            _: &ExtBackgroundEffectManagerV1,
            event: ext_background_effect_manager_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let ext_background_effect_manager_v1::Event::Capabilities { flags } = event {
                state.blur_supported = match flags {
                    WEnum::Value(value) => value.contains(Capability::Blur),

                    WEnum::Unknown(value) => value & 1 != 0,
                };
            }
        }
    }

    delegate_noop!(State: ignore WlCompositor);
    delegate_noop!(State: ignore WlRegion);
    delegate_noop!(State: ignore ExtBackgroundEffectSurfaceV1);

    pub struct NativeBlur {
        connection: Connection,
        queue: EventQueue<State>,
        state: State,

        compositor: WlCompositor,
        manager: ExtBackgroundEffectManagerV1,
        effect: ExtBackgroundEffectSurfaceV1,

        previous: Vec<[i32; 4]>,
    }

    impl NativeBlur {
        pub fn new(frame: &eframe::Frame) -> Option<Self> {
            let display_handle = frame.display_handle().ok()?.as_raw();

            let window_handle = frame.window_handle().ok()?.as_raw();

            let RawDisplayHandle::Wayland(display) = display_handle else {
                return None;
            };

            let RawWindowHandle::Wayland(window) = window_handle else {
                return None;
            };

            let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };

            let connection = Connection::from_backend(backend);

            let surface_id = unsafe {
                ObjectId::from_ptr(WlSurface::interface(), window.surface.as_ptr().cast())
            }
            .ok()?;

            let surface = WlSurface::from_id(&connection, surface_id).ok()?;

            let (globals, mut queue) = registry_queue_init::<State>(&connection).ok()?;

            let handle = queue.handle();

            let compositor: WlCompositor = globals.bind(&handle, 1..=1, ()).ok()?;

            let manager: ExtBackgroundEffectManagerV1 = globals.bind(&handle, 1..=1, ()).ok()?;

            let mut state = State::default();

            queue.roundtrip(&mut state).ok()?;

            let effect = manager.get_background_effect(&surface, &handle, ());

            Some(Self {
                connection,
                queue,
                state,
                compositor,
                manager,
                effect,
                previous: Vec::new(),
            })
        }

        pub fn supported(&self) -> bool {
            self.state.blur_supported
        }

        pub fn update(&mut self, rectangles: &[[i32; 4]]) {
            let _ = self.queue.dispatch_pending(&mut self.state);

            if !self.state.blur_supported {
                return;
            }

            if self.previous == rectangles {
                return;
            }

            self.previous.clear();

            self.previous.extend_from_slice(rectangles);

            if rectangles.is_empty() {
                self.effect.set_blur_region(None);

                let _ = self.connection.flush();

                return;
            }

            let region = self.compositor.create_region(&self.queue.handle(), ());

            for &[x, y, width, height] in rectangles {
                if width > 0 && height > 0 {
                    region.add(x, y, width, height);
                }
            }

            self.effect.set_blur_region(Some(&region));

            region.destroy();

            let _ = self.connection.flush();
        }
    }

    impl Drop for NativeBlur {
        fn drop(&mut self) {
            self.effect.destroy();
            self.manager.destroy();

            let _ = self.connection.flush();
        }
    }
}

#[cfg(target_os = "linux")]
pub use native::NativeBlur;

#[cfg(not(target_os = "linux"))]
pub struct NativeBlur;

#[cfg(not(target_os = "linux"))]
impl NativeBlur {
    pub fn new(_: &eframe::Frame) -> Option<Self> {
        None
    }

    pub fn supported(&self) -> bool {
        false
    }

    pub fn update(&mut self, _: &[[i32; 4]]) {}
}
