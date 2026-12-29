fn main() -> std::io::Result<()> {
    println!("cargo::rerun-if-changed=../../proto");
    tonic_prost_build::configure()
        .emit_rerun_if_changed(false)
        .compile_protos(&["../../proto/twodue.proto"], &["../../proto"])
}
