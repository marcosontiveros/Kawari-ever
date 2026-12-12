# Binrw Guidelines

* Always use the `#[binrw]` attribute
    * This means we can write and read this struct, which we almost always want to do. This doesn't mean you _need_ to implement full read/write support, but this will make it a lot easier to add it later.
    * Avoid `#[binread]`, `#[binwrite]` and especially deriving the `BinRead` and `BinWrite` traits.
* Always use the read/write versions of the `pad_write_to` attribute.
    * Prefer to write `#[brw(pad_size_to = N)]` instead of `#[br(pad_size_to = N)]` or similar, because this almost always causes surprises later.
* Always put `#[repr]` in addition to `#[brw(repr)]`
    * If you're telling binrw about the underlying representation of an enum, please tell Rust as well. It will then be represented by a smaller type, and you'll avoid surprises like serializing a u8 as a usize despite it being expected to read/write 0-255.
* When adding padding such as `#[brw(pad_after = N)]`, prefer adding documentation about your knowledge level.
    * For example, if you're *certain* that the padding after a field will never contain a read value (because you checked the disassembly) say so: `// not read by the client`.
    * If you're unsure whether the padding contains a value, name it as an unknown value like so: `pub unk1: [u8; 2]`.
    * This saves us a lot of headache during research!
* When reading and writing strings, write something along the lines of:
    * ```rust
        #[br(count = N)] // How long this string should be
      #[brw(pad_size_to = N)] // Ensure it's always this size (most of the game's strings ARE fixed size)
      #[br(map = read_string)]
      #[bw(map = write_string)]
      #[brw(pad_after = 8)] // Add any padding afterwards, or any additional attributes below this
      pub message: String,```
    * `read_string` and `write_string` will take your Rust `String` and ensure the NUL terminator is added and such.
