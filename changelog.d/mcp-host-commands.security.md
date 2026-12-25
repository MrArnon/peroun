- MCP servers are added, removed and checked through the agent's command-line tool. Saved values
  stay in the system keychain, a server that keeps a secret in its command, address or arguments
  asks before it is stored in clear, and checks run only when you start them or turn on the
  interval. A health command whose arguments look like a secret asks first too.
- A settings file Peroun cannot read is set aside as `extensions.json.corrupt-<time>` before
  anything replaces it, so the map from servers to saved values is never lost. Saved values of
  servers removed outside Peroun are deleted after a list shows them gone.
