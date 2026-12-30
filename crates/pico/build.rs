//! Reads the headers of the Pico SDK. `CMake` starts cargo and says with which flags the SDK is compiled, so that both sides
//! see the same types.

use std::env;
use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    for name in ["PICO_CLANG_ARGS", "PICO_WRAPPERS"] {
        println!("cargo::rerun-if-env-changed={name}");
    }
    println!("cargo::rerun-if-changed=sdk.h");
    println!("cargo::rerun-if-changed=tusb_config.h");
    let flags = env::var("PICO_CLANG_ARGS")
        .map_err(|error| format!("PICO_CLANG_ARGS: {error}. CMake sets it, see CMakeLists.txt"))?;
    println!("cargo::rerun-if-changed={flags}");
    let flags = std::fs::read_to_string(flags)?;
    let out = PathBuf::from(env::var("OUT_DIR")?).join("sdk.rs");
    bindgen::Builder::default()
        .header("sdk.h")
        .clang_args(flags.lines().filter(|flag| !flag.is_empty()))
        .use_core()
        // Most of the SDK is inline functions. CMake compiles a real one for each.
        .wrap_static_fns(true)
        .wrap_static_fns_path(env::var("PICO_WRAPPERS")?)
        .allowlist_function("(adc|board|busy_wait|channel_config|clock|cyw43|dma|flash|get_rand|gpio|i2c|multicore|pico|pwm|spi|time|tud|tusb|uart|watchdog)_.*")
        .allowlist_function("(rom_reset_usb_boot|save_and_disable_interrupts|restore_interrupts)")
        .allowlist_type("(Board.*|pico_error_codes|dma_channel_transfer_size)")
        .allowlist_var("(cyw43_state|(CYW43|PICO_DEFAULT|FLASH)_.*)")
        .wrap_unsafe_ops(true)
        .derive_default(true)
        .default_enum_style(bindgen::EnumVariation::ModuleConsts)
        .layout_tests(false)
        .generate()?
        .write_to_file(out)?;
    Ok(())
}
