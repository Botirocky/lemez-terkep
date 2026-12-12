# lemez-terkep

Fast, parallel disk usage tree for the terminal, written in Rust with [rayon](https://github.com/rayon-rs/rayon).

```
$ lemez-terkep ~ -d 1 -n 4
265.5 G  /home/botond
├─    81.0 G ██████                30.5%  Dokumentumok/
├─    69.6 G █████                 26.2%  .cache/
├─    36.4 G ██▌                   13.7%  .local/
├─    10.0 G ▌                      3.8%  .arduino15/
└─    68.5 G … még 137 elem

1844472 fájl · 0.31 s · 36 mappa nem olvasható
```

## Install

```sh
cargo install --git https://github.com/Botirocky/lemez-terkep
```

## Usage

```
lemez-terkep [DIR] [-d DEPTH] [-n COUNT]
  -d  levels to show (default: 2)
  -n  entries per level (default: 10)
```

- Sizes are allocated disk blocks, like `du`.
- Stays on one filesystem and does not follow symlinks.
- Hardlinked files are counted once per link, so totals can be slightly above `du`.
- Linux / Unix only.

## License

MIT
