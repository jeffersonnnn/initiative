# initiative

A tiny terminal turn-order tracker for tabletop RPG combat. Roll or enter initiative, step through turns, and let timed conditions like "stunned for 2 rounds" expire on their own so you can focus on the story.

## Installation

Requires a recent stable Rust toolchain (install via [rustup](https://rustup.rs)).

```sh
git clone https://github.com/your-name/initiative.git
cd initiative
cargo install --path .
```

Or run it straight from the source tree with `cargo run --release`.

## Usage

Start a fresh encounter, or load a saved one:

```sh
initiative
initiative goblin-ambush.toml
```

Then type commands at the prompt:

```text
[round 1] > add Aria d20+3
Aria rolled 17 (1d20: [14] +3)
[round 1] > add Goblin Archer 2d6-1
[round 1] > add Borin 12
[round 1] > cond goblin stunned 2
[round 1] > list
[round 1] > next
[round 1] > prev
[round 1] > save goblin-ambush.toml
```

### Commands

| Command | Description |
| --- | --- |
| `add <name...> <init>` | Add a combatant. `<init>` is a number (`15`) or dice (`d20+3`, `2d6-1`) |
| `rm <who>` | Remove a combatant |
| `cond <who> <condition> <rounds>` | Apply a timed condition |
| `uncond <who> <condition>` | Clear a condition early |
| `next` / `n` | Advance to the next turn (bumps the round after the last actor) |
| `prev` / `p` | Step back one turn |
| `list` / `ls` | Show turn order with the current actor highlighted |
| `save <file>` / `load <file>` | Persist or restore an encounter as TOML |
| `reset` | Back to round 1, first actor |
| `help`, `quit` | Self-explanatory |

`<who>` may be the combatant's list number, full name, or a unique name prefix (case-insensitive).

### Condition timing

A condition's counter ticks down at the **end of the affected combatant's turn**. `stunned 2` lasts through that creature's next two turns and is then removed automatically with a notice.

### Encounter files

Saved encounters are plain TOML, easy to hand-edit and reuse:

```toml
round = 1
turn = 0

[[combatants]]
name = "Aria"
initiative = 17
conditions = []

[[combatants]]
name = "Goblin Archer"
initiative = 9

[[combatants.conditions]]
name = "stunned"
rounds_left = 2
```

## License

MIT
