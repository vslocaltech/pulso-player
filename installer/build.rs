use flate2::Compression;
use flate2::write::GzEncoder;
use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let root_dir = manifest_dir.parent().unwrap();

    let candidates = [
        root_dir.join("target").join("release").join("reproductor.exe"),
        root_dir.join("Pulso.exe"),
    ];

    for c in &candidates {
        println!("cargo:rerun-if-changed={}", c.display());
    }

    let source_exe = candidates
        .iter()
        .find(|p| p.is_file())
        .cloned()
        .unwrap_or_else(|| {
            panic!(
                "No se encontró Pulso.exe ni target/release/reproductor.exe. \
                 Ejecutá primero `cargo build --release` en la carpeta raíz."
            )
        });

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let compressed_path = out_dir.join("pulso_payload.bin.gz");

    let mut input = File::open(&source_exe).expect("No se pudo abrir el ejecutable de Pulso");
    let raw_size = input.metadata().expect("Error leyendo metadata").len();

    let out_file = File::create(&compressed_path).expect("No se pudo crear el payload comprimido");
    let mut encoder = GzEncoder::new(out_file, Compression::best());
    io::copy(&mut input, &mut encoder).expect("Error comprimiendo Pulso.exe");
    let mut out_file = encoder.finish().expect("Error finalizando compresión gzip");
    out_file.flush().expect("Error en flush");

    let compressed_size = fs::metadata(&compressed_path).unwrap().len();

    let meta_rs = format!(
        "pub const PAYLOAD_RAW_BYTES: u64 = {raw_size};\n\
         pub const PAYLOAD_COMPRESSED_BYTES: u64 = {compressed_size};\n"
    );
    fs::write(out_dir.join("payload_meta.rs"), meta_rs).expect("Error escribiendo payload_meta.rs");
}
