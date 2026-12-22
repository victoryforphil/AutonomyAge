use std::env;
use std::path::Path;

use anyhow::{anyhow, ensure, Context, Result};
use protox::file::{
    ChainFileResolver, File, FileResolver, GoogleFileResolver, IncludeFileResolver,
};
use protox::prost_reflect::Syntax;

use crate::attributes::add_message;

const OPTIONS_FILE: &str = "vs_config.proto";

/// Compile one proto2 schema into `OUT_DIR/<package>.rs`.
///
/// The schema can import the bundled `vs_config.proto` for options that plain
/// Protobuf lacks. No `protoc` installation is needed.
pub fn compile_proto(path: impl AsRef<Path>) -> Result<()> {
    let out_dir = env::var_os("OUT_DIR").context("OUT_DIR is not set, call this from build.rs")?;
    generate(path.as_ref(), Path::new(&out_dir))
}

pub(crate) fn generate(path: &Path, out_dir: &Path) -> Result<()> {
    println!("cargo:rerun-if-changed={}", path.display());
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("expected a UTF-8 schema filename")?;

    let mut resolver = ChainFileResolver::new();
    resolver.add(OptionsSchema);
    resolver.add(IncludeFileResolver::new(
        path.parent().unwrap_or(Path::new("")).to_path_buf(),
    ));
    resolver.add(GoogleFileResolver::new());
    let mut compiler = protox::Compiler::with_file_resolver(resolver);
    compiler
        .include_source_info(true)
        .open_file(path)
        // Only the debug form has the line and column.
        .map_err(|error| anyhow!("{error:?}"))?;

    // Prost's descriptor types drop custom options, so read them from the pool.
    let pool = compiler.descriptor_pool();
    let schema = pool.get_file_by_name(name).context("schema not found")?;
    ensure!(
        schema.syntax() == Syntax::Proto2,
        "{name}: config schemas need `syntax = \"proto2\"` for `required` and defaults"
    );
    ensure!(
        !schema.package_name().is_empty(),
        "{name}: config schemas need a package name"
    );
    ensure!(
        schema.messages().len() != 0 && schema.enums().len() == 0,
        "{name}: a config schema needs messages and cannot declare enums"
    );
    for import in schema.dependencies() {
        ensure!(
            import.name() == OPTIONS_FILE,
            "{name}: cannot import {}, define every config message in one schema",
            import.name()
        );
    }

    let mut prost = prost_build::Config::new();
    for message in schema.messages() {
        add_message(&mut prost, &pool, &message)?;
    }
    prost
        .out_dir(out_dir)
        .compile_fds(compiler.file_descriptor_set())
        .with_context(|| format!("cannot generate Rust from {name}"))
}

/// Serves the bundled options schema to imports.
struct OptionsSchema;

impl FileResolver for OptionsSchema {
    fn open_file(&self, name: &str) -> Result<File, protox::Error> {
        if name == OPTIONS_FILE {
            File::from_source(name, include_str!("../proto/vs_config.proto"))
        } else {
            Err(protox::Error::file_not_found(name))
        }
    }
}
