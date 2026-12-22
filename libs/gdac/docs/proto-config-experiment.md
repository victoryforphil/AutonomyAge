# Protobuf-defined GDAC configuration

Test whether a single `.proto` schema can define an application's configuration
fields and the metadata GDAC needs for CLI, environment, and file input.

The build generates Rust structs with GDAC attributes using Prost. The app
should use the generated config type through the same parsing API as a written
Rust struct. Keep the generator and Protobuf dependencies in the example while
we evaluate how well the schema reads and how much code it replaces.

## What the experiment needs to show

- A typed schema with field comments, a default, and a nested group.
- Generated Rust with GDAC attributes driven by schema metadata.
- The same generated type accepts a Lua file, environment overrides, and CLI
  flags. Help includes the generated fields.
- A clear account of how field presence, numeric types, and Prost defaults
  affect configuration behavior.

We can consider porting the generator to `vs-config` once this demonstrates
that maintaining the schema is easier than writing the Rust type.
