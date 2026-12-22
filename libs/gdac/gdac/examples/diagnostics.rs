use std::collections::BTreeMap;

use gdac::Error;

fn main() -> gdac::Result<()> {
    for script in [
        "return {",
        "error('offline')",
        "config = {}",
        "return { ports = {80, '443'} }",
    ] {
        match gdac::from_str::<BTreeMap<String, Vec<u16>>>(script) {
            Err(Error::Lua { source, .. }) => println!("script: {source}"),
            Err(Error::Return { actual, .. }) => println!("expected one table, got {actual}"),
            Err(Error::Deserialize { source, .. }) => {
                println!("field {}: {}", source.path(), source.inner())
            }
            Err(err) => return Err(err),
            Ok(config) => println!("{config:?}"),
        }
    }
    Ok(())
}
