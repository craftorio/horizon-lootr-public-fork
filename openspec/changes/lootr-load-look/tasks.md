# Tasks

## 1. Convert on chunk load

- [x] 1.1 `src/convert.rs`: list a chunk's containers, convert the eligible ones; keep the seed. Tests.
- [x] 1.2 `chunk_load` converts; `level_tick_pre` looks at the queued chunks again; `level_unload` drops them.

## 2. The look

- [x] 2.1 The update tag with the players who looted (`lootr_openers`).
- [x] 2.2 `src/look.rs`: draw the chest, trapped chest, shulker and barrel, gold or silver. Particle-only block models.
- [x] 2.3 Item models with a gold tint; the atlas sources; `NOTICE.md` says what the look uses.

## 3. Jade (`horizon-jade`)

- [x] 3.1 An icon only from an item with a model; the replaced block's item; else none. Tests.

## 4. Checks

- [x] 4.1 `make check` in both repositories; `openspec validate --strict`.
- [x] 4.2 In game (screenshots in `horizon-work/screenshots/56-lootr2/`): a desert temple and a dungeon in fresh
  chunks become Lootr containers before anyone opens them; a hopper under one stays empty; a placed chest stays
  vanilla; the four looks, gold and looted; Jade on them; two players; a restart.
