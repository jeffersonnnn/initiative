# initiative

A tiny command-line turn-order tracker for tabletop RPG combat encounters.

`initiative` keeps track of who acts when, which round it is, how many hit
points everyone has left, and which conditions are still ticking down. It is
deliberately small: no database and no server, just a single binary and plain
TOML files you can read and edit by hand.

## Features

- Add combatants with a fixed initiative (`17`) or a dice expression (`d20+3`).
- Turn order is sorted automatically, highest initiative first.
- `next` / `prev` commands with a round counter. The current actor is highlighted.
- Timed conditions such as "stunned for 2 rounds" that expire on their own.
- Optional hit point tracking with damage and healing.
- Save and load encounters as TOML files so you can prepare fights ahead of time.

## Installation

```sh
cargo install --path .
```

Or build it locally:

```sh
cargo build --release
./target/release/initiative --help
```

## Quick start

```sh
# Roll initiative for a goblin with a +2 modifier
initiative add Goblin d20+2 --hp 7

# Add a player character with a rolled-at-the-table value
initiative add Aria 17 --hp 30

# Show the current turn order
initiative list

# Advance to the next combatant (wraps around and bumps the round counter)
initiative next

# Oops, go back one turn
initiative prev
```

Example output of `initiative list`:

```text
Round 2
> 17  Aria        24/30 HP
  14  Goblin       7/7  HP  [stunned: 1]
   9  Bandit      11/11 HP
```

The `>` marker shows whose turn it is.

## Commands

| Command | Description |
| ------- | ----------- |
| `add <name> <initiative> [--hp N]` | Add a combatant. `<initiative>` is a number or a dice expression. |
| `remove <name>` | Remove a combatant from the encounter. |
| `list` | Print the turn order, round and current actor. |
| `next` | Advance to the next turn. Conditions tick down at the start of a new round. |
| `prev` | Step back one turn. |
| `condition <name> <condition> <rounds>` | Apply a timed condition. |
| `clear <name> <condition>` | Remove a condition early. |
| `damage <name> <amount>` | Subtract hit points (never below 0). |
| `heal <name> <amount>` | Restore hit points (never above max). |
| `save <file>` | Write the encounter to a TOML file. |
| `load <file>` | Load an encounter from a TOML file. |
| `reset` | Clear the current encounter. |

## Dice expressions

Initiative can be given as a dice expression of the form `[count]d<sides>[+|-modifier]`:

- `d20` - one twenty-sided die
- `d20+3` - one d20 plus 3
- `1d20-1` - one d20 minus 1
- `2d6` - two six-sided dice summed

If two combatants tie, the one added first acts first. Edit the encounter file
if you want to break ties differently.

## Conditions

Conditions have a name and a duration in rounds. Each time the round counter
advances, every condition's remaining duration drops by one, and conditions
that reach zero are removed automatically.

```sh
initiative condition Goblin stunned 2
initiative condition Aria blessed 10
```

## Saving and loading

Encounters are stored as plain TOML. See
[docs/encounter-format.md](docs/encounter-format.md) for the full format.

```sh
initiative save encounters/goblin-ambush.toml
initiative load encounters/goblin-ambush.toml
```

## Development

```sh
cargo fmt
cargo clippy
cargo test
```

## License

MIT
