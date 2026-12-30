// Shared by single-source readers compiled directly in the guest crate.
// Read the canonical top-level version line at compile time. No manifest
// bytes or TOML parser need to be bundled with the WASM.
const SOURCE_VERSION: u32 = {
    let mut input = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/source.toml")).as_slice();
    loop {
        if let Some((b"version = ", mut digits)) = input.split_first_chunk() {
            let mut value = 0_u32;
            while let [digit @ b'0'..=b'9', tail @ ..] = digits {
                value = value * 10 + (*digit - b'0') as u32;
                digits = tail;
            }
            assert!(value > 0 && matches!(digits, [] | [b'\r' | b'\n', ..]));
            break value;
        }
        assert!(!matches!(input, [] | [b'[', ..]), "missing package version");
        while let [byte, tail @ ..] = input {
            input = tail;
            if *byte == b'\n' {
                break;
            }
        }
    }
};
