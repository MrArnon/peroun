- Keeping the computer awake follows the running chat count on every check, so a late count
  can no longer hold it awake after the work ends.
- On Linux, keeping awake finds its `cat` in the same folders as `systemd-inhibit` and says so
  when none is found.
- A sign-in code a program shows on a line it leaves open is kept out of the terminal's held
  output, and on Windows a code repainted across two reads is cut.
- Copies of a sign-in code made while looking for it are zeroed.
- A Parquet file whose dictionary would decode past its column's limit reads as unreadable.
