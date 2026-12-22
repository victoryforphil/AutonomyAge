mod args;

use args::BrokerConfig;

fn main() {
    let config: BrokerConfig = gdac::parse();
    println!("{config:#?}");
}
