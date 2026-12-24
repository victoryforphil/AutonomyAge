# Arrowhead

Experimental robotics framework for exploring Arrow-based data flows.
This project started from the `victory-template` Rust starter, whose original
source and setup are recorded in the import commit.

- `arrowhead-framework` is the all-in-one library.
- `arrowhead-node` is the node library and a starter binary.
- `arrowhead-message` is the package for message storage and serialization.

Run `./cli.sh moon run arrowhead:test` from the repository root or start the
empty node with `cargo run --locked -p arrowhead-node`.

The original [GPLv3 license](LICENSE) is included here.
