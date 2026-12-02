# Lootr: convert on chunk load, a look of its own, a Jade icon

## Why

- A hopper under an unopened structure chest takes the chest's loot (seen in game: a desert temple chest lost its
  5 stacks). The port converts a chest only when a player clicks it, so until then the chest is a vanilla chest.
  Java Lootr converts loot containers when their chunk loads.
- A converted container is a plank box with a gold latch, made by the port. Java Lootr has a chest, trapped chest,
  barrel and shulker of its own, and an "opened" look for a container that this player has already looted.
- Jade shows the missing-texture icon (purple and black) for a Lootr block: its item has no model.

The owner agreed to all three (2026-12-02).

## What changes

- **Convert on chunk load.** When a chunk loads, each chest, trapped chest, barrel or shulker box in it with a
  pending loot table, no items and no lock becomes the Lootr container at once, with its loot table and seed. The
  chunk is looked at again on the next tick of its level, for containers that another mod put there in its own
  `chunk_load`. The click conversion stays for any container that these checks miss.
- **The look.** Java Lootr's assets are "All Rights Reserved" (its `LICENSE_ASSETS.txt`; only its code is MIT), so
  the brief's plan to copy them is wrong and they are not copied. The containers are drawn by the mod's block-entity
  drawing, the way Java Lootr's block-entity renderers draw them: the vanilla chest and shulker box models and the
  player's own vanilla textures, in gold with a gold latch. A container that this player has looted is drawn in
  silver with an iron latch (Java Lootr's "opened" look). The barrel is a gold barrel, silver when looted. The items
  get models in the same look.
- **Jade.** In `horizon-jade`: a block whose item has no model, or that has no item, shows the item of the block
  that it replaces (`lootr_chest` gives `chest`, `lootr_shulker` gives `shulker_box`), else no icon. It never draws
  the missing-texture icon.

## Non-goals

- Hoppers are not blocked from vanilla containers. With conversion on load, an eligible container is a Lootr
  container before any hopper ticks, and a Lootr container has no slots.
- Loot table, dimension and structure blacklists of Java Lootr: the port has none.
- The opening lid of a looted chest and the open and close sounds.
- The seed: it is kept on the container (`lootr_seed`), but Horizon's `roll_loot` takes no seed, so each roll is
  still random (as before).
