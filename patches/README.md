# Our changes to ratnes

They apply to [ratnes](https://github.com/mikolalysenko/ratnes) at `a9a27f961646adcd0bff1a8ce755232cd8376a13`, in this order:

| Patch | What | Gives the tree |
|---|---|---|
| `ratnes-checker.patch` | `spancheck`, the checker of maps, with the proof that its yes means what it says; `spanfuzz`, which tries to fool it; mended errors in `ckrun` | `4c809cd72f57823f0e64cfca6e2009cb7ef4302f` |
| `ratnes-search.patch` | `spangen`, the search that finds maps. Nothing in it is proved, and nothing has to be: a wrong map is refused | `f7f92117a757a8fed111a0f50c2f6c2c5a19cb89` |

    git -C ../ratnes checkout a9a27f961646adcd0bff1a8ce755232cd8376a13
    git -C ../ratnes apply --index ../contra/patches/ratnes-checker.patch
    git -C ../ratnes write-tree        # the first tree above

`make check` was run on the first tree, not on the second, which joins two lines of work.
Start with `docs/span-chain.md` there: each step from the printed verdict to the claim about the console, and what a reader still has to trust.

ratnes is under the MIT licence, © 2026 Mikola Lysenko, and so are these patches. They haven't been offered to ratnes.
