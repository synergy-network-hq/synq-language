use quantumvm::{Assembler, OpCode, QuantumVM, VMError};

#[cfg(feature = "pqc-aegis")]
use pqsynq::{DigitalSignature, Kem, KeyEncapsulation, Sign};

#[test]
fn test_basic_arithmetic() {
    let mut assembler = Assembler::new();
    assembler.emit_op(OpCode::Push);
    assembler.emit_i32(10);
    assembler.emit_op(OpCode::Push);
    assembler.emit_i32(20);
    assembler.emit_op(OpCode::Add);
    assembler.emit_op(OpCode::Halt);

    let bytecode = assembler.build();
    let mut vm = QuantumVM::new();
    vm.load_bytecode(&bytecode).unwrap();
    vm.execute().unwrap();

    let result = vm.stack.pop().unwrap().as_i32().unwrap();
    assert_eq!(result, 30);
}

#[test]
fn test_truncated_header_returns_error_instead_of_panicking() {
    let mut vm = QuantumVM::new();
    let err = vm
        .load_bytecode(&[0; 14])
        .expect_err("truncated header should be rejected");

    assert!(matches!(
        err,
        VMError::InvalidBytecode(message) if message.contains("Header too short")
    ));
}

#[cfg(feature = "pqc-aegis")]
#[test]
fn test_mldsa_verify() {
    let mut assembler = Assembler::new();

    // Generate real keypair and signature using pqsynq
    let signer = Sign::mldsa65();
    let (pk, sk) = signer.keygen().unwrap();
    let message = b"Hello, quantum world!";
    let signature = signer.sign(message, &sk).unwrap();

    // The VM pops arguments as: public_key, message, signature.
    // So we must push: signature, message, public_key.

    // Push signature
    assembler.emit_op(OpCode::LoadImm);
    assembler.emit_bytes(&signature);

    // Push message
    assembler.emit_op(OpCode::LoadImm);
    assembler.emit_bytes(message);

    // Push public key
    assembler.emit_op(OpCode::LoadImm);
    assembler.emit_bytes(&pk);

    // Verify signature
    assembler.emit_op(OpCode::MLDSAVerify);
    assembler.emit_op(OpCode::Halt);

    let bytecode = assembler.build();
    let mut vm = QuantumVM::new();
    vm.load_bytecode(&bytecode).unwrap();
    vm.execute().unwrap();

    let result = vm.stack.pop().unwrap().as_bool().unwrap();
    assert!(result);
}

#[cfg(feature = "pqc-aegis")]
#[test]
fn test_mlkem_decaps() {
    let mut assembler = Assembler::new();

    // Generate real keypair and encapsulate using pqsynq
    let kem = Kem::mlkem768();
    let (pk, sk) = kem.keygen().unwrap();
    let (ct, _ss1) = kem.encapsulate(&pk).unwrap();

    // The VM pops arguments as: private_key, ciphertext.
    // So we must push: ciphertext, private_key.

    // Push ciphertext
    assembler.emit_op(OpCode::LoadImm);
    assembler.emit_bytes(&ct);

    // Push private key
    assembler.emit_op(OpCode::LoadImm);
    assembler.emit_bytes(&sk);

    // Decapsulate
    assembler.emit_op(OpCode::MLKEMKeyExchange);
    assembler.emit_op(OpCode::Halt);

    let bytecode = assembler.build();
    let mut vm = QuantumVM::new();
    vm.load_bytecode(&bytecode).unwrap();
    vm.execute().unwrap();

    let shared_secret = vm.stack.pop().unwrap().as_bytes().unwrap().to_vec();
    assert_eq!(shared_secret.len(), 32); // ML-KEM-768 shared secret is 32 bytes
}

#[cfg(feature = "pqc-aegis")]
fn run_hqckem_decaps_test(opcode: OpCode, kem: Kem) {
    let mut assembler = Assembler::new();

    let (pk, sk) = kem.keygen().unwrap();
    let (ct, ss1) = kem.encapsulate(&pk).unwrap();

    // The VM pops arguments as: private_key, ciphertext.
    // So we must push: ciphertext, private_key.
    assembler.emit_op(OpCode::LoadImm);
    assembler.emit_bytes(&ct);
    assembler.emit_op(OpCode::LoadImm);
    assembler.emit_bytes(&sk);
    assembler.emit_op(opcode);
    assembler.emit_op(OpCode::Halt);

    let bytecode = assembler.build();
    let mut vm = QuantumVM::new();
    vm.load_bytecode(&bytecode).unwrap();
    vm.execute().unwrap();

    let ss2 = vm.stack.pop().unwrap().as_bytes().unwrap().to_vec();
    assert_eq!(ss1, ss2);
}

#[cfg(feature = "pqc-aegis")]
#[test]
fn test_hqckem128_decaps() {
    run_hqckem_decaps_test(OpCode::HQCKEM128KeyExchange, Kem::hqckem128());
}

#[cfg(feature = "pqc-aegis")]
#[test]
fn test_hqckem192_decaps() {
    run_hqckem_decaps_test(OpCode::HQCKEM192KeyExchange, Kem::hqckem192());
}

#[cfg(feature = "pqc-aegis")]
#[test]
fn test_hqckem256_decaps() {
    run_hqckem_decaps_test(OpCode::HQCKEM256KeyExchange, Kem::hqckem256());
}

#[test]
fn unknown_bytecode_version_is_rejected_before_execution() {
    let mut assembler = Assembler::new();
    assembler.emit_op(OpCode::Halt);
    let mut future = assembler.build();
    future[4] = 2;
    let mut vm = QuantumVM::new();
    assert!(
        matches!(vm.load_bytecode(&future), Err(VMError::InvalidBytecode(reason)) if reason.contains("version 2"))
    );
    assert_eq!(vm.consumed_gas(), 0);
    assert!(vm.stack.is_empty());
}

#[test]
fn insufficient_compute_budget_is_local_to_the_invocation() {
    let mut assembler = Assembler::new();
    assembler.emit_op(OpCode::Push);
    assembler.emit_i32(7);
    assembler.emit_op(OpCode::Halt);
    let program = assembler.build();

    let mut independent = QuantumVM::with_gas(3, 0);
    independent.load_bytecode(&program).unwrap();
    for _ in 0..2 {
        let mut limited = QuantumVM::with_gas(1, 0);
        limited.load_bytecode(&program).unwrap();
        assert!(matches!(limited.execute(), Err(VMError::OutOfGas(_))));
        assert_eq!(limited.consumed_gas(), 1);
        assert_eq!(limited.remaining_gas(), 0);
        assert_eq!(limited.consumed_pqc_gas(), 0);
        assert!(limited.stack.is_empty());
    }
    assert_eq!(independent.consumed_gas(), 0);
    independent.execute().unwrap();
    assert_eq!(independent.stack.last().unwrap().as_i32().unwrap(), 7);
    assert_eq!(independent.consumed_gas(), 3);
}
