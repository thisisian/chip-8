#![no_std]

pub fn add(left: u64, right: u64) -> u64 {
    left + right
}

const PRGM_BASE: usize = 0x200;
const MEMORY_SIZE: usize = 4096;
pub const X_DIM: usize = 64;
pub const Y_DIM: usize = 32;
pub const DELAY_INTERVAL_US: usize = 16667; // 60Hz
pub const CLOCK_INTERVAL_US: usize = 1666; // 600Hz

const DIGITS: [u8; 80] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0, 0x20, 0x60, 0x20, 0x20, 0x70, 0xF0, 0x10, 0xF0, 0x80, 0xF0, 0xF0,
    0x10, 0xF0, 0x10, 0xF0, 0x90, 0x90, 0xF0, 0x10, 0x10, 0xF0, 0x80, 0xF0, 0x10, 0xF0, 0xF0, 0x80,
    0xF0, 0x90, 0xF0, 0xF0, 0x10, 0x20, 0x40, 0x40, 0xF0, 0x90, 0xF0, 0x90, 0xF0, 0xF0, 0x90, 0xF0,
    0x10, 0xF0, 0xF0, 0x90, 0xF0, 0x90, 0x90, 0xE0, 0x90, 0xE0, 0x90, 0xE0, 0xF0, 0x80, 0x80, 0x80,
    0xF0, 0xE0, 0x90, 0x90, 0x90, 0xE0, 0xF0, 0x80, 0xF0, 0x80, 0xF0, 0xF0, 0x80, 0xF0, 0x80, 0x80,
];

pub trait Sound {
    fn start(&mut self) -> ();
    fn stop(&mut self) -> ();
}

pub trait Random {
    fn get(&mut self) -> u8;
}
#[derive(Debug)]
pub struct Chip8 {
    stack_idx: usize,
    stack: [usize; 24],
    vs: [u8; 16],
    i: usize,
    memory: [u8; MEMORY_SIZE - PRGM_BASE],
    delay_timer: u8,
    sound_timer: u8,
    accumulator: usize,
    delay_accumulator: usize,
    drawing: bool,
    awaiting_input: bool,
}

fn map_addr(a: usize) -> usize {
    a - PRGM_BASE
}

impl Chip8 {
    pub fn new() -> Self {
        Chip8 {
            stack_idx: 0,
            stack: [0; 24],
            vs: [0; 16],
            i: 0,
            memory: [0; MEMORY_SIZE - PRGM_BASE],
            delay_timer: 0,
            sound_timer: 0,
            accumulator: 0,
            delay_accumulator: 0,
            drawing: false,
            awaiting_input: false,
        }
    }

    pub fn load_program(&mut self, program: &[u8]) -> Result<(), &'static str> {
        if program.len() > self.memory.len() {
            Err("Program does not fit in memory")
        } else {
            self.memory[0..program.len()].copy_from_slice(program);
            Ok(())
        }
    }

    fn push_stack(&mut self) -> () {
        self.stack_idx += 1;
    }

    fn pop_stack(&mut self) -> Result<ExecutionResult, ExecutionError> {
        if self.stack_idx == 0 {
            Ok(ExecutionResult::Halt)
        } else {
            self.stack_idx -= 1;
            Ok(ExecutionResult::Continue)
        }
    }

    fn i(&self) -> Result<usize, ExecutionError> {
        Ok(self.i)
    }

    fn i_mut(&mut self) -> Result<&mut usize, ExecutionError> {
        Ok(&mut self.i)
    }

    fn v(&self, x: usize) -> Result<u8, ExecutionError> {
        self.vs
            .get(x)
            .copied()
            .ok_or(ExecutionError::InvalidRegister)
    }

    fn v_mut(&mut self, x: usize) -> Result<&mut u8, ExecutionError> {
        self.vs.get_mut(x).ok_or(ExecutionError::InvalidRegister)
    }

    fn pc(&self) -> Result<usize, ExecutionError> {
        self.stack
            .get(self.stack_idx)
            .copied()
            .ok_or(ExecutionError::StackOverflow)
    }

    fn pc_mut(&mut self) -> Result<&mut usize, ExecutionError> {
        self.stack
            .get_mut(self.stack_idx)
            .ok_or(ExecutionError::StackOverflow)
    }

    pub fn tick(
        &mut self,
        dt: usize, // in microseconds?
        input: &mut dyn Input,
        display: &mut dyn Screen,
        sound: &mut dyn Sound,
        random: &mut dyn Random,
    ) -> Result<(), ExecutionError> {
        self.delay_accumulator += dt;
        self.accumulator += dt;

        while self.delay_accumulator > DELAY_INTERVAL_US {
            self.delay_accumulator -= DELAY_INTERVAL_US;
            self.delay_timer = self.delay_timer.saturating_sub(1);
            self.sound_timer = self.delay_timer.saturating_sub(1);
            if self.sound_timer <= 1 {
                sound.stop();
            }
            self.drawing = false;
        }

        while self.accumulator > CLOCK_INTERVAL_US {
            self.accumulator -= CLOCK_INTERVAL_US;
            if !self.drawing {
                self.execute(input, display, sound, random)?;
            }
        }
        Ok(())
    }

    pub fn execute(
        &mut self,
        input: &mut dyn Input,
        display: &mut dyn Screen,
        sound: &mut dyn Sound,
        random: &mut dyn Random,
    ) -> Result<ExecutionResult, ExecutionError> {
        use ExecutionError::*;
        use ExecutionResult::*;
        use Opcode::*;
        let pc = self.pc()?;
        let b0 = self.memory.get(pc).ok_or(InvalidProgramCounter)?;
        let b1 = self.memory.get(pc + 1).ok_or(InvalidProgramCounter)?;
        let instruction = Opcode::parse(*b0, *b1).map_err(|_| InvalidOpcode)?;
        match instruction {
            _0NNN() => {
                // Execute machine language subroutine at address NNN
                // Unimplemented
            }
            _00E0 => {
                // Clear the screen
                display.clear();
                *self.pc_mut()? += 2;
            }
            _00EE => {
                // Return from a subroutine
                if matches!(self.pop_stack()?, Halt) {
                    return Ok(Halt);
                }
                *self.pc_mut()? += 2;
            }
            _1NNN(addr) => {
                // Jump to address NNN
                *self.pc_mut()? = map_addr(addr);
            }
            _2NNN(addr) => {
                // Execute subroutine starting at address NNN
                self.push_stack();
                *self.pc_mut()? = map_addr(addr);
            }
            _3XNN(x, nn) => {
                // Skip the following instruction if the value of register VX equals NN
                if self.v(x)? == nn {
                    *self.pc_mut()? += 4;
                } else {
                    *self.pc_mut()? += 2;
                }
            }
            _4XNN(x, nn) => {
                // Skip the following instruction if the value of register VX is not equal to NN
                if self.v(x)? != nn {
                    *self.pc_mut()? += 4;
                } else {
                    *self.pc_mut()? += 2;
                }
            }
            _5XY0(x, y) => {
                // Skip the following instruction if the value of register VX is equal to the value of register VY
                if self.v(x)? == self.v(y)? {
                    *self.pc_mut()? += 4;
                } else {
                    *self.pc_mut()? += 2;
                }
            }
            _6XNN(x, nn) => {
                // Store number NN in register VX
                *self.v_mut(x)? = nn;
                *self.pc_mut()? += 2;
            }
            _7XNN(x, nn) => {
                // Add the value NN to register VX
                *self.v_mut(x)? = self.v(x)?.overflowing_add(nn).0;
                *self.pc_mut()? += 2;
            }
            _8XY0(x, y) => {
                // Store the value of register VY in register VX
                *self.v_mut(x)? = self.v(y)?;
                *self.pc_mut()? += 2;
            }
            _8XY1(x, y) => {
                // Set VX to VX OR VY
                *self.v_mut(x)? = self.v(x)? | self.v(y)?;
                *self.v_mut(0xF)? = 0; // to pass quirk tests?
                *self.pc_mut()? += 2;
            }
            _8XY2(x, y) => {
                // Set VX to VX AND VY
                *self.v_mut(x)? = self.v(x)? & self.v(y)?;
                *self.v_mut(0xF)? = 0; // to pass quirk tests?
                *self.pc_mut()? += 2;
            }
            _8XY3(x, y) => {
                // Set VX to VX XOR VY
                *self.v_mut(x)? = self.v(x)? ^ self.v(y)?;
                *self.v_mut(0xF)? = 0; // to pass quirk tests?
                *self.pc_mut()? += 2;
            }
            _8XY4(x, y) => {
                // Add the value of register VY to register VX Set VF to 01 if a carry occurs Set VF to 00 if a carry does not occur
                let (result, carry) = (self.v(y)?).overflowing_add(self.v(x)?);
                *self.v_mut(x)? = result;
                *self.v_mut(0xF)? = carry as u8;
                *self.pc_mut()? += 2;
            }
            _8XY5(x, y) => {
                // Subtract the value of register VY from register VX Set VF to 00 if a borrow occurs Set VF to 01 if a borrow does not occur
                let (result, carry) = (self.v(x)?).overflowing_sub(self.v(y)?);
                *self.v_mut(x)? = result;
                *self.v_mut(0xF)? = !carry as u8;
                *self.pc_mut()? += 2;
            }
            _8XY6(x, y) => {
                // Store the value of register VY shifted right one bit in register VX¹ Set register VF to the least significant bit prior to the shift VY is unchanged
                let vf = self.v(y)? & 1;
                *self.v_mut(x)? = self.v(y)? >> 1;
                *self.v_mut(0xF)? = vf;
                *self.pc_mut()? += 2;
            }
            _8XY7(x, y) => {
                // Set register VX to the value of VY minus VX Set VF to 00 if a borrow occurs Set VF to 01 if a borrow does not occur
                let (result, carry) = (self.v(y)?).overflowing_sub(self.v(x)?);
                *self.v_mut(x)? = result;
                *self.v_mut(0xF)? = !carry as u8;
                *self.pc_mut()? += 2;
            }
            _8XYE(x, y) => {
                // Store the value of register VY shifted left one bit in register VX¹ Set register VF to the most significant bit prior to the shift VY is unchanged
                let vf = (self.v(y)? & 0x80 > 0) as u8;
                *self.v_mut(x)? = self.v(y)? << 1;
                *self.v_mut(0xF)? = vf;
                *self.pc_mut()? += 2;
            }
            _9XY0(x, y) => {
                // Skip the following instruction if the value of register VX is not equal to the value of register VY
                if self.v(x)? != self.v(y)? {
                    *self.pc_mut()? += 4;
                } else {
                    *self.pc_mut()? += 2;
                }
            }
            _ANNN(addr) => {
                // Store memory address NNN in register I
                *self.i_mut()? = addr;
                *self.pc_mut()? += 2;
            }
            _BNNN(addr) => {
                // Jump to address NNN + V0
                *self.pc_mut()? = map_addr(addr) + self.v(0)? as usize;
            }
            _CXNN(x, nn) => {
                let random_number = random.get();
                *self.v_mut(x)? = random_number & nn;
                *self.pc_mut()? += 2;
            }
            _DXYN(x, y, n) => {
                // Draw a sprite at position VX, VY with N bytes of sprite data starting at the address stored in I Set VF to 01 if any set pixels are changed to unset, and 00 otherwise
                let address = self.i()?;
                let data = if address < 0x200 {
                    // drawing a digit
                    DIGITS.get(address..address + n).ok_or(OutOfBoundsAccess)?
                } else {
                    let addr = map_addr(address);
                    self.memory.get(addr..addr + n).ok_or(OutOfBoundsAccess)?
                };
                let unset = display.draw_sprite(self.v(x)? as usize, self.v(y)? as usize, data);
                *self.v_mut(0xF)? = unset as u8;
                self.drawing = true;
                *self.pc_mut()? += 2;
            }
            _EX9E(x) => {
                // Skip the following instruction if the key corresponding to the hex value currently stored in register VX is pressed
                if input.poll_key(self.v(x)?) {
                    *self.pc_mut()? += 4;
                } else {
                    *self.pc_mut()? += 2;
                }
            }
            _EXA1(x) => {
                // Skip the following instruction if the key corresponding to the hex value currently stored in register VX is not pressed
                if !input.poll_key(self.v(x)?) {
                    *self.pc_mut()? += 4;
                } else {
                    *self.pc_mut()? += 2;
                }
            }
            _FX07(x) => {
                // Store the current value of the delay timer in register VX
                *self.v_mut(x)? = self.delay_timer;
                *self.pc_mut()? += 2;
            }
            _FX0A(x) => {
                // Wait for a keypress and store the result in register VX
                if !self.awaiting_input {
                    self.awaiting_input = true;
                    input.await_input();
                } else {
                    if let Some(key) = input.check_input() {
                        *self.v_mut(x)? = key as u8;
                        self.awaiting_input = false;
                        *self.pc_mut()? += 2;
                    }
                }
            }
            _FX15(x) => {
                // Set the delay timer to the value of register VX
                self.delay_timer = self.v(x)?;
                *self.pc_mut()? += 2;
            }
            _FX18(x) => {
                // Set the sound timer to the value of register VX
                let t = self.v(x)?;
                if t > 1 {
                    sound.start();
                }
                *self.pc_mut()? += 2;
            }
            _FX1E(x) => {
                // Add the value stored in register VX to register I
                *self.i_mut()? += self.v(x)? as usize;
                *self.pc_mut()? += 2;
            }
            _FX29(x) => {
                // Set I to the memory address of the sprite data corresponding to the hexadecimal digit stored in register VX
                *self.i_mut()? = 5 * self.v(x)? as usize;
                *self.pc_mut()? += 2;
            }
            _FX33(x) => {
                // Store the binary-coded decimal equivalent of the value stored in register VX at addresses I, I + 1, and I + 2
                let n = self.v(x)? as usize;
                let hundred = n / 100;
                let tens = (n - 100 * hundred) / 10;
                let ones = n - 100 * hundred - 10 * tens;
                let i = map_addr(self.i()?);
                *self.memory.get_mut(i).ok_or(OutOfBoundsAccess)? = hundred as u8;
                *self.memory.get_mut(i + 1).ok_or(OutOfBoundsAccess)? = tens as u8;
                *self.memory.get_mut(i + 2).ok_or(OutOfBoundsAccess)? = ones as u8;
                *self.pc_mut()? += 2;
            }
            _FX55(x) => {
                // Store the values of registers V0 to VX inclusive in memory starting at address I. I is set to I + X + 1 after operation
                let i = map_addr(self.i()?);
                for n in 0..=x as usize {
                    *self.memory.get_mut(i + n).ok_or(OutOfBoundsAccess)? = self.v(n)?
                }
                //*self.i_mut()? = i + x + 1; // quirk
                *self.pc_mut()? += 2;
            }
            _FX65(x) => {
                // Fill registers V0 to VX inclusive with the values stored in memory starting at address I
                // I is set to I + X + 1 after operation
                let i = self.i()?;
                if i < 0x200 {
                    for n in 0..=x as usize {
                        let idx = i + n;
                        let val = if idx == 0x1ff {
                            // Test rom is using this address to check system type
                            &0
                        } else {
                            DIGITS.get(idx).ok_or(OutOfBoundsAccess)?
                        };
                        *self.v_mut(n)? = *val;
                    }
                } else {
                    let i_mapped = map_addr(i);
                    for n in 0..=x as usize {
                        let val = self.memory.get(i_mapped + n).ok_or(OutOfBoundsAccess)?;
                        *self.v_mut(n)? = *val;
                    }
                }
                //*self.i_mut()? = i + x + 1;
                *self.pc_mut()? += 2;
            }
        }
        Ok(Continue)
    }
}

#[derive(Debug)]
pub enum ExecutionError {
    InvalidProgramCounter,
    InvalidStackPointer,
    InvalidRegister,
    InvalidOpcode,
    StackOverflow,
    OutOfBoundsAccess,
}

pub enum ExecutionResult {
    Halt,
    Continue,
}

pub trait Input {
    /// Return true if `key` is currently pressed
    fn poll_key(&self, key: u8) -> bool;

    /// Begin to wait for user to press a key
    fn await_input(&mut self) -> ();

    /// Return the first key pressed after `awaiting_input` call,
    /// or `None` if key is not yet pressed
    fn check_input(&self) -> Option<u8>;
}

pub trait Screen {
    // Return true if any pixels are unset
    fn set_pixel(&mut self, x: usize, y: usize, on: bool) -> bool;

    fn get_pixel(&self, x: usize, y: usize) -> bool;

    fn clear(&mut self) -> () {
        for x in 0..X_DIM {
            for y in 0..Y_DIM {
                self.set_pixel(x, y, false);
            }
        }
    }

    // Return true if any pixels are unset
    fn draw_sprite(&mut self, x: usize, y: usize, data: &[u8]) -> bool {
        // sprites are 8 pix wide
        let x_s = x % X_DIM;
        let y_s = y % Y_DIM;
        let mut cleared = false;
        for (row, pxs) in data.into_iter().enumerate() {
            for i in 0..8 {
                let x_coord = x_s + i;
                let y_coord = y_s + row;
                if x_coord < X_DIM && y_coord < Y_DIM {
                    let on = ((pxs >> (7 - i)) & 1) != 0;
                    let old_value = self.get_pixel(x_coord, y_coord);
                    cleared = cleared | self.set_pixel(x_coord, y_coord, on ^ old_value)
                }
            }
        }
        cleared
    }
}

enum Opcode {
    _0NNN(),                    // Execute machine language subroutine at address NNN
    _00E0,                      // Clear the screen
    _00EE,                      // Return from a subroutine
    _1NNN(usize),               // Jump to address NNN
    _2NNN(usize),               // Execute subroutine starting at address NNN
    _3XNN(usize, u8), // Skip the following instruction if the value of register VX equals NN
    _4XNN(usize, u8), // Skip the following instruction if the value of register VX is not equal to NN
    _5XY0(usize, usize), // Skip the following instruction if the value of register VX is equal to the value of register VY
    _6XNN(usize, u8),    // Store number NN in register VX
    _7XNN(usize, u8),    // Add the value NN to register VX
    _8XY0(usize, usize), // Store the value of register VY in register VX
    _8XY1(usize, usize), // Set VX to VX OR VY
    _8XY2(usize, usize), // Set VX to VX AND VY
    _8XY3(usize, usize), // Set VX to VX XOR VY
    _8XY4(usize, usize), // Add the value of register VY to register VX Set VF to 01 if a carry occurs Set VF to 00 if a carry does not occur
    _8XY5(usize, usize), // Subtract the value of register VY from register VX Set VF to 00 if a borrow occurs Set VF to 01 if a borrow does not occur
    _8XY6(usize, usize), // Store the value of register VY shifted right one bit in register VX¹ Set register VF to the least significant bit prior to the shift VY is unchanged
    _8XY7(usize, usize), // Set register VX to the value of VY minus VX Set VF to 00 if a borrow occurs Set VF to 01 if a borrow does not occur
    _8XYE(usize, usize), // Store the value of register VY shifted left one bit in register VX¹ Set register VF to the most significant bit prior to the shift VY is unchanged
    _9XY0(usize, usize), // Skip the following instruction if the value of register VX is not equal to the value of register VY
    _ANNN(usize),        // Store memory address NNN in register I
    _BNNN(usize),        // Jump to address NNN + V0
    _CXNN(usize, u8),    // Set VX to a random number with a mask of NN
    _DXYN(usize, usize, usize), // Draw a sprite at position VX, VY with N bytes of sprite data starting at the address stored in I Set VF to 01 if any set pixels are changed to unset, and 00 otherwise
    _EX9E(usize), // Skip the following instruction if the key corresponding to the hex value currently stored in register VX is pressed
    _EXA1(usize), // Skip the following instruction if the key corresponding to the hex value currently stored in register VX is not pressed
    _FX07(usize), // Store the current value of the delay timer in register VX
    _FX0A(usize), // Wait for a keypress and store the result in register VX
    _FX15(usize), // Set the delay timer to the value of register VX
    _FX18(usize), // Set the sound timer to the value of register VX
    _FX1E(usize), // Add the value stored in register VX to register I
    _FX29(usize), // Set I to the memory address of the sprite data corresponding to the hexadecimal digit stored in register VX
    _FX33(usize), // Store the binary-coded decimal equivalent of the value stored in register VX at addresses I, I + 1, and I + 2
    _FX55(usize), // Store the values of registers V0 to VX inclusive in memory starting at address I I is set to I + X + 1 after operation²
    _FX65(usize), // Fill registers V0 to VX inclusive with the values stored in memory starting at address I I is set to I + X + 1 after operation²
}

fn nnn(opcode: usize) -> usize {
    opcode & 0x0FFF
}

fn x(opcode: usize) -> usize {
    (opcode & 0x0F00) >> 8
}

fn y(opcode: usize) -> usize {
    (opcode & 0x00F0) >> 4
}

fn nn(opcode: usize) -> u8 {
    (opcode & 0x00FF) as u8
}

fn n(opcode: usize) -> usize {
    opcode & 0x000F
}

impl Opcode {
    fn parse(b0: u8, b1: u8) -> Result<Self, ()> {
        use Opcode::*;
        let opcode = ((b0 as usize) << 8) | b1 as usize;
        match opcode {
            0x00E0 => Ok(_00E0),
            0x00EE => Ok(_00EE),
            0x0000..=0x0FFF => Ok(_0NNN()),
            0x1000..=0x1FFF => Ok(_1NNN(nnn(opcode))),
            0x2000..=0x2FFF => Ok(_2NNN(nnn(opcode))),
            0x3000..=0x3FFF => Ok(_3XNN(x(opcode), nn(opcode))),
            0x4000..=0x4FFF => Ok(_4XNN(x(opcode), nn(opcode))),
            0x5000..=0x5FFF => Ok(_5XY0(x(opcode), y(opcode))),
            0x6000..=0x6FFF => Ok(_6XNN(x(opcode), nn(opcode))),
            0x7000..=0x7FFF => Ok(_7XNN(x(opcode), nn(opcode))),
            0x8000..=0x8FFF => {
                let code = opcode & 0x000F;
                match code {
                    0x0 => Ok(_8XY0(x(opcode), y(opcode))),
                    0x1 => Ok(_8XY1(x(opcode), y(opcode))),
                    0x2 => Ok(_8XY2(x(opcode), y(opcode))),
                    0x3 => Ok(_8XY3(x(opcode), y(opcode))),
                    0x4 => Ok(_8XY4(x(opcode), y(opcode))),
                    0x5 => Ok(_8XY5(x(opcode), y(opcode))),
                    0x6 => Ok(_8XY6(x(opcode), y(opcode))),
                    0x7 => Ok(_8XY7(x(opcode), y(opcode))),
                    0xE => Ok(_8XYE(x(opcode), y(opcode))),
                    _ => Err(()),
                }
            }
            0x9000..=0x9FFF => Ok(_9XY0(x(opcode), y(opcode))),
            0xA000..=0xAFFF => Ok(_ANNN(nnn(opcode))),
            0xB000..=0xBFFF => Ok(_BNNN(nnn(opcode))),
            0xC000..=0xCFFF => Ok(_CXNN(x(opcode), nn(opcode))),
            0xD000..=0xDFFF => Ok(_DXYN(x(opcode), y(opcode), n(opcode))),
            0xE000..=0xEFFF => {
                let code = opcode & 0x00FF;
                match code {
                    0x9E => Ok(_EX9E(x(opcode))),
                    0xA1 => Ok(_EXA1(x(opcode))),
                    _ => Err(()),
                }
            }
            0xF000..=0xFFFF => {
                let code = opcode & 0x00FF;
                match code {
                    0x07 => Ok(_FX07(x(opcode))),
                    0x0A => Ok(_FX0A(x(opcode))),
                    0x15 => Ok(_FX15(x(opcode))),
                    0x18 => Ok(_FX18(x(opcode))),
                    0x1E => Ok(_FX1E(x(opcode))),
                    0x29 => Ok(_FX29(x(opcode))),
                    0x33 => Ok(_FX33(x(opcode))),
                    0x55 => Ok(_FX55(x(opcode))),
                    0x65 => Ok(_FX65(x(opcode))),
                    _ => Err(()),
                }
            }
            _ => Err(()),
        }
    }
}
