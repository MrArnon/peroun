- A session using a connection profile never sends credentials or provider settings from your own
  environment or settings files to the profile's endpoint, and skips the agent's non-essential
  network traffic (see ADR 0009).
- Tool permissions are never granted unless you choose an allow option; anything unrecognised is
  denied.
- The agent process tree is stopped when a session closes or the app quits.
