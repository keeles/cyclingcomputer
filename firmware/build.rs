fn main() {
    // The ESP32-C6 memory layout and reset vectors come from esp-hal's linkall.x.
    // It has to be the last linker script, so keep this link arg last.
    println!("cargo:rustc-link-arg=-Tlinkall.x");
}
