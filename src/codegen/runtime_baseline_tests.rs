//! Emitted-C fingerprints pin mechanical runtime moves independently of AST lowering.
use super::*;
use crate::codegen::runtime_channels::emit_unicode_channel_runtime;

fn check(name: &str, text: String, expected: (usize, u64)) {
    let hash = text.bytes().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    let actual = (text.len(), hash);
    assert_eq!(actual, expected, "runtime changed: {name}");
}

#[test]
fn emitted_runtime_is_preserved_during_module_extraction() {
    for (name, width, expected) in [
        ("numeric_i8", IntWidth::I8, (13581, 5915736986179397262)),
        ("numeric_i16", IntWidth::I16, (13595, 873047928805871864)),
        ("numeric_i32", IntWidth::I32, (13595, 8413506848597602548)),
        ("numeric_i64", IntWidth::I64, (13595, 7481158201770669998)),
    ] {
        let mut out = String::new();
        emit_numeric_runtime(&mut out, width);
        check(name, out, expected);
    }
    for (name, emit, expected) in [
        (
            "math",
            emit_math_runtime as fn(&mut String),
            (2633, 17476805722111827886),
        ),
        ("bits", emit_bit_runtime, (13742, 8733352867229045003)),
        (
            "wrapping",
            emit_wrapping_runtime,
            (5189, 8911661964758347495),
        ),
        (
            "vector_declarations",
            emit_vector_declarations,
            (157, 1528716072906751362),
        ),
        (
            "thread_local",
            emit_thread_local_support,
            (117, 6283845116930409541),
        ),
        // Aligned single-allocation growth chunks and direct geometric sizing.
        ("memory", emit_memory_runtime, (11594, 9460610534426914137)),
        (
            "unicode_channels",
            emit_unicode_channel_runtime,
            (14909, 7446726954517097663),
        ),
    ] {
        let mut out = String::new();
        emit(&mut out);
        check(name, out, expected);
    }
    for (name, lengths, expected) in [
        ("vectors_basic", false, (2723, 5695473410570291782)),
        // Stable norm/normalization update; basic arithmetic is unchanged.
        ("vectors_full", true, (4559, 6183732895470211121)),
    ] {
        let mut out = String::new();
        emit_vector_runtime(&mut out, lengths);
        check(name, out, expected);
    }
    for (name, window, expected) in [
        // Optional Win32 damage tracking; headless builds compile out the bookkeeping.
        ("canvas", false, (17312, 13597799554250150080)),
        ("canvas_window", true, (27597, 12546334669014510229)),
    ] {
        let mut out = String::new();
        emit_visual_runtime(&mut out, window);
        check(name, out, expected);
    }
    for (name, target, expected) in [
        (
            "time_desktop",
            CTarget::Desktop,
            // Updated for the checked elapsed subtraction, not the mechanical move.
            (1750, 17638763009988160768),
        ),
        // Intentional deadline recheck and finite tick chunks; see the simulated
        // tick-phase/boundary regression test in tests/time_model.rs.
        (
            "time_esp_idf",
            CTarget::EspIdf,
            (1198, 13385895763062413572),
        ),
    ] {
        let mut out = String::new();
        emit_time_runtime(&mut out, target);
        check(name, out, expected);
    }
    for (name, target, expected) in [
        (
            "interrupt_desktop",
            CTarget::Desktop,
            // Interrupt leases and interruptible host sleeps are intentional runtime changes.
            (5644, 1742965619981697340),
        ),
        (
            "interrupt_esp_idf",
            CTarget::EspIdf,
            (6391, 4291260547815276522),
        ),
    ] {
        let mut out = String::new();
        emit_interrupt_runtime(&mut out, target);
        check(name, out, expected);
    }
    for (name, target, task, expected) in [
        (
            "task_desktop",
            CTarget::Desktop,
            true,
            (9309, 17431657287433195303),
        ),
        (
            "task_esp_idf",
            CTarget::EspIdf,
            true,
            (6431, 11899701143765331528),
        ),
        (
            "channel_desktop",
            CTarget::Desktop,
            false,
            (13888, 469325525742691058),
        ),
        (
            "channel_esp_idf",
            CTarget::EspIdf,
            false,
            (8258, 8343300178291232860),
        ),
    ] {
        let mut out = String::new();
        let options = CodegenOptions {
            target,
            ..Default::default()
        };
        if task {
            emit_task_runtime(&mut out, options);
        } else {
            emit_channel_runtime(&mut out, options);
        }
        check(name, out, expected);
    }
}
