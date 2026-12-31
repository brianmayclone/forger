//! A tiny default framebuffer keeps ES current. The game allocates its own
//! full-size colour and depth attachments independently of the window.
use khronos_egl as egl;

pub struct Scene {
    pub api: &'static egl::DynamicInstance,
    display: egl::Display,
    surface: Option<egl::Surface>,
    context: Option<egl::Context>,
}

impl Scene {
    pub fn start(
        api: &'static egl::DynamicInstance,
        display: egl::Display,
    ) -> Result<Self, String> {
        let start = |e| format!("EGL initialization: {e}");
        api.initialize(display).map_err(start)?;
        let mut scene = Self {
            api,
            display,
            surface: None,
            context: None,
        };
        api.bind_api(egl::OPENGL_ES_API).map_err(start)?;
        let config = api
            .choose_first_config(
                display,
                &[
                    egl::SURFACE_TYPE,
                    egl::PBUFFER_BIT,
                    egl::RENDERABLE_TYPE,
                    egl::OPENGL_ES3_BIT,
                    egl::RED_SIZE,
                    8,
                    egl::GREEN_SIZE,
                    8,
                    egl::BLUE_SIZE,
                    8,
                    egl::NONE,
                ],
            )
            .map_err(start)?
            .ok_or("no EGL ES3 pbuffer configuration")?;
        scene.surface = Some(
            api.create_pbuffer_surface(
                display,
                config,
                &[egl::WIDTH, 1, egl::HEIGHT, 1, egl::NONE],
            )
            .map_err(start)?,
        );
        scene.context = Some(
            api.create_context(
                display,
                config,
                None,
                &[egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE],
            )
            .map_err(start)?,
        );
        api.make_current(display, scene.surface, scene.surface, scene.context)
            .map_err(start)?;
        Ok(scene)
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        let api = self.api;
        if let Some(context) = self.context {
            let _ = api.make_current(self.display, None, None, None);
            let _ = api.destroy_context(self.display, context);
        }
        if let Some(surface) = self.surface {
            let _ = api.destroy_surface(self.display, surface);
        }
        let _ = api.terminate(self.display);
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires Mesa EGL 1.5 with the surfaceless platform"]
fn offscreen_es_three_can_draw_and_reopen() {
    // SAFETY: Mesa's surfaceless platform takes no display pointer.
    unsafe {
        let api = Box::leak(Box::new(
            egl::DynamicInstance::<egl::EGL1_5>::load_required_from_filename("libEGL.so.1")
                .unwrap(),
        ));
        for _ in 0..2 {
            let display = api
                .get_platform_display(0x31dd, egl::DEFAULT_DISPLAY, &[egl::ATTRIB_NONE])
                .unwrap();
            let _scene = Scene::start(api, display).unwrap();
            let clear_color: extern "system" fn(f32, f32, f32, f32) =
                std::mem::transmute(api.get_proc_address("glClearColor").unwrap());
            let clear: extern "system" fn(u32) =
                std::mem::transmute(api.get_proc_address("glClear").unwrap());
            let read: extern "system" fn(i32, i32, i32, i32, u32, u32, *mut u8) =
                std::mem::transmute(api.get_proc_address("glReadPixels").unwrap());
            clear_color(1., 0., 0., 1.);
            clear(0x4000);
            let mut pixel = [0; 4];
            read(0, 0, 1, 1, 0x1908, 0x1401, pixel.as_mut_ptr());
            assert_eq!(pixel, [255, 0, 0, 255]);
        }
    }
}
