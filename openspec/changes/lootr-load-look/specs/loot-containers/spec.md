## ADDED Requirements

### Requirement: Containers convert when their chunk loads

A chest, trapped chest, barrel or shulker box with a pending loot table, no items and no lock SHALL become a Lootr
container when its chunk loads, before any hopper ticks in that chunk. The loot table and the seed SHALL stay on it.

#### Scenario: A structure chest in a new chunk

- **WHEN** a chunk with a desert temple loads for the first time
- **THEN** its chests are Lootr chests before a player opens them

#### Scenario: A hopper under a structure chest

- **WHEN** a hopper is under a structure chest in a chunk that loads
- **THEN** the hopper stays empty and each player still gets their own loot

#### Scenario: A placed chest

- **WHEN** a player places a chest and its chunk loads again
- **THEN** it stays a vanilla chest

### Requirement: Lootr containers have a look of their own

A Lootr container SHALL be drawn in the shape of the container it replaces, in gold, and in silver for a player who
has looted it. The mod SHALL NOT ship Java Lootr's assets.

#### Scenario: A looted chest

- **WHEN** a player takes their loot from a Lootr chest
- **THEN** that player sees the chest in silver, and other players still see it in gold
