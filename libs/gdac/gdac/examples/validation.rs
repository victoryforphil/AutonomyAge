use std::path::Path;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(try_from = "Bounds")]
struct Window(std::ops::Range<u32>);

#[derive(Deserialize)]
struct Bounds {
    start: u32,
    end: u32,
}

impl TryFrom<Bounds> for Window {
    type Error = &'static str;

    fn try_from(bounds: Bounds) -> Result<Self, Self::Error> {
        if bounds.start >= bounds.end {
            return Err("start must precede end");
        }
        Ok(Self(bounds.start..bounds.end))
    }
}

fn main() -> gdac::Result<()> {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let window: Window = gdac::from_file(examples.join("validation.lua"))?;
    println!("window: {:?}", window.0);
    match gdac::from_file::<Window>(examples.join("validation_invalid.lua")) {
        Err(err @ gdac::Error::Deserialize { .. }) => println!("rejected: {err}"),
        Err(err) => return Err(err),
        Ok(window) => println!("unexpectedly accepted: {:?}", window.0),
    }
    Ok(())
}
