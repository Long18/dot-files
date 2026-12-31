# What I actually use

Counted on 1 January 2027 from 929 Claude Code transcripts on one Mac, from 14 July to 31 December 2026. A resumed session repeats its history, so each call is counted once by its id. Tools tied to private projects are left out.

## Tools

| Tool | Calls |
| --- | ---: |
| Bash | 29,534 |
| MCP servers, all together | 7,310 |
| Read | 4,003 |
| Edit | 1,350 |
| Write | 1,322 |
| Agent | 670 |

Bash is used about four times as much as every MCP server together. That is why the shared rules say to use the command line first.

## MCP servers

| Server | Calls |
| --- | ---: |
| Browser | 1,971 |
| Unity | 1,068 |
| Figma | 242 |
| Supabase | 145 |
| Atlassian | 129 |
| Rider | 69 |

## Agents and skills

| Agent | Runs |
| --- | ---: |
| general-purpose | 404 |
| Explore | 117 |
| reviewer | 38 |

The most used skill is `commit`, 18 times. Most of the others ran once or twice.

## Commands that can lose work

| Command | Calls | Denied in `settings.json` |
| --- | ---: | --- |
| `rm -rf` | 203 | No |
| `git branch -D` | 8 | Yes |
| `git push --force` | 6 | Yes |
| `git clean -f` | 6 | Yes |
| `git reset --hard` | 5 | Yes |

The Git ones are rare, so denying them costs little. `rm -rf` is part of normal cleanup, and denying it would stop work many times a week. That is a risk I accept, not a safe setting.

A deny rule matches the text of a command. It catches the usual forms, not every possible one.
