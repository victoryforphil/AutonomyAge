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
    let window: Window = gdac::from_str("return { start = 3, ['end'] = 12 }")?;
    println!("window: {:?}", window.0);
    if let Err(err) = gdac::from_str::<Window>("return { start = 12, ['end'] = 3 }") {
        println!("rejected: {err}");
    }
    Ok(())
}
