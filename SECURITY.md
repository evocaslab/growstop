# Security

Report a vulnerability privately, not in a public issue: on the repository page open **Security**, then
**Report a vulnerability** (GitHub private vulnerability reporting).

Only the latest state of `main` gets fixes until the first release.

`growstop` reads a checkout and starts git in it. A checkout that makes it run a command, write a file or read outside of
its folder is a vulnerability.
