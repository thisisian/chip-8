use std::{env, fs, sync::Arc, time::Instant};

use chip_8_lib::{Chip8, Input, Random, Screen, Sound, X_DIM};
use cpal::{
    Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use pixels::{Pixels, SurfaceTexture, wgpu::Color};
use rand_pcg::{Pcg64, rand_core::Rng, rand_core::SeedableRng};

use winit::{
    application::ApplicationHandler,
    event_loop::{ControlFlow, EventLoop},
    keyboard::PhysicalKey,
    window::Window,
};
use winit::{event::ElementState, keyboard::KeyCode};

use anyhow::Result;

struct App {
    screen: Option<AppScreen>,
    chip8: Chip8,
    last_ran: Option<Instant>,
    random: AppRandom,
    sound: AppSound,
    input: AppInput,
}

impl App {
    fn new(chip8: Chip8) -> Self {
        App {
            screen: None,
            chip8,
            last_ran: None,
            random: AppRandom::new(),
            sound: AppSound::new(),
            input: AppInput::default(),
        }
    }
}

struct AppScreen {
    window: Arc<Window>,
    pixels: Pixels<'static>,
}

impl Screen for AppScreen {
    fn set_pixel(&mut self, x: usize, y: usize, on: bool) -> bool {
        let idx = 4 * (x + y * X_DIM);
        let frame = self.pixels.frame_mut();
        let r = frame[idx];
        let was_on = r != 0;
        if on {
            frame[idx] = 255;
            frame[idx + 1] = 255;
            frame[idx + 2] = 255;
            frame[idx + 3] = 255;
        } else {
            frame[idx] = 0;
            frame[idx + 1] = 0;
            frame[idx + 2] = 0;
            frame[idx + 3] = 255;
        };
        was_on & !on
    }

    fn get_pixel(&self, x: usize, y: usize) -> bool {
        let idx = 4 * (x + y * X_DIM);
        let r = self.pixels.frame()[idx];
        r != 0
    }
}

#[derive(Default)]
struct AppInput {
    keys: [bool; 16],
    awaited_input: Option<u8>,
}

impl Input for AppInput {
    fn poll_key(&self, key: u8) -> bool {
        self.keys.get(key as usize).copied().unwrap_or(false)
    }

    fn await_input(&mut self) {
        self.awaited_input = None
    }

    fn check_input(&self) -> Option<u8> {
        self.awaited_input
    }
}

fn key_mapping(key: PhysicalKey) -> Option<u8> {
    match key {
        PhysicalKey::Code(KeyCode::Digit1) => Some(0x1),
        PhysicalKey::Code(KeyCode::Digit2) => Some(0x2),
        PhysicalKey::Code(KeyCode::Digit3) => Some(0x3),
        PhysicalKey::Code(KeyCode::Digit4) => Some(0xC),
        PhysicalKey::Code(KeyCode::KeyQ) => Some(0x4),
        PhysicalKey::Code(KeyCode::KeyW) => Some(0x5),
        PhysicalKey::Code(KeyCode::KeyE) => Some(0x6),
        PhysicalKey::Code(KeyCode::KeyR) => Some(0xD),
        PhysicalKey::Code(KeyCode::KeyA) => Some(0x7),
        PhysicalKey::Code(KeyCode::KeyS) => Some(0x8),
        PhysicalKey::Code(KeyCode::KeyD) => Some(0x9),
        PhysicalKey::Code(KeyCode::KeyF) => Some(0xE),
        PhysicalKey::Code(KeyCode::KeyZ) => Some(0xA),
        PhysicalKey::Code(KeyCode::KeyX) => Some(0x0),
        PhysicalKey::Code(KeyCode::KeyC) => Some(0xB),
        PhysicalKey::Code(KeyCode::KeyV) => Some(0xF),
        _ => None,
    }
}

struct AppSound {
    stream: Stream,
}
impl AppSound {
    fn new() -> Self {
        let host = cpal::default_host();
        let device = host.default_output_device().expect("no output device");
        let config = device.default_output_config().unwrap();

        let sample_rate = config.sample_rate() as f32;
        let mut sample_clock = 0f32;

        let stream = device
            .build_output_stream(
                &config.into(),
                move |data: &mut [f32], _| {
                    for sample in data.iter_mut() {
                        sample_clock = (sample_clock + 1.0) % sample_rate;
                        *sample = (sample_clock * 110.0 * 2.0 * std::f32::consts::PI / sample_rate)
                            .sin()
                            .signum()
                            * 0.3;
                    }
                },
                |err| eprintln!("Error: {}", err),
                None,
            )
            .unwrap();
        AppSound { stream }
    }
}

impl Sound for AppSound {
    fn start(&mut self) {
        self.stream.play().unwrap()
    }

    fn stop(&mut self) {
        self.stream.pause().unwrap()
    }
}
struct AppRandom {
    rng: Pcg64,
}

impl AppRandom {
    fn new() -> Self {
        AppRandom {
            rng: Pcg64::seed_from_u64(1234),
        }
    }
}

impl Random for AppRandom {
    fn get(&mut self) -> u8 {
        self.rng.next_u64() as u8
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let window_attributes =
            Window::default_attributes().with_inner_size(winit::dpi::LogicalSize::new(800, 600));

        let window = Arc::new(event_loop.create_window(window_attributes).unwrap());
        let window_size = window.as_ref().inner_size();
        let surface_texture =
            SurfaceTexture::new(window_size.width, window_size.height, window.clone());

        let mut pixels: Pixels<'static> = Pixels::new(64, 32, surface_texture).unwrap();
        pixels.clear_color(Color::BLACK);

        let screen = AppScreen { window, pixels };
        self.screen = Some(screen);
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        match event {
            winit::event::WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            winit::event::WindowEvent::KeyboardInput {
                device_id: _,
                event,
                is_synthetic: _,
            } => {
                if let Some(key) = key_mapping(event.physical_key) {
                    let pressed = event.state == ElementState::Pressed;
                    self.input.keys[key as usize] = pressed;
                    if !pressed {
                        self.input.awaited_input = Some(key)
                    }
                } else {
                    if let PhysicalKey::Code(KeyCode::Escape) = event.physical_key {
                        event_loop.exit()
                    }
                }
                println!("event: {:?}", event);
            }
            winit::event::WindowEvent::RedrawRequested => {
                if let Some(screen) = &mut self.screen
                    && let Err(err) = screen.pixels.render() {
                        eprintln!("pixels.render() failed: {err}");
                        event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn new_events(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        cause: winit::event::StartCause,
    ) {
        let _ = (event_loop, cause);
    }

    fn user_event(&mut self, event_loop: &winit::event_loop::ActiveEventLoop, event: ()) {
        let _ = (event_loop, event);
    }

    fn device_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        let _ = (event_loop, device_id, event);
    }

    fn about_to_wait(&mut self, _event_loop: &winit::event_loop::ActiveEventLoop) {
        let now = Instant::now();

        if let Some(last) = self.last_ran {
            let dt = (now - last).as_micros() as usize;
            self.chip8
                .tick(
                    dt,
                    &mut self.input,
                    self.screen.as_mut().unwrap(),
                    &mut self.sound,
                    &mut self.random,
                )
                .unwrap();
        }
        self.last_ran = Some(now);

        self.screen.as_ref().unwrap().window.request_redraw();
    }

    fn suspended(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let _ = event_loop;
    }

    fn exiting(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let _ = event_loop;
    }

    fn memory_warning(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let _ = event_loop;
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e:?}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    let mut chip8 = Chip8::default();
    if let Some(path) = args.get(1) {
        let bytes = fs::read(path)?;
        chip8.load_program(&bytes).unwrap(); // TODO: ERROR HANDLE!
    }

    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(chip8);
    event_loop.run_app(&mut app)?;
    Ok(())
}
