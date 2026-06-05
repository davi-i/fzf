# fzf

A small Rust wrapper around the [`fzf`](https://github.com/junegunn/fzf) command-line fuzzy finder.

The crate starts an `fzf` child process, streams choices into its standard input, waits for the user to select an item, and returns the original Rust value associated with the selected label.

## Requirements

- Rust 2021 edition
- The `fzf` executable available on `PATH`

Install `fzf` with your system package manager or from the upstream project.

## Usage

Add choices by implementing `FzfChoice`. The `label` method controls the string shown inside `fzf`; when the user selects that label, the corresponding original value is returned.

```rust
use std::thread;

use fzf::{Error, FuzzyFinder, FzfChoice};

#[derive(Debug)]
struct Item {
    id: u64,
    name: String,
}

impl FzfChoice for Item {
    fn label(&self) -> String {
        self.name.clone()
    }
}

fn main() -> Result<(), Error> {
    let selected = thread::scope(|scope| {
        let fzf = FuzzyFinder::with_scope(scope)?;
        let sender = fzf.choice_sender().clone();

        sender.add_choice(Item {
            id: 1,
            name: "first".to_string(),
        }).expect("could not add choice");

        sender.add_choice(Item {
            id: 2,
            name: "second".to_string(),
        }).expect("could not add choice");

        Ok::<_, Error>(fzf.get_selected()?)
    })?;

    println!("selected: {selected:?}");

    Ok(())
}
```

`String` and `&str` already implement `FzfChoice`.

## Streaming Choices From Threads

`ChoiceSender` is cloneable, so multiple scoped threads can feed choices into the same running `fzf` process.

```rust
use std::{thread, time::Duration};

use fzf::{Error, FuzzyFinder};

fn main() -> Result<(), Error> {
    let selected = thread::scope(|scope| {
        let fzf = FuzzyFinder::with_scope(scope)?;
        let sender = fzf.choice_sender().clone();

        let worker_sender = sender.clone();
        scope.spawn(move || {
            for i in 0..5 {
                worker_sender
                    .add_choice(format!("worker {i}"))
                    .expect("could not add choice");
                thread::sleep(Duration::from_millis(250));
            }
        });

        for i in 0..5 {
            sender
                .add_choice(format!("main {i}"))
                .expect("could not add choice");
        }

        Ok::<_, Error>(fzf.get_selected()?)
    })?;

    println!("selected: {selected:?}");

    Ok(())
}
```

## Examples

The repository includes two example binaries:

- `src/bin/test_thread.rs` uses the public root API.

Run the root API example with:

```sh
cargo run --bin test_thread
```

## Development Notes

Check the library with:

```sh
cargo check --lib
```

