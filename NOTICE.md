# Notices

Lootr for Horizon is an unofficial Rust implementation of Lootr's personal structure loot behavior. The port uses [Lootr for Minecraft 1.21.1](https://github.com/LootrMinecraft/Lootr/tree/fef3d548482ce08ba43fa9acaeaac71bc842e9ed) as its behavior reference. The upstream Java code is MIT-licensed. See [the original license](LICENSE-Lootr).

The block models were made for this port and reference textures provided by the player's Minecraft installation. Lootr's original artwork is separately licensed. [Upstream asset terms](https://github.com/LootrMinecraft/Lootr/blob/fef3d548482ce08ba43fa9acaeaac71bc842e9ed/LICENSE_ASSETS.txt)

Craftorio fork: Lootr's assets are "All Rights Reserved", so this fork copies none of them. The look of the chest, trapped chest and shulker comes from Minecraft's own chest and shulker box models (`minecraft:chest#main`, `minecraft:shulker_box#main`) and textures (`entity/chest/normal`, `entity/chest/trapped`, `entity/shulker/shulker_yellow`, `entity/shulker/shulker_light_gray`, `block/gold_block`, `block/iron_block`), read from the player's installation and tinted by `src/look.rs`. The barrel model uses Minecraft's barrel and gold block textures. The item models are Minecraft's chest, trapped chest and yellow shulker box item definitions.

The SDK build inputs have their own license and provenance. [Horizon SDK inputs](reference/horizon-sdk/README.md)
