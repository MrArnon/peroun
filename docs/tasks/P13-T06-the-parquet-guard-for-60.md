---
id: P13-T06
title: "The Parquet guard for 60.x"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-T02]
test_commit: 183e86d6f8cbc7af0b162651730a2f73bb41e7cb
feat_commit: 83d31336445f1f6ba45824322d44313faca6ed90
---

# P13-T06: The Parquet guard for 60.x

Lane D, branch `lane/p13-d` from `lane/p13-int` after P13-T02's merge. It starts by merging
the bot's branch `origin/dependabot/cargo/cargo-97717108d2` (parquet 60.3.0, zstd 0.14.6) with
its commits, so the bot's pull request closes with the owner's merge; then it adapts. Spec P1–P3;
Decision 10.
The first pass of the differences is in the 1.2.0 dependency report (the P12 record, "Dependency
updates"); the adaptation commit `629be42b` shows the two API changes. Security reviews this lane
in P13-T11.

## Files

- Modify: `crates/peroun-tables/Cargo.toml` (parquet `=60.3.0` and the zstd it needs),
  `Cargo.lock` (only parquet's tree; `cargo update -p parquet --precise 60.3.0`),
  `crates/peroun-tables/src/parquet_table/{guard,delta,inflate,positional,value}.rs`, other
  `crates/peroun-tables/src/**` files only where 60's API needs it
- Tests: new `crates/peroun-tables/tests/parquet_60.rs`; the one line of
  `parquet_bombs.rs::the_reader_is_the_version_the_guard_mirrors` changed to `["60.3.0"]` by the
  test author
- Changelog: `changelog.d/parquet-60.changed.md`

## Behaviour

- Read, in the cargo registry's parquet 60.3.0: `parquet_thrift.rs`,
  `file/metadata/thrift/mod.rs`, `file/metadata/reader.rs`, `file/serialized_reader.rs`,
  `column/reader.rs`, `column/reader/decoder.rs`, `encodings/decoding.rs`, `compression.rs`; for
  each struct the guard's tables list (`FileMetaData`, `SchemaElement`, `RowGroup`,
  `ColumnChunk`, `ColumnMetaData`, `Statistics`, `PageHeader` and its page kinds,
  `LogicalType`, `KeyValue`, `SortingColumn`, `PageEncodingStats`, the size statistics) the field
  ids and the types the reader decodes, and the skip rule for every unknown field type.
- The guard follows: every table entry per 60; `skip` per 60 where 60 reads (a bool list
  element one byte); Map, Set and Uuid in an unknown field stay refused (`Bad::Hostile`), as
  today (`guard.rs:280-297`): the guard is never weaker than 1.2.0's; a known field declared
  with another type refused; Statistics field 9 `nan_count` as `I64`.
- The page path per 60: header read and cap, v1 and v2 (`is_compressed`, levels' lengths),
  dictionary page values held to `DICTIONARY_MAX_VALUES`, delta decoders' counts held to the
  page, decompressed sizes held to `PAGE_MAX_BYTES` before allocation, for every codec the
  reader is built with.
- `RowGroupPageIndex::new(i, None)`; `LogicalType::Timestamp(t)` / `Time(t)` with `t.unit`.
- The report lists every difference found with the test that pins it. If a difference cannot
  be made safe inside the lane, the lane stops and reports (Decision 10).

## Tests

Hand-built files with the helpers of `parquet_bombs.rs` (copied into the new file, not shared),
each asserting the guard refuses (`TableError::Invalid` or `TooLarge` as the case) or reads the
file the way the reader does, and that memory stays bounded (`bounded(rise)` where a size is
involved):

`crates/peroun-tables/tests/parquet_60.rs`:

- `a_skipped_bool_list_takes_a_byte_per_element`: an unknown field (id 200) typed list of 5 bools,
  followed by a valid schema: reads; the same list declaring 5 but followed by 4 bytes before the
  footer's end: refused.
- `a_bool_list_cannot_hide_a_length`: a list of bools whose bytes, read as 57 read them, would
  make the next field a huge binary: refused before any allocation (`bounded`).
- `an_unknown_map_or_uuid_field_is_refused`: a map of 3 entries, a map declaring 2^31 entries,
  a set and a 16-byte uuid in an unknown field: each refused, memory bounded.
- `statistics_nan_count_is_an_i64`: field 9 as i64 reads; field 9 declared as binary refused.
- `a_list_size_past_the_reader_check_is_refused` (past `i32::MAX`).
- `a_v2_page_with_levels_longer_than_the_page_is_refused`.
- `a_dictionary_page_past_the_value_cap_is_refused`.
- `a_delta_binary_packed_count_past_the_page_is_refused`.
- `every_codec_bomb_is_bounded_on_60`: the zstd, gzip, snappy, lz4 (raw, hadoop, frame) bombs of
  `parquet_bombs.rs` rebuilt here: each too large, memory bounded.
- `honest_files_of_every_type_read`: a file the reader writes with each physical and logical type
  (timestamps and times in each unit) reads back its first rows.
- `mutants_are_refused_or_read_bounded`: a fixed-seed loop (seed 13, 2,000 mutants) flipping,
  inserting and cutting bytes of the honest files' footers and first pages: each mutant is
  refused by the guard or read by 60.3.0 within `bounded`; never a panic or an abort.
- One test per further difference the implementer reports (the test author adds them in a second
  round, named in the report).

## Gate

`cargo xtask check --fast`; clippy; `cargo nextest run -p peroun-tables -p peroun-reader`;
`cargo deny check`; `cargo xtask windows-check`. Every test written for 57.x green and unchanged but
the pin line.
