use std::{collections::BTreeMap, path::Path};

use gdac::Error;

fn main() -> gdac::Result<()> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/diagnostics");
    for file in [
        "syntax_error.lua",
        "runtime_error.lua",
        "missing_return.lua",
        "wrong_type.lua",
    ] {
        match gdac::from_file::<BTreeMap<String, Vec<u16>>>(fixtures.join(file)) {
            Err(Error::Lua { source, .. }) => println!("{file}: {source}"),
            Err(Error::Return { actual, .. }) => {
                println!("{file}: expected one table, got {actual}")
            }
            Err(Error::Deserialize { source, .. }) => {
                println!("{file}: field {}: {}", source.path(), source.inner())
            }
            Err(err) => return Err(err),
            Ok(config) => println!("{config:?}"),
        }
    }
    Ok(())
}
