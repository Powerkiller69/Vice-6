fn main() {
    println!("cargo:rustc-link-arg-cdylib=/DELAYLOAD:vice6-probe-delayed.dll");
    println!("cargo:rustc-link-lib=delayimp");
}
