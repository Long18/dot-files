# Neovim

The config I use when I am not in Rider. It is Vimscript with [vim-plug](https://github.com/junegunn/vim-plug), and works on macOS, Windows and Linux.

## Set up

1. Run `dot apply` from the repo.
2. Install vim-plug with the command from [its README](https://github.com/junegunn/vim-plug#neovim).
3. Open Neovim and run `:PlugInstall`. Errors about missing plugins before this step are normal.

| Needs | For |
| --- | --- |
| Node.js | Completion ([coc.nvim](https://github.com/neoclide/coc.nvim)) |
| Python 3 | Debugging ([vimspector](https://github.com/puremourning/vimspector)) |
| `fzf`, `ripgrep`, `bat` | File search and previews. `dot packages --install` has them |
| A [Nerd Font](https://www.nerdfonts.com) | File icons |

## Where things are

| | macOS and Linux | Windows |
| --- | --- | --- |
| Config | `~/.config/nvim` | `~/AppData/Local/nvim` |
| Plugins | `~/.config/nvim/plugged` | `~/AppData/Local/nvim/plugged` |

`init.vim` has the general settings, keys and plugin list. Each plugin's own settings are in `settings/`.
