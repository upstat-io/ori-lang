# Security

**Ori is an experimental project only.** Nothing should depend on a program that it has compiled.

A weakness is, for example, a program without `unsafe` that reads or writes memory that is not its own because Ori has
compiled it wrongly, a source file that makes Ori do something else than compile it, or a way to have somebody install
another program than the one that was released.

Please [report it here](https://github.com/upstat-io/ori-lang/security/advisories/new) and not in an issue. Only those who
look after Ori can read it there.

What is found is mended in the next version. Older versions get no fixes.
