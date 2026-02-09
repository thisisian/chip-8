use std::env;
use std::ffi::os_str::Display;
use std::fs;
use std::path::{Path, PathBuf};

use chip_8_lib::Chip8;
use chip_8_lib::Delay;
use chip_8_lib::ExecutionResult;
use chip_8_lib::InputRead;
use chip_8_lib::Random;
use chip_8_lib::Sound;
use chip_8_lib::X_DIM;
use chip_8_lib::Y_DIM;

#[cfg(test)]
extern crate std;

fn download_file(url: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let filename = url.rsplit('/').next().unwrap();
    let path = env::temp_dir().join(filename);
    if path.exists() {
        return Ok(fs::read(&path).unwrap());
    }
    print!("Downloading {} to {}...", url, path.display());
    let response = reqwest::blocking::get(url)?;
    let bytes = response.bytes()?;
    std::fs::write(&path, bytes)?;
    println!(" done");
    Ok(fs::read(&path).unwrap())
}

struct NullInput;

impl NullInput {
    fn new() -> Self {
        NullInput
    }
}

impl InputRead for NullInput {
    fn poll_key(&self, key: usize) -> bool {
        false
    }

    fn wait_for_input(&self) -> usize {
        0
    }
}

struct TestDisplay {
    data: [bool; X_DIM * Y_DIM],
}

impl TestDisplay {
    fn new() -> Self {
        TestDisplay {
            data: [false; X_DIM * Y_DIM],
        }
    }
}

impl std::fmt::Display for TestDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for y in 0..Y_DIM {
            for x in 0..X_DIM {
                let px = self.data[x + y * X_DIM];
                write!(f, "{}", if px { "█" } else { " " })?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

impl chip_8_lib::Display for TestDisplay {
    fn set_pixel(&mut self, x: usize, y: usize, on: bool) -> bool {
        let i = *self.data.get(x + y * X_DIM).unwrap();
        let j = i ^ on;
        *self.data.get_mut(x + y * X_DIM).unwrap() = j;
        i & !j
    }

    fn get_pixel(&self, x: usize, y: usize) -> bool {
        *self.data.get(x + y * X_DIM).unwrap()
    }
}

struct TestDelay;

impl TestDelay {
    fn new() -> Self {
        TestDelay
    }
}

impl Delay for TestDelay {
    fn put(&mut self, x: u8) -> () {}

    fn get(&self) -> u8 {
        0
    }
}

struct TestSound;

impl TestSound {
    fn new() -> Self {
        TestSound
    }
}

impl Sound for TestSound {
    fn play(&mut self, t: usize) -> () {}
}

struct TestRandom;

impl TestRandom {
    fn new() -> Self {
        TestRandom
    }
}

impl Random for TestRandom {
    fn get(&mut self) -> u8 {
        42
    }
}

fn run_test_rom(url: &str) {
    let bytes = download_file(url).unwrap();
    let mut c8 = Chip8::new();
    c8.load_program(&bytes).unwrap();
    let mut input = NullInput::new();
    let mut display = TestDisplay::new();
    let mut delay = TestDelay::new();
    let mut sound = TestSound::new();
    let mut random = TestRandom::new();
    for _ in 0..1000 {
        match c8.execute(
            &mut input,
            &mut display,
            &mut delay,
            &mut sound,
            &mut random,
        ) {
            Ok(ExecutionResult::Halt) => break,
            Err(e) => {
                println!("{}", display);
                println!("{:?}", e);
                println!("{:?}", c8);
                assert!(false);
            }
            _ => {}
        }
    }
    println!("{}", display)
}

#[test]
fn ibm() {
    run_test_rom("https://github.com/Timendus/chip8-test-suite/raw/main/bin/2-ibm-logo.ch8")
}

#[test]
fn chip8_splash() {
    run_test_rom("https://github.com/Timendus/chip8-test-suite/raw/main/bin/1-chip8-logo.ch8")
}
