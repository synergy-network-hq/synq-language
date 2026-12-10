//! Byte encoder for historical SynQ v1 artifacts. This module cannot execute code.

#[derive(Clone, Copy)]
#[repr(u8)]
pub(crate) enum OpCode {
    Push = 0x01,
    Pop = 0x02,
    Swap = 0x04,
    Add = 0x10,
    Sub = 0x11,
    Mul = 0x12,
    Div = 0x13,
    Eq = 0x20,
    Ne = 0x21,
    Lt = 0x22,
    Le = 0x23,
    Gt = 0x24,
    Ge = 0x25,
    Jump = 0x30,
    JumpIf = 0x31,
    Call = 0x32,
    Return = 0x33,
    Load = 0x40,
    Store = 0x41,
    LoadImm = 0x42,
    MLDSAVerify = 0x80,
    MLKEMKeyExchange = 0x81,
    FNDSAVerify = 0x82,
    SLHDSAVerify = 0x83,
    HQCKEM128KeyExchange = 0x84,
    HQCKEM192KeyExchange = 0x85,
    HQCKEM256KeyExchange = 0x86,
    Halt = 0xff,
}

pub(crate) struct Assembler {
    code: Vec<u8>,
    data: Vec<u8>,
}

impl Assembler {
    pub(crate) fn new() -> Self {
        Self {
            code: Vec::new(),
            data: Vec::new(),
        }
    }
    pub(crate) fn emit_op(&mut self, op: OpCode) {
        self.code.push(op as u8);
    }
    pub(crate) fn emit_u32(&mut self, value: u32) {
        self.code.extend_from_slice(&value.to_le_bytes());
    }
    pub(crate) fn emit_bytes(&mut self, bytes: &[u8]) {
        self.emit_u32(bytes.len() as u32);
        self.code.extend_from_slice(bytes);
    }
    pub(crate) fn code_len(&self) -> usize {
        self.code.len()
    }
    pub(crate) fn patch_u32(&mut self, position: usize, value: u32) -> Result<(), String> {
        let end = position
            .checked_add(4)
            .ok_or("Patch position out of bounds")?;
        let target = self
            .code
            .get_mut(position..end)
            .ok_or("Patch position out of bounds")?;
        target.copy_from_slice(&value.to_le_bytes());
        Ok(())
    }
    pub(crate) fn build(self) -> Vec<u8> {
        let mut bytecode = Vec::with_capacity(15 + self.code.len() + self.data.len());
        bytecode.extend_from_slice(&0x51564d00u32.to_le_bytes());
        bytecode.push(1);
        bytecode.extend_from_slice(&15u16.to_le_bytes());
        bytecode.extend_from_slice(&(self.code.len() as u32).to_le_bytes());
        bytecode.extend_from_slice(&(self.data.len() as u32).to_le_bytes());
        bytecode.extend_from_slice(&self.code);
        bytecode.extend_from_slice(&self.data);
        bytecode
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn historical_return_encoding_is_byte_stable() {
        let mut assembler = Assembler::new();
        assembler.emit_op(OpCode::Return);
        assert_eq!(
            assembler.build(),
            vec![0, 0x4d, 0x56, 0x51, 1, 15, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0x33]
        );
    }
}
