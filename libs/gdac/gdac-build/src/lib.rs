//! Generate GDAC config structs from a Protobuf schema at build time.
//!
//! Call [`compile_proto`] from `build.rs` and include the resulting Rust
//! file from Cargo's `OUT_DIR`.

use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use protox::file::{
    ChainFileResolver, File, FileResolver, GoogleFileResolver, IncludeFileResolver,
};
use protox::prost_reflect::{
    Cardinality, DescriptorPool, DynamicMessage, FieldDescriptor, Kind, MessageDescriptor, Syntax,
    Value,
};
use syn::visit_mut::{self, VisitMut};

/// Result of generating Rust config types.
pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

const OPTIONS_FILE: &str = "gdac.proto";

/// Compile one proto2 schema importing `gdac.proto` into `OUT_DIR/<package>.rs`.
///
/// The options schema is bundled. Use a named package and define your config
/// messages in the input file. No external `protoc` is needed.
pub fn compile_proto(path: impl AsRef<Path>) -> Result<()> {
    let path = path.as_ref();
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("expected a UTF-8 schema filename")?;
    println!("cargo:rerun-if-changed={}", path.display());

    let mut resolver = ChainFileResolver::new();
    resolver.add(OptionsSchema);
    resolver.add(IncludeFileResolver::new(
        path.parent().unwrap_or(Path::new(".")).to_path_buf(),
    ));
    resolver.add(GoogleFileResolver::new());
    let mut compiler = protox::Compiler::with_file_resolver(resolver);
    compiler.include_source_info(true).open_file(path)?;

    // Prost's descriptor types drop custom options, so read them from the pool.
    let pool = compiler.descriptor_pool();
    let schema = pool.get_file_by_name(name).ok_or("schema not found")?;
    if schema.package_name().is_empty() {
        return Err("config schemas need a package name".into());
    }
    if schema
        .dependencies()
        .any(|file| file.name() != OPTIONS_FILE)
    {
        return Err(
            "define all config messages in the same schema and import gdac.proto for GDAC options"
                .into(),
        );
    }
    if schema.syntax() != Syntax::Proto2 {
        return Err("config schemas need proto2 for `required` and `[default = ...]`".into());
    }
    let mut prost = prost_build::Config::new();
    for message in schema.messages() {
        add_message(&mut prost, &pool, &message)?;
    }

    let output_dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?);
    prost.out_dir(&output_dir);
    prost.compile_fds(compiler.file_descriptor_set())?;

    let module = prost_build::Module::from_protobuf_package_name(schema.package_name());
    let output = output_dir.join(module.to_file_name_or("_"));
    let mut generated = syn::parse_file(&fs::read_to_string(&output)?)?;
    ConfTypePaths.visit_file_mut(&mut generated);
    fs::write(output, prettyplease::unparse(&generated))?;
    Ok(())
}

struct OptionsSchema;

impl FileResolver for OptionsSchema {
    fn open_file(&self, name: &str) -> std::result::Result<File, protox::Error> {
        if name == OPTIONS_FILE {
            File::from_source(name, include_str!("../proto/gdac.proto"))
        } else {
            Err(protox::Error::file_not_found(name))
        }
    }
}

struct ConfTypePaths;

impl VisitMut for ConfTypePaths {
    fn visit_type_path_mut(&mut self, ty: &mut syn::TypePath) {
        // Conf checks for bare Option and Vec names. Rewriting type syntax keeps
        // schema comments, defaults, and attribute tokens intact.
        if ty.qself.is_none() && ty.path.leading_colon.is_some() {
            let segments = &ty.path.segments;
            let names: Vec<_> = segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect();
            let is_option = names == ["core", "option", "Option"];
            let is_vec = names == ["prost", "alloc", "vec", "Vec"];
            if is_option || is_vec {
                if let Some(last) = segments.last().cloned() {
                    ty.path = syn::Path::from(last);
                }
            }
        }
        visit_mut::visit_type_path_mut(self, ty);
    }
}

fn add_message(
    prost: &mut prost_build::Config,
    pool: &DescriptorPool,
    message: &MessageDescriptor,
) -> Result<()> {
    let name = message.full_name();
    // Prost attribute paths also match nested types.
    if message.child_messages().len() + message.child_enums().len() + message.oneofs().len() > 0 {
        return Err(format!("{name}: nested types, maps, and oneofs are not supported").into());
    }

    let options = extension(pool, &message.options(), "gdac.config")?;
    let env_prefix = text(&options, "env_prefix").unwrap_or_default();
    let mut attributes = format!("#[gdac::config(env_prefix = {env_prefix:?})]");
    if let Some(validate) = text(&options, "validate") {
        syn::parse_str::<syn::Path>(&validate)
            .map_err(|error| format!("{name}: validator must be a Rust function path: {error}"))?;
        attributes += &format!("\n#[conf(validation_predicate = {validate})]");
    }
    prost.message_attribute(format!(".{name}"), attributes);

    for field in message.fields() {
        let options = field_options(pool, &field)
            .map_err(|error| format!("{}: {error}", field.full_name()))?;
        prost.field_attribute(
            format!(".{}", field.full_name()),
            format!("#[gdac::field({options})]"),
        );
    }
    Ok(())
}

fn field_options(pool: &DescriptorPool, field: &FieldDescriptor) -> Result<String> {
    let kind = field.kind();
    let options = extension(pool, &field.options(), "gdac.field")?;
    let short = match text(&options, "short") {
        Some(short) => {
            let mut chars = short.chars();
            match (chars.next(), chars.next()) {
                (Some(flag), None) if flag.is_ascii_alphanumeric() => {
                    format!("short = {flag:?}, ")
                }
                _ => return Err("short must be one ASCII letter or digit".into()),
            }
        }
        None => String::new(),
    };

    match &kind {
        Kind::Message(_) => {
            if field.cardinality() != Cardinality::Required {
                return Err("message fields must be `required`".into());
            }
            if !short.is_empty() {
                return Err("short needs a scalar field".into());
            }
            return Ok("conf(flatten, prefix)".into());
        }
        // Prost stores enums as i32, so files and flags would need raw numbers.
        Kind::Enum(_) | Kind::Bytes => return Err(format!("{kind:?} is not supported").into()),
        _ => {}
    }

    let repeat = if field.is_list() { "repeat, " } else { "" };
    let conf = format!("conf({repeat}{short}long, env)");
    if field.field_descriptor_proto().default_value.is_none() {
        return Ok(conf);
    }
    if field.cardinality() != Cardinality::Required {
        return Err("a field with a default must be `required`".into());
    }
    let default = match field.default_value() {
        Value::String(value) => format!("{value:?}"),
        Value::I32(value) => value.to_string(),
        Value::I64(value) => value.to_string(),
        Value::U32(value) => value.to_string(),
        Value::U64(value) => value.to_string(),
        Value::F32(value) if value.is_finite() => format!("{value:?}"),
        Value::F64(value) if value.is_finite() => format!("{value:?}"),
        Value::Bool(false) => return Ok(conf),
        // A bool is a switch, so a true default could not be turned off.
        value => return Err(format!("default {value:?} is not supported").into()),
    };
    Ok(format!("{conf}, default = {default}"))
}

fn extension(pool: &DescriptorPool, options: &DynamicMessage, name: &str) -> Result<Value> {
    let extension = pool
        .get_extension_by_name(name)
        .ok_or_else(|| format!("import gdac.proto to define ({name})"))?;
    Ok(options.get_extension(&extension).into_owned())
}

fn text(options: &Value, name: &str) -> Option<String> {
    let options = options.as_message()?;
    if !options.has_field_by_name(name) {
        return None;
    }
    Some(options.get_field_by_name(name)?.as_str()?.to_owned())
}
